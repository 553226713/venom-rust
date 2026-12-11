use eframe::egui::{Pos2, Vec2, pos2};
use venom::model::ProjectionShape;

use super::coordinates::{Coordinates, add, box_corners};

use super::drag_target::DragTarget;

pub struct ShapeDrag {
    pub original: ProjectionShape,
    pub target: DragTarget,
    pub start: Pos2,
}

impl ShapeDrag {
    pub fn update(
        &self,
        coordinates: &Coordinates,
        selection: &[(usize, usize)],
        pointer: Pos2,
    ) -> ProjectionShape {
        let mut shape = self.original.clone();
        let delta = coordinates.delta(pointer - self.start);
        match self.target {
            DragTarget::Node(_, _) => {
                for &(contour, index) in selection {
                    let node = &mut shape.outline.contours[contour][index];
                    node.position = add(node.position, delta);
                }
            }
            DragTarget::Handle(contour, index, which) => {
                let node = &mut shape.outline.contours[contour][index];
                let (active, other) = if which == 0 {
                    (&mut node.incoming, &mut node.outgoing)
                } else {
                    (&mut node.outgoing, &mut node.incoming)
                };
                *active = add(*active, delta);
                if node.smooth {
                    let length = |v: [i32; 2]| f64::from(v[0]).hypot(f64::from(v[1]));
                    let active_len = length(*active);
                    if active_len > 0.0 {
                        let factor = length(*other) / active_len;
                        *other = active.map(|value| (-f64::from(value) * factor).round() as i32);
                    }
                }
            }
            DragTarget::Move => {
                for node in shape.outline.contours.iter_mut().flatten() {
                    node.position = add(node.position, delta);
                }
            }
            DragTarget::Resize(corner) => {
                let corners = box_corners(coordinates.bounds(&shape.outline));
                let anchor = corners[(corner + 2) % 4];
                let arm = corners[corner] - anchor;
                let ratio = Vec2::new(
                    (1.0 + (pointer.x - self.start.x) / arm.x).clamp(0.03, 100.0),
                    (1.0 + (pointer.y - self.start.y) / arm.y).clamp(0.03, 100.0),
                );
                transform(&mut shape, coordinates, |point| {
                    anchor + (point - anchor) * ratio
                });
            }
            DragTarget::Rotate => {
                let center = coordinates.bounds(&shape.outline).center();
                let angle = (pointer - center).angle() - (self.start - center).angle();
                let (sin, cos) = angle.sin_cos();
                transform(&mut shape, coordinates, |point| {
                    let v = point - center;
                    pos2(
                        center.x + cos * v.x - sin * v.y,
                        center.y + sin * v.x + cos * v.y,
                    )
                });
            }
            DragTarget::Box => {}
        }
        shape
    }
}

fn transform(
    shape: &mut ProjectionShape,
    coordinates: &Coordinates,
    change: impl Fn(Pos2) -> Pos2,
) {
    for node in shape.outline.contours.iter_mut().flatten() {
        let pos = coordinates.to_screen(node.position.map(f64::from));
        let new = change(pos);
        let offset = |offset: [i32; 2]| {
            let end = coordinates.to_screen(add(node.position, offset).map(f64::from));
            coordinates.delta(change(end) - new)
        };
        node.incoming = offset(node.incoming);
        node.outgoing = offset(node.outgoing);
        node.position = coordinates.to_model(new);
    }
}
