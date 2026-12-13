use super::camera::Camera;
use super::{StageAction, transform::Transform};
use eframe::egui::Pos2;
use glam::{EulerRot, Mat3, Quat, Vec3};
use venom::{
    model::{Projector, SceneObject, StageOutput},
    producer::ScreenEdit,
};

pub(super) struct AimHandle {
    pub id: String,
    pub screen: Pos2,
    pub target: Vec3,
    pub metres: f32,
}

pub(super) struct ZoomHandle {
    pub id: String,
    pub screen: Pos2,
    pub aim_screen: Pos2,
    pub ratio: f32,
    pub radius: f32,
}

pub(super) enum ProjectorDrag {
    Aim {
        output: StageOutput,
        origin: Pos2,
        target: Vec3,
        metres: f32,
        camera: Camera,
    },
    Zoom {
        output: StageOutput,
        aim_screen: Pos2,
        start_ratio: f32,
        start_radius: f32,
    },
}

impl ProjectorDrag {
    pub fn edit(&self, pointer: Pos2) -> Option<StageAction> {
        match self {
            Self::Aim {
                output,
                origin,
                target,
                metres,
                camera,
            } => {
                let delta = pointer - *origin;
                let target =
                    *target + camera.orientation() * Vec3::new(delta.x, -delta.y, 0.) * *metres;
                let mut output = output.clone();
                let projector = output.projector.as_mut()?;
                projector.rotation = look_rotation(projector.position, target);
                Some(StageAction::Screen(Box::new(ScreenEdit::CommitDrag(
                    output,
                ))))
            }
            Self::Zoom {
                output,
                aim_screen,
                start_ratio,
                start_radius,
            } => {
                let radius = (pointer - *aim_screen).length().max(4.0);
                let ratio = (*start_ratio * *start_radius / radius).clamp(0.05, 20.0);
                let mut output = output.clone();
                output.projector.as_mut()?.throw_ratio = ratio;
                Some(StageAction::Screen(Box::new(ScreenEdit::CommitDrag(
                    output,
                ))))
            }
        }
    }

    pub fn preview(
        &self,
        pointer: Pos2,
        scene: &mut std::borrow::Cow<'_, [SceneObject]>,
        outputs: &mut std::borrow::Cow<'_, [StageOutput]>,
    ) {
        if let Some(edit) = self.edit(pointer) {
            Transform::preview(edit, scene, outputs);
        }
    }
}

pub(super) fn orientation(projector: &Projector) -> Quat {
    let [x, y, z] = projector.rotation.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::ZYX, z, y, x)
}

pub(super) fn forward(projector: &Projector) -> Vec3 {
    orientation(projector) * Vec3::NEG_Z
}

pub(super) fn right(projector: &Projector) -> Vec3 {
    orientation(projector) * Vec3::X
}

pub(super) fn up(projector: &Projector) -> Vec3 {
    orientation(projector) * Vec3::Y
}

/// Euler angles in the same order as `Projector::matrix` expects.
pub(super) fn look_rotation(position: Vec3, target: Vec3) -> Vec3 {
    let direction = target - position;
    if direction.length_squared() < 1e-8 {
        return Vec3::ZERO;
    }
    let rotation = Quat::from_rotation_arc(Vec3::NEG_Z, direction.normalize());
    let (z, y, x) = rotation.to_euler(EulerRot::ZYX);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

/// Direction of an image-space corner through the projector lens.
pub(super) fn image_ray(projector: &Projector, aspect: f32, x: f32, y: f32) -> Vec3 {
    let half_width = 0.5 / projector.throw_ratio;
    let half_height = half_width / aspect;
    forward(projector) + right(projector) * (x * half_width) + up(projector) * (y * half_height)
}

/// Distance to the closest visible surface along the projector's centre ray.
/// The fallback keeps projector outlines stable when the projector points at
/// empty space instead of tying their length to the editor camera.
pub(super) fn aim_distance(projector: &Projector, objects: &[SceneObject]) -> f32 {
    nearest_hit(projector, objects)
        .map(|(distance, ..)| distance)
        .unwrap_or(10.0)
}

/// Intersects the four image corners with the first visible surface hit by
/// the projector's centre ray.
#[cfg(test)]
pub(super) fn footprint(
    projector: &Projector,
    objects: &[SceneObject],
    aspect: f32,
) -> Option<[Vec3; 4]> {
    footprint_on(projector, objects, aspect).map(|(quad, _, _)| quad)
}

/// Footprint plus the object and patch it lands on, for clipping the outline
/// to the visible screen.
pub(super) fn footprint_on(
    projector: &Projector,
    objects: &[SceneObject],
    aspect: f32,
) -> Option<([Vec3; 4], usize, usize)> {
    let origin = projector.position;
    let (_, point, normal, object, patch) = nearest_hit(projector, objects)?;
    let mut quad = [Vec3::ZERO; 4];
    for (i, (x, y)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
        .into_iter()
        .enumerate()
    {
        let ray = image_ray(projector, aspect, x, y);
        let denominator = ray.dot(normal);
        if denominator.abs() < 1e-6 {
            return None;
        }
        let t = (point - origin).dot(normal) / denominator;
        if t <= 0. {
            return None;
        }
        quad[i] = origin + ray * t;
    }
    Some((quad, object, patch))
}

fn nearest_hit(
    projector: &Projector,
    objects: &[SceneObject],
) -> Option<(f32, Vec3, Vec3, usize, usize)> {
    let origin = projector.position;
    let direction = forward(projector);
    let mut nearest: Option<(f32, Vec3, Vec3, usize, usize)> = None;
    for (object_index, object) in objects.iter().enumerate() {
        if !object.visible {
            continue;
        }
        for (patch_index, patch) in object.patches().iter().enumerate() {
            for triangle in [(0, 1, 2), (0, 2, 3)] {
                let (a, b, c) = (patch[triangle.0], patch[triangle.1], patch[triangle.2]);
                let Some(distance) = ray_triangle(origin, direction, a, b, c) else {
                    continue;
                };
                if nearest.is_some_and(|(best, ..)| distance >= best) {
                    continue;
                }
                let mut normal = (b - a).cross(c - a);
                if normal.length_squared() < 1e-10 {
                    continue;
                }
                normal = normal.normalize();
                if normal.dot(origin - (origin + direction * distance)) < 0. {
                    normal = -normal;
                }
                nearest = Some((
                    distance,
                    origin + direction * distance,
                    normal,
                    object_index,
                    patch_index,
                ));
            }
        }
    }
    nearest
}

/// Places and aims a projector so its image covers the clicked surface.
pub(super) fn place_on_object(
    output: &StageOutput,
    object: &SceneObject,
    hit: Vec3,
    camera: Camera,
) -> Option<StageOutput> {
    let patches = object.patches();
    if patches.is_empty() {
        let eye = camera.target + camera.orientation() * Vec3::Z * camera.distance;
        let direction = (eye - hit).normalize_or(Vec3::Z);
        let distance = (eye - hit).length().clamp(2., 30.) * 0.7;
        let mut projector = output.projector.clone()?;
        projector.enabled = true;
        projector.position =
            (hit + direction * distance).clamp(Vec3::splat(-10000.), Vec3::splat(10000.));
        projector.rotation = look_rotation(projector.position, hit);
        projector.points.clear();
        let mut output = output.clone();
        output.projector = Some(projector);
        output.visible = true;
        return Some(output);
    }
    let patch = patches.iter().min_by(|a, b| {
        patch_center(a)
            .distance_squared(hit)
            .total_cmp(&patch_center(b).distance_squared(hit))
    })?;
    let eye = camera.target + camera.orientation() * Vec3::Z * camera.distance;
    place_region(output, patch, [0., 0., 1., 1.], eye)
}

/// The four world-space corners of a normalized UV rectangle on a patch.
pub(super) fn region_quad(patch: &[Vec3; 4], region: [f32; 4]) -> [Vec3; 4] {
    let [u0, v0, u1, v1] = region;
    let (u0, u1) = (u0.min(u1).clamp(0., 1.), u0.max(u1).clamp(0., 1.));
    let (v0, v1) = (v0.min(v1).clamp(0., 1.), v0.max(v1).clamp(0., 1.));
    let corner = |u: f32, v: f32| {
        patch[0]
            .lerp(patch[1], u)
            .lerp(patch[3].lerp(patch[2], u), v)
    };
    [
        corner(u0, v0),
        corner(u1, v0),
        corner(u1, v1),
        corner(u0, v1),
    ]
}

/// Rotation in `Projector::matrix` Euler order that keeps the image upright
/// relative to a surface patch instead of rolling with the shortest arc.
pub(super) fn rotation_from_basis(forward: Vec3, right: Vec3, up: Vec3) -> Vec3 {
    let rotation = Quat::from_mat3(&Mat3::from_cols(right, up, -forward));
    let (z, y, x) = rotation.to_euler(EulerRot::ZYX);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

/// Places a projector so its raster covers a normalized rectangle on a patch.
pub(super) fn place_region(
    output: &StageOutput,
    patch: &[Vec3; 4],
    region: [f32; 4],
    eye: Vec3,
) -> Option<StageOutput> {
    let quad = region_quad(patch, region);
    let [a, b, c, d] = quad;
    if (b - a).length_squared() < 1e-8 || (d - a).length_squared() < 1e-8 {
        return None;
    }
    let center = (a + b + c + d) * 0.25;
    let mut normal = (b - a).cross(d - a).normalize_or_zero();
    if normal == Vec3::ZERO {
        return None;
    }
    if normal.dot(eye - center) < 0. {
        normal = -normal;
    }
    let forward = -normal;
    let up_hint = (patch[3] - patch[0]).normalize_or_zero();
    let right = forward.cross(up_hint).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();
    if right == Vec3::ZERO || up == Vec3::ZERO {
        return None;
    }
    let width = (b - a).length();
    let height = (d - a).length();
    let mut projector = output.projector.clone()?;
    let aspect = output.width.get() as f32 / output.height.get() as f32;
    let distance = (width * projector.throw_ratio).max(height * projector.throw_ratio * aspect);
    projector.enabled = true;
    projector.position =
        (center + normal * distance).clamp(Vec3::splat(-10000.), Vec3::splat(10000.));
    projector.rotation = rotation_from_basis(forward, right, up);
    projector.points.clear();
    let mut output = output.clone();
    output.projector = Some(projector);
    output.visible = true;
    Some(output)
}

fn patch_center(patch: &[Vec3; 4]) -> Vec3 {
    patch.iter().copied().sum::<Vec3>() * 0.25
}

pub(super) fn ray_triangle(
    origin: Vec3,
    direction: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
) -> Option<f32> {
    let edge1 = b - a;
    let edge2 = c - a;
    let p = direction.cross(edge2);
    let determinant = edge1.dot(p);
    if determinant.abs() < 1e-7 {
        return None;
    }
    let inverse = 1. / determinant;
    let t = origin - a;
    let u = t.dot(p) * inverse;
    if !(0. ..=1.).contains(&u) {
        return None;
    }
    let q = t.cross(edge1);
    let v = direction.dot(q) * inverse;
    if v < 0. || u + v > 1. {
        return None;
    }
    let distance = edge2.dot(q) * inverse;
    (distance > 1e-4).then_some(distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use venom::{
        model::{Primitive, Stage},
        producer::ScreenEdit,
    };

    #[test]
    fn look_rotation_faces_the_target() {
        let position = Vec3::new(2., 1.5, 8.);
        let target = Vec3::new(-1., 2., 0.);
        let projector = Projector {
            position,
            rotation: look_rotation(position, target),
            ..Default::default()
        };
        let expected = (target - position).normalize();
        assert!(forward(&projector).dot(expected) > 0.999);
        let image = projector
            .project(target, glam::Vec2::new(1920., 1080.))
            .unwrap();
        assert!((image - glam::Vec2::new(960., 540.)).length() < 0.5);
    }

    #[test]
    fn footprint_lands_on_the_screen_plane_and_auto_place_covers_it() {
        let screen = SceneObject::new(
            Primitive::Plane {
                width: 4.,
                height: 3.,
            },
            "Screen".into(),
        );
        let projector = Projector {
            position: Vec3::new(0., 1.5, 10.),
            ..Default::default()
        };
        let quad = footprint(&projector, std::slice::from_ref(&screen), 16. / 9.).unwrap();
        assert!(quad.iter().all(|point| point.z.abs() < 0.01));

        let mut output = ScreenEdit::new_projector(&Stage::default());
        output.projector.as_mut().unwrap().position = projector.position;
        let placed =
            place_on_object(&output, &screen, Vec3::new(0., 1.5, 0.), Camera::default()).unwrap();
        let placed = placed.projector.unwrap();
        assert!(placed.position.z > 0.);
        assert!(footprint(&placed, &[screen], 16. / 9.).is_some());
    }

    #[test]
    fn region_placement_targets_the_requested_half_without_rolling() {
        let screen = SceneObject::new(
            Primitive::Plane {
                width: 8.,
                height: 2.25,
            },
            "Screen".into(),
        );
        let patch = screen.patches()[0];
        let eye = Vec3::new(0., 2., 10.);
        let output = ScreenEdit::new_projector(&Stage::default());
        let region = [0., 0., 0.55, 1.];
        let placed = place_region(&output, &patch, region, eye).unwrap();
        let projector = placed.projector.as_ref().unwrap();
        let center = region_quad(&patch, region).iter().sum::<Vec3>() * 0.25;
        assert!(forward(projector).dot((center - projector.position).normalize()) > 0.999);
        assert!(up(projector).dot(Vec3::Y) > 0.999);
        let quad = footprint(projector, std::slice::from_ref(&screen), 16. / 9.).unwrap();
        assert!(quad.iter().all(|point| point.z.abs() < 0.01));
        let width = (quad[1] - quad[0]).length();
        assert!((4.4..=4.8).contains(&width), "covered {width}");
    }
}
