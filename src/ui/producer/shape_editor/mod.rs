mod coordinates;
mod drag;
mod drag_target;
mod interaction;
mod preset;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, vec2};
use venom::{
    localization::{message, tr},
    model::{BezierNode, Outline, ProjectionShape},
    producer::ShapeEdit,
};

use crate::{
    dialog::{ConfirmAction, ConfirmDialog},
    selection::NodeRef,
    theme,
};
pub use coordinates::Coordinates;
use coordinates::{box_corners, handle};
use drag::ShapeDrag;
use drag_target::DragTarget;
pub use interaction::hit_shape;
use preset::Preset;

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
    delete: Option<String>,
    error: Option<String>,
    selection_event: Option<String>,
}

impl ShapeEditor {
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

    pub fn selected_nodes(&self) -> Vec<NodeRef> {
        self.nodes.iter().copied().map(NodeRef::from).collect()
    }

    pub fn clear_nodes(&mut self) {
        self.nodes.clear();
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.pen_start.is_some()
    }

    pub fn confirming_delete(&self) -> bool {
        self.delete.is_some()
    }

    pub fn suspend(&mut self) {
        self.delete = None;
        self.drag = None;
        self.draft = None;
        self.pen = None;
        self.pen_start = None;
    }

    fn select(&mut self, id: String) {
        if self.selected.as_ref() != Some(&id) {
            self.nodes.clear();
            self.draft = None;
            self.delete = None;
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
        let name = std::iter::once(name.to_owned())
            .chain((2..).map(|index| format!("{name} {index}")))
            .find(|candidate| existing.iter().all(|shape| shape.name != *candidate))
            .expect("finite shapes always allow a new name");
        ProjectionShape {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            outline,
            feather: 0,
            locked: false,
            keep_inside: false,
        }
    }

    pub fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        shapes: &[ProjectionShape],
        extent: [i32; 2],
        users: impl Fn(&str) -> usize,
        editable: bool,
    ) -> Option<ShapeEdit> {
        if self.selected(shapes).is_none() && self.drag.is_none() {
            self.nodes.clear();
            self.selected = None;
            self.delete = None;
        }
        let mut result = None;
        ui.add_enabled_ui(editable, |ui| {
            if self.output.is_none() {
                ui.label(theme::title(tr("Projection surfaces")));
            }
            ui.menu_button(tr("Add shape"), |ui| {
                for preset in Preset::ALL {
                    if ui.button(preset.label()).clicked() {
                        self.suspend();
                        let outline =
                            preset.outline(extent.map(|v| v / 5), extent.map(|v| v * 3 / 5));
                        result = self.save(self.new_shape(outline, preset.label(), shapes));
                        ui.close();
                    }
                }
                if ui.button(tr("Pen")).clicked() {
                    self.pen = Some(Vec::new());
                    self.append_hole = false;
                    ui.close();
                }
            });
            if self.pen.is_some() {
                ui.weak(tr(
                    "Click for corners, drag for curves, click the start to close.",
                ));
            }
            if !shapes.is_empty() {
                ui.menu_button(
                    self.selected(shapes)
                        .map_or(tr("Shape"), |s| s.name.as_str()),
                    |ui| {
                        for shape in shapes {
                            if ui
                                .add(
                                    egui::Button::selectable(
                                        self.selected.as_ref() == Some(&shape.id),
                                        &shape.name,
                                    )
                                    .truncate(),
                                )
                                .clicked()
                            {
                                self.suspend();
                                self.select(shape.id.clone());
                                ui.close();
                            }
                        }
                    },
                );
            }
            if let Some(shape) = self.selected(shapes) {
                self.nodes.retain(|&(path, index)| {
                    shape
                        .outline
                        .contours
                        .get(path)
                        .is_some_and(|nodes| index < nodes.len())
                });
                let mut changed = self
                    .draft
                    .as_ref()
                    .filter(|draft| self.drag.is_none() && draft.id == shape.id)
                    .unwrap_or(shape)
                    .clone();
                ui.selectable_value(&mut self.edit_nodes, false, tr("Shape"));
                ui.selectable_value(&mut self.edit_nodes, true, tr("Nodes"));
                let mut save = false;
                ui.menu_button(tr("Properties"), |ui| {
                    let mut name = ui.data_mut(|data| {
                        data.get_temp::<String>(ui.scope_id())
                            .unwrap_or_else(|| shape.name.clone())
                    });
                    let response = ui.add_enabled(
                        !shape.locked,
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(96.)
                            .hint_text(tr("Name")),
                    );
                    if response.has_focus() {
                        ui.data_mut(|data| data.insert_temp(ui.scope_id(), name.clone()));
                    } else if response.lost_focus() {
                        ui.data_mut(|data| data.remove::<String>(ui.scope_id()));
                        changed.name = name.trim().into();
                        save |= changed.name != shape.name;
                    }
                    save |= ui.checkbox(&mut changed.locked, tr("Locked")).changed();
                    ui.add_enabled_ui(!shape.locked, |ui| {
                        if self.output.is_some() {
                            save |= ui
                                .radio_value(&mut changed.keep_inside, false, tr("Hide inside"))
                                .changed();
                            save |= ui
                                .radio_value(&mut changed.keep_inside, true, tr("Keep inside"))
                                .changed();
                        }
                        let feather = ui.add(
                            egui::DragValue::new(&mut changed.feather)
                                .range(0..=ProjectionShape::MAX_FEATHER)
                                .prefix(format!("{} ", tr("Feather")))
                                .suffix(" px"),
                        );
                        if feather.dragged() {
                            self.draft = Some(changed.clone());
                        }
                        save |= feather.drag_stopped() || (feather.changed() && !feather.dragged());
                        if ui.button(tr("Draw hole")).clicked() {
                            self.pen = Some(Vec::new());
                            self.append_hole = true;
                        }
                        if ui.button(tr("Delete shape…")).clicked() {
                            self.delete = Some(shape.id.clone());
                        }
                    });
                });
                if save {
                    self.draft = None;
                    result = self.save(changed);
                }
                if self.delete.as_ref() == Some(&shape.id) {
                    let choice = ConfirmDialog::new(
                        ("shape-editor-delete", &self.output, &shape.id),
                        tr("Delete shape"),
                        message(
                            "Delete shape? Referenced cues: {count}",
                            &[("count", &users(&shape.id))],
                        ),
                    )
                    .primary(tr("Delete"))
                    .danger()
                    .show(ui.ctx());
                    if let Some(choice) = choice {
                        self.delete = None;
                        if choice == ConfirmAction::Primary {
                            result = Some(ShapeEdit::Delete {
                                output: self.output.clone(),
                                id: shape.id.clone(),
                            });
                            self.nodes.clear();
                        }
                    }
                }
            }
            if let Some(error) = &self.error {
                ui.colored_label(theme::ERROR, error);
            }
        });
        result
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
                    Stroke::new(1.6, theme::ACCENT),
                ));
            }
            for point in positions {
                painter.circle_filled(point, 4.5, theme::ACCENT);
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
