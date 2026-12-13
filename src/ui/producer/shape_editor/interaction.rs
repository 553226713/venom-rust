use eframe::egui::{self, Key, PointerButton, Pos2, Rect, vec2};
use venom::{
    localization::tr,
    model::{BezierNode, Outline, ProjectionShape},
    producer::ShapeEdit,
};

use super::coordinates::add;
use super::{Coordinates, DragTarget, ShapeDrag, ShapeEditor, box_corners, handle};

impl ShapeEditor {
    pub fn interact(
        &mut self,
        response: &egui::Response,
        coords: &Coordinates,
        shapes: &[ProjectionShape],
        pixels: [usize; 2],
    ) -> Option<ShapeEdit> {
        let input = &response.ctx;
        if (self.pen.is_some() || self.drag.is_some() || self.draft.is_some())
            && input.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.suspend();
            return None;
        }
        if self.pen.is_some() {
            return self.pen_input(response, coords, shapes);
        }

        let point = crate::scene3d::drag_position(response);
        let modifiers = input.input(|i| i.modifiers);
        if response.drag_started_by(PointerButton::Primary)
            && let Some(point) = point
        {
            let start = point - response.total_drag_delta().unwrap_or_default();
            let target = self
                .selected(shapes)
                .and_then(|shape| {
                    self.target(coords, shape, start)
                        .map(|target| (shape, target))
                })
                .or_else(|| {
                    (!self.edit_nodes)
                        .then(|| hit_shape(coords, shapes, start))
                        .flatten()
                        .map(|shape| (shape, DragTarget::Move))
                });
            if let Some((shape, target)) = target
                && !shape.locked
            {
                response.request_focus();
                self.select(shape.id.clone());
                if let DragTarget::Node(path, index) = target
                    && !self.nodes.contains(&(path, index))
                {
                    if !modifiers.shift && !modifiers.command {
                        self.nodes.clear();
                    }
                    self.nodes.push((path, index));
                }
                self.drag = Some(ShapeDrag {
                    original: shape.clone(),
                    target,
                    start,
                });
            }
        }

        if let Some(drag) = &self.drag {
            if let Some(point) = point {
                if matches!(drag.target, DragTarget::Box) {
                    let rect = Rect::from_two_pos(drag.start, point);
                    self.nodes = drag
                        .original
                        .outline
                        .contours
                        .iter()
                        .enumerate()
                        .flat_map(|(p, nodes)| {
                            nodes.iter().enumerate().filter_map(move |(n, node)| {
                                rect.contains(coords.to_screen(node.position.map(f64::from)))
                                    .then_some((p, n))
                            })
                        })
                        .collect();
                } else {
                    self.draft = Some(drag.update(coords, &self.nodes, point));
                }
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                self.drag = None;
                if let Some(shape) = self.draft.take() {
                    return self.save(shape);
                }
            }
            return None;
        }

        if response.clicked_by(PointerButton::Primary)
            && let Some(point) = point
        {
            response.request_focus();
            if let Some(shape) = self
                .selected(shapes)
                .filter(|shape| self.edit_nodes && !shape.locked)
            {
                if let Some(DragTarget::Node(path, index)) = self.target(coords, shape, point) {
                    if modifiers.shift || modifiers.command {
                        if let Some(index) =
                            self.nodes.iter().position(|entry| *entry == (path, index))
                        {
                            self.nodes.remove(index);
                        } else {
                            self.nodes.push((path, index));
                        }
                    } else {
                        self.nodes = vec![(path, index)];
                    }
                    return None;
                }
                if modifiers.command
                    && let Some((contour, edge, t)) = coords.nearest_segment(&shape.outline, point)
                {
                    let mut shape = shape.clone();
                    Outline::insert(&mut shape.outline.contours[contour], edge, t);
                    self.nodes = vec![(contour, edge + 1)];
                    return self.save(shape);
                }
            }
            if let Some(shape) = hit_shape(coords, shapes, point) {
                self.select(shape.id.clone());
                if response.double_clicked_by(PointerButton::Primary) {
                    self.edit_nodes = true;
                }
            } else {
                self.nodes.clear();
            }
        }

        let mut action = None;
        if let Some(shape) = self
            .selected(shapes)
            .filter(|shape| !shape.locked && self.edit_nodes)
        {
            if response.secondary_clicked()
                && let Some(point) = point
                && let Some(DragTarget::Node(contour, index)) = self.target(coords, shape, point)
                && !self.nodes.contains(&(contour, index))
            {
                self.nodes = vec![(contour, index)];
            }
            if !self.nodes.is_empty() {
                response.context_menu(|ui| {
                    for (label, smooth) in [("Corner node", false), ("Smooth node", true)] {
                        if ui.button(tr(label)).clicked() {
                            let mut updated = shape.clone();
                            for &(path, index) in &self.nodes {
                                let nodes = &mut updated.outline.contours[path];
                                let len = nodes.len();
                                let next = nodes[(index + 1) % len].position;
                                let prev = nodes[(index + len - 1) % len].position;
                                let node = &mut nodes[index];
                                node.smooth = smooth;
                                if smooth {
                                    let tangent = std::array::from_fn::<_, 2, _>(|axis| {
                                        (next[axis] - prev[axis]) / 6
                                    });
                                    node.outgoing = tangent;
                                    node.incoming = tangent.map(|value| -value);
                                }
                            }
                            action = self.save(updated);
                            ui.close();
                        }
                    }
                    if ui.button(tr("Delete nodes")).clicked() {
                        action = self.delete_nodes(shape);
                        ui.close();
                    }
                });
                if response.has_focus() {
                    let delta = input.input(|i| {
                        let step = if i.modifiers.shift { 10.0 } else { 1.0 };
                        let axis = |positive, negative| {
                            (i.key_pressed(positive) as i32 - i.key_pressed(negative) as i32) as f32
                                * step
                        };
                        vec2(
                            axis(Key::ArrowRight, Key::ArrowLeft),
                            axis(Key::ArrowDown, Key::ArrowUp),
                        )
                    });
                    if delta != egui::Vec2::ZERO {
                        let step = std::array::from_fn(|axis| {
                            ([delta.x, delta.y][axis] * coords.extent[axis] as f32
                                / pixels[axis] as f32)
                                .round() as i32
                        });
                        let mut updated = shape.clone();
                        for &(path, index) in &self.nodes {
                            let node = &mut updated.outline.contours[path][index];
                            node.position = add(node.position, step);
                        }
                        action = self.save(updated);
                    }
                }
            }
        }
        action
    }

    fn delete_nodes(&mut self, shape: &ProjectionShape) -> Option<ShapeEdit> {
        let mut updated = shape.clone();
        for (path, nodes) in updated.outline.contours.iter_mut().enumerate() {
            let mut index = 0;
            nodes.retain(|_| {
                let keep = !self.nodes.contains(&(path, index));
                index += 1;
                keep
            });
        }
        if updated
            .outline
            .contours
            .first()
            .is_some_and(|nodes| nodes.len() < 3)
        {
            self.error = Some(tr("A closed outline needs at least three nodes.").into());
            return None;
        }
        updated.outline.contours.retain(|nodes| nodes.len() >= 3);
        let result = self.save(updated);
        if result.is_some() {
            self.nodes.clear();
        }
        result
    }

    fn target(
        &self,
        coords: &Coordinates,
        shape: &ProjectionShape,
        point: Pos2,
    ) -> Option<DragTarget> {
        if self.edit_nodes {
            for (contour, index) in self.nodes.iter().copied() {
                let Some(node) = shape
                    .outline
                    .contours
                    .get(contour)
                    .and_then(|nodes| nodes.get(index))
                else {
                    continue;
                };
                let position = coords.to_screen(node.position.map(f64::from));
                for side in 0..2 {
                    let end = coords.to_screen(handle(node, side));
                    if end.distance(position) > 2.0 && end.distance(point) < 7.0 {
                        return Some(DragTarget::Handle(contour, index, side));
                    }
                }
            }
            for (path, nodes) in shape.outline.contours.iter().enumerate() {
                for (index, node) in nodes.iter().enumerate() {
                    if coords
                        .to_screen(node.position.map(f64::from))
                        .distance(point)
                        < 8.0
                    {
                        return Some(DragTarget::Node(path, index));
                    }
                }
            }
            Some(DragTarget::Box)
        } else {
            let rect = coords.bounds(&shape.outline);
            if (rect.center_top() - vec2(0.0, 20.0)).distance(point) < 8.0 {
                return Some(DragTarget::Rotate);
            }
            if let Some(corner) = box_corners(rect)
                .iter()
                .position(|corner| corner.distance(point) < 8.0)
            {
                return Some(DragTarget::Resize(corner));
            }
            coords
                .hit(&shape.outline, point)
                .then_some(DragTarget::Move)
        }
    }

    fn pen_input(
        &mut self,
        response: &egui::Response,
        coords: &Coordinates,
        shapes: &[ProjectionShape],
    ) -> Option<ShapeEdit> {
        let point = crate::scene3d::drag_position(response)?;
        let pen = self.pen.as_mut()?;
        if response.drag_started_by(PointerButton::Primary) {
            self.pen_start = Some(point - response.total_drag_delta().unwrap_or_default());
        }
        let incoming = if response.drag_stopped_by(PointerButton::Primary) {
            if let Some(start) = self.pen_start.take() {
                let vector = coords.delta(point - start);
                Some(BezierNode {
                    position: coords.to_model(start),
                    incoming: vector.map(|v| -v),
                    outgoing: vector,
                    smooth: true,
                })
            } else {
                None
            }
        } else if response.clicked_by(PointerButton::Primary) {
            if pen.len() >= 3
                && coords
                    .to_screen(pen[0].position.map(f64::from))
                    .distance(point)
                    < 9.0
            {
                let contour = pen.clone();
                let updated = if self.append_hole {
                    let mut shape = self.selected(shapes)?.clone();
                    shape.outline.contours.push(contour);
                    shape
                } else {
                    self.new_shape(
                        Outline {
                            contours: vec![contour],
                        },
                        tr("Custom shape"),
                        shapes,
                    )
                };
                let result = self.save(updated);
                if result.is_some() {
                    self.suspend();
                    self.edit_nodes = true;
                    self.nodes.clear();
                }
                return result;
            }
            Some(BezierNode::corner(coords.to_model(point)))
        } else {
            None
        };
        if let Some(node) = incoming
            && pen.len() < Outline::MAX_NODES
        {
            pen.push(node);
        }
        None
    }
}

pub fn hit_shape<'a>(
    coords: &Coordinates,
    shapes: &'a [ProjectionShape],
    point: Pos2,
) -> Option<&'a ProjectionShape> {
    shapes
        .iter()
        .rev()
        .find(|shape| coords.hit(&shape.outline, point))
}
