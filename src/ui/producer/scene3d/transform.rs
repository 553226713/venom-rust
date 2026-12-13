use super::drag_target::DragTarget;
use super::{Camera, Primitive, SceneEdit, SceneObject, ScreenEdit, StageAction};
use eframe::egui::{Pos2, Vec2};
use glam::Vec3;
use std::borrow::Cow;
use venom::model::StageOutput;

/// Evaluate every drag from the press snapshot. Only the release enters document history.
pub(super) struct Transform {
    pub origin: Pos2,
    camera: Camera,
    metres: f32,
    source: DragTarget,
    resize: Option<Vec2>,
}

impl Transform {
    pub fn new(
        origin: Pos2,
        camera: Camera,
        point: Vec3,
        height: f32,
        source: DragTarget,
        resize: Option<Vec2>,
    ) -> Self {
        let depth = if camera.ortho {
            camera.distance
        } else {
            camera.distance - (camera.orientation().conjugate() * (point - camera.target)).z
        };
        Self {
            origin,
            camera,
            metres: depth.max(0.001) * 0.9 / height,
            source,
            resize,
        }
    }
    pub fn edit(&self, delta: Vec2) -> StageAction {
        let motion = self.camera.orientation() * Vec3::new(delta.x, -delta.y, 0.) * self.metres;
        let scale = self.resize.map_or(Vec2::splat(1.), |axis| {
            Vec2::new(1. + delta.x * axis.x, 1. - delta.y * axis.y)
        });
        match &self.source {
            DragTarget::Object(o) => {
                let mut object = o.clone();
                if let Some(axis) = self.resize {
                    // Keep the opposite edge of a floor-anchored screen fixed in local space.
                    let (width, height) = match o.shape {
                        Primitive::Plane { width, height }
                        | Primitive::Box { width, height, .. } => (width, height),
                        Primitive::Cylinder { height, .. } | Primitive::Arc { height, .. } => {
                            (0., height)
                        }
                        _ => (0., 0.),
                    };
                    let dx = ((width * scale.x).clamp(0.01, 1000.) - width) * axis.x.signum() * 0.5;
                    let dy = if axis.y < 0. {
                        height - (height * scale.y).clamp(0.01, 1000.)
                    } else {
                        0.
                    };
                    object.position += o.transform().transform_vector3(Vec3::new(
                        if width > 0. { dx } else { 0. },
                        if height > 0. { dy } else { 0. },
                        0.,
                    ));
                }
                StageAction::Scene(SceneEdit::CommitDrag(Self::object(
                    object,
                    motion,
                    scale,
                    self.resize.is_some(),
                )))
            }
            DragTarget::Projector(o) => StageAction::Screen(Box::new(ScreenEdit::CommitDrag(
                Self::projector((**o).clone(), motion, 1.),
            ))),
        }
    }
    pub fn matches(&self, object: Option<&str>, projector: Option<&str>) -> bool {
        match &self.source {
            DragTarget::Object(o) => object == Some(o.id.as_str()),
            DragTarget::Projector(o) => projector == Some(o.id.as_str()),
        }
    }
    pub fn object(mut o: SceneObject, motion: Vec3, scale: Vec2, resize: bool) -> SceneObject {
        if !resize {
            o.position = (o.position + motion).clamp(Vec3::splat(-10000.), Vec3::splat(10000.));
        } else {
            let length = |v: &mut f32, k: f32| *v = (*v * k).clamp(0.01, 1000.);
            match &mut o.shape {
                Primitive::Plane { width, height } => {
                    length(width, scale.x);
                    length(height, scale.y);
                }
                Primitive::Box {
                    width,
                    height,
                    depth,
                } => {
                    length(width, scale.x);
                    length(height, scale.y);
                    if scale.x == scale.y {
                        length(depth, scale.x);
                    }
                }
                Primitive::Arc { radius, height, .. } | Primitive::Cylinder { radius, height } => {
                    length(radius, scale.x);
                    length(height, scale.y);
                }
                Primitive::Glb { .. } | Primitive::Obj { .. } => {
                    let z = if scale.x == scale.y { scale.x } else { 1. };
                    o.scale = (o.scale * Vec3::new(scale.x, scale.y, z))
                        .clamp(Vec3::splat(0.01), Vec3::splat(100.));
                }
            }
        }
        o
    }
    pub fn projector(mut o: StageOutput, motion: Vec3, scale: f32) -> StageOutput {
        let p = o.projector.as_mut().unwrap();
        p.position = (p.position + motion).clamp(Vec3::splat(-10000.), Vec3::splat(10000.));
        p.throw_ratio = (p.throw_ratio / scale).clamp(0.05, 20.);
        o
    }
    pub fn preview(
        edit: StageAction,
        scene: &mut Cow<'_, [SceneObject]>,
        outputs: &mut Cow<'_, [StageOutput]>,
    ) {
        match edit {
            StageAction::Scene(SceneEdit::CommitDrag(o)) => {
                if let Some(i) = scene.iter().position(|a| a.id == o.id) {
                    scene.to_mut()[i] = o;
                }
            }
            StageAction::Screen(edit) => {
                if let ScreenEdit::CommitDrag(o) = *edit
                    && let Some(i) = outputs.iter().position(|a| a.id == o.id)
                {
                    outputs.to_mut()[i] = o;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use venom::model::Stage;
    #[test]
    fn resizing_a_rotated_plane_keeps_opposite_edge_in_place() {
        let mut wall = SceneObject::new(
            Primitive::Plane {
                width: 4.,
                height: 3.,
            },
            "Wall".into(),
        );
        wall.rotation.y = 45.;
        wall.scale.x = 2.;
        let edge = wall.patches()[0][0];
        let drag = Transform::new(
            Pos2::ZERO,
            Camera::default(),
            Vec3::ZERO,
            300.,
            DragTarget::Object(wall),
            Some(Vec2::new(0.01, 0.)),
        );
        let StageAction::Scene(SceneEdit::CommitDrag(next)) = drag.edit(Vec2::new(50., 0.)) else {
            panic!()
        };
        assert_eq!(
            next.shape,
            Primitive::Plane {
                width: 6.,
                height: 3.
            }
        );
        assert!(next.patches()[0][0].distance(edge) < 0.00001);
    }

    #[test]
    fn projector_drag_tracks_cursor_without_changing_lens() {
        let camera = Camera::default();
        let rect = eframe::egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(600., 400.));
        let mut output = ScreenEdit::new_projector(&Stage::default());
        let point = Vec3::new(1., 1., 2.);
        output.projector.as_mut().unwrap().position = point;
        let start = camera.project(rect, point).unwrap();
        let drag = Transform::new(
            start,
            camera,
            point,
            rect.height(),
            DragTarget::Projector(Box::new(output)),
            None,
        );
        let delta = Vec2::new(45., -33.);
        let StageAction::Screen(edit) = drag.edit(delta) else {
            panic!()
        };
        let ScreenEdit::CommitDrag(next) = *edit else {
            panic!()
        };
        let p = next.projector.unwrap();
        assert_eq!(p.throw_ratio, 1.);
        assert!(
            camera
                .project(rect, p.position)
                .unwrap()
                .distance(start + delta)
                < 0.001
        );
    }
}
