mod coordinates;
mod drag;
mod drag_target;
mod interaction;
mod preset;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, vec2};
use venom::{
    localization::tr,
    model::{BezierNode, Outline, ProjectionShape, Stage, StageOutput},
    producer::ShapeEdit,
};

use crate::{selection::NodeRef, theme};
pub use coordinates::Coordinates;
use coordinates::{box_corners, handle};
use drag::ShapeDrag;
use drag_target::DragTarget;
pub use interaction::hit_shape;
pub(crate) use preset::Preset;

#[derive(Default)]
pub struct ShapeEditor {
    selected: Option<String>,
    output: Option<String>,
    nodes: Vec<(usize, usize)>,
    edit_nodes: bool,
    pen: Option<Vec<BezierNode>>,
    append_hole: bool,
    pen_start: Option<Pos2>,
    drag: Option<ShapeDrag>,
    draft: Option<ProjectionShape>,
    error: Option<String>,
    selection_event: Option<String>,
}

impl ShapeEditor {
    pub fn select_shape(&mut self, id: String) {
        self.select(id);
    }

    /// Builds a centred rectangle surface for the stage outliner.
    pub fn new_surface(stage: &Stage, existing: &[ProjectionShape]) -> ProjectionShape {
        let pixels = [stage.width.get() as usize, stage.height.get() as usize];
        let extent = Coordinates::stage(Rect::NOTHING, pixels).extent;
        let outline = Preset::Rectangle.outline(extent.map(|v| v / 5), extent.map(|v| v * 3 / 5));
        let name = std::iter::once(tr("Projection surface").to_owned())
            .chain((2..).map(|index| format!("{} {index}", tr("Projection surface"))))
            .find(|candidate| existing.iter().all(|shape| shape.name != *candidate))
            .expect("finite surfaces always allow a new name");
        ProjectionShape {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            outline,
            feather: 0,
            locked: false,
            keep_inside: false,
            visible: true,
        }
    }

    /// Builds a centred mask preset for a projector output.
    pub fn new_mask(output: &StageOutput, preset: Preset) -> ProjectionShape {
        let extent = ProjectionShape::OUTPUT_UNITS as i32;
        let outline = preset.outline([extent / 5; 2], [extent * 3 / 5; 2]);
        ProjectionShape {
            id: uuid::Uuid::new_v4().to_string(),
            name: unique_shape_name(preset.label(), &output.masks),
            outline,
            feather: 0,
            locked: false,
            keep_inside: false,
            visible: true,
        }
    }

    pub fn set_output(&mut self, output: Option<String>) {
        if self.output != output {
            *self = Self {
                output,
                ..Self::default()
            };
        }
    }

    pub fn selected<'a>(&self, shapes: &'a [ProjectionShape]) -> Option<&'a ProjectionShape> {
        shapes
            .iter()
            .find(|shape| self.selected.as_ref() == Some(&shape.id))
    }

    pub fn draft(&self) -> Option<&ProjectionShape> {
        self.draft.as_ref()
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn editing_output(&self) -> bool {
        self.output.is_some()
    }

    pub fn selected_output(&self) -> Option<&str> {
        self.output.as_deref()
    }

    pub fn selected_nodes(&self) -> Vec<NodeRef> {
        self.nodes.iter().copied().map(NodeRef::from).collect()
    }

    pub fn clear_nodes(&mut self) {
        self.nodes.clear();
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.pen_start.is_some()
    }

    pub fn suspend(&mut self) {
        self.drag = None;
        self.draft = None;
        self.pen = None;
        self.pen_start = None;
    }

    /// Starts a freehand outline. `append_hole` adds the new contour to the
    /// selected shape instead of creating a new mask or surface.
    pub fn start_pen(&mut self, append_hole: bool) {
        self.suspend();
        self.pen = Some(Vec::new());
        self.append_hole = append_hole;
        self.edit_nodes = false;
        self.error = None;
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.nodes.clear();
        self.draft = None;
        self.selection_event = None;
    }

    fn finish_pen(&mut self, shapes: &[ProjectionShape]) -> Option<ShapeEdit> {
        let pen = self.pen.clone()?;
        if pen.len() < 3 {
            self.error = Some(tr("A closed outline needs at least three nodes.").into());
            return None;
        }
        let updated = if self.append_hole {
            let mut shape = self.selected(shapes)?.clone();
            shape.outline.contours.push(pen);
            shape
        } else {
            self.new_shape(
                Outline {
                    contours: vec![pen],
                },
                if self.output.is_some() {
                    tr("Custom mask")
                } else {
                    tr("Custom surface")
                },
                shapes,
            )
        };
        let result = self.save(updated);
        if result.is_some() {
            self.suspend();
            self.edit_nodes = true;
            self.nodes.clear();
        }
        result
    }

    fn select(&mut self, id: String) {
        if self.selected.as_ref() != Some(&id) {
            self.nodes.clear();
            self.draft = None;
            self.error = None;
            self.selected = Some(id);
        }
        self.selection_event = self.selected.clone();
    }

    pub fn take_selection_event(&mut self) -> Option<String> {
        self.selection_event.take()
    }

    fn save(&mut self, shape: ProjectionShape) -> Option<ShapeEdit> {
        match shape.validate() {
            Ok(()) => {
                self.error = None;
                self.select(shape.id.clone());
                Some(ShapeEdit::Save {
                    output: self.output.clone(),
                    shape,
                })
            }
            Err(error) => {
                self.error = Some(tr(&error.to_string()).into());
                None
            }
        }
    }

    fn new_shape(
        &self,
        outline: Outline,
        name: &str,
        existing: &[ProjectionShape],
    ) -> ProjectionShape {
        ProjectionShape {
            id: uuid::Uuid::new_v4().to_string(),
            name: unique_shape_name(name, existing),
            outline,
            feather: 0,
            locked: false,
            keep_inside: false,
            visible: true,
        }
    }

    pub fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        shapes: &[ProjectionShape],
        editable: bool,
    ) -> Option<ShapeEdit> {
        if self.selected(shapes).is_none() && self.drag.is_none() {
            self.nodes.clear();
            self.selected = None;
        }
        ui.add_enabled_ui(editable, |ui| {
            if self.output.is_none() {
                ui.label(theme::title(tr("Projection surfaces")));
            }
            if let Some(shape) = self.selected(shapes) {
                self.nodes.retain(|&(path, index)| {
                    shape
                        .outline
                        .contours
                        .get(path)
                        .is_some_and(|nodes| index < nodes.len())
                });
                ui.selectable_value(&mut self.edit_nodes, false, tr("Shape"));
                ui.selectable_value(&mut self.edit_nodes, true, tr("Nodes"));
            }
            if let Some(error) = &self.error {
                ui.colored_label(theme::ERROR, error);
            }
        });
        None
    }

    pub fn paint(&self, painter: &egui::Painter, coords: &Coordinates, shapes: &[ProjectionShape]) {
        for original in shapes {
            let shape = self
                .draft
                .as_ref()
                .filter(|draft| draft.id == original.id)
                .unwrap_or(original);
            let selected = self.selected.as_ref() == Some(&shape.id);
            let color = if selected {
                theme::ACCENT
            } else {
                Color32::from_rgb(117, 169, 168)
            };
            for path in coords.paths(&shape.outline) {
                painter.add(egui::Shape::closed_line(
                    path,
                    Stroke::new(if selected { 2.0 } else { 1.0 }, color),
                ));
            }
            if !selected || shape.locked {
                continue;
            }
            if self.edit_nodes && self.pen.is_none() {
                for (path, nodes) in shape.outline.contours.iter().enumerate() {
                    for (index, node) in nodes.iter().enumerate() {
                        let position = coords.to_screen(node.position.map(f64::from));
                        let selected = self.nodes.contains(&(path, index));
                        if selected {
                            for side in 0..2 {
                                let end = coords.to_screen(handle(node, side));
                                if end.distance(position) > 2.0 {
                                    painter.line_segment(
                                        [position, end],
                                        Stroke::new(1.0, theme::MUTED),
                                    );
                                    painter.circle_filled(end, 4.0, theme::ACCENT);
                                }
                            }
                        }
                        let rect = Rect::from_center_size(position, vec2(8.0, 8.0));
                        painter.rect_filled(rect, 1, if selected { color } else { theme::PANEL });
                        painter.rect_stroke(rect, 1, Stroke::new(1.0, color), StrokeKind::Inside);
                    }
                }
            } else if self.pen.is_none() {
                let rect = coords.bounds(&shape.outline);
                painter.rect_stroke(rect, 0, Stroke::new(1.0, color), StrokeKind::Inside);
                for corner in box_corners(rect) {
                    painter.circle_filled(corner, 4.0, color);
                }
                let rotate = rect.center_top() - vec2(0.0, 20.0);
                painter.line_segment([rect.center_top(), rotate], Stroke::new(1.0, color));
                painter.circle_stroke(rotate, 5.0, Stroke::new(1.4, color));
            }
        }
        if let Some(pen) = &self.pen {
            let color = theme::WARNING;
            let positions: Vec<_> = pen
                .iter()
                .map(|node| coords.to_screen(node.position.map(f64::from)))
                .collect();
            for (a, b) in pen.iter().zip(pen.iter().skip(1)) {
                let curve = a.segment(*b);
                painter.add(egui::Shape::line(
                    (0..=24)
                        .map(|step| coords.to_screen(Outline::sample(curve, step as f64 / 24.0)))
                        .collect(),
                    Stroke::new(2.0, color),
                ));
            }
            for point in &positions {
                painter.circle_filled(*point, 4.5, color);
            }
            if let (Some(first), Some(last)) = (positions.first(), positions.last()) {
                if positions.len() >= 2 {
                    painter.line_segment(
                        [*last, *first],
                        Stroke::new(1.2, color.gamma_multiply(0.45)),
                    );
                }
                painter.circle_stroke(*first, 8.0, Stroke::new(2.0, color));
                if let Some(cursor) = painter.ctx().input(|input| input.pointer.hover_pos()) {
                    painter
                        .line_segment([*last, cursor], Stroke::new(1.2, color.gamma_multiply(0.6)));
                    painter.circle_stroke(cursor, 4.0, Stroke::new(1.2, color));
                }
            }
        }
        if let Some(drag) = &self.drag
            && matches!(drag.target, DragTarget::Box)
            && let Some(point) = painter.ctx().pointer_interact_pos()
        {
            painter.rect_stroke(
                Rect::from_two_pos(drag.start, point),
                0,
                Stroke::new(1.0, theme::ACCENT),
                StrokeKind::Inside,
            );
        }
    }
}

fn unique_shape_name(name: &str, existing: &[ProjectionShape]) -> String {
    std::iter::once(name.to_owned())
        .chain((2..).map(|index| format!("{name} {index}")))
        .find(|candidate| existing.iter().all(|shape| shape.name != *candidate))
        .expect("finite shapes always allow a new name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishing_a_pen_closes_the_outline() {
        let mut editor = ShapeEditor::default();
        editor.start_pen(false);
        editor.pen = Some(vec![
            BezierNode::corner([100, 100]),
            BezierNode::corner([300, 100]),
            BezierNode::corner([200, 300]),
        ]);

        let Some(ShapeEdit::Save { shape, .. }) = editor.finish_pen(&[]) else {
            panic!("finishing a three-point pen should save a closed outline");
        };

        assert_eq!(shape.outline.contours.len(), 1);
        assert_eq!(shape.outline.contours[0].len(), 3);
        assert!(shape.outline.validate());
        assert!(editor.pen.is_none());
    }
}
