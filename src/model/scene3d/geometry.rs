use super::{Primitive, SceneObject};
use glam::{Vec3, vec3};

impl SceneObject {
    /// World-space surface patches. The arc faces +Z with its midpoint at the origin.
    pub fn patches(&self) -> Vec<[Vec3; 4]> {
        let mut faces = Vec::new();
        let transform = self.transform();
        let mut push =
            |points: [Vec3; 4]| faces.push(points.map(|p| transform.transform_point3(p)));
        match self.shape {
            Primitive::Glb { .. } | Primitive::Obj { .. } => {}
            Primitive::Plane { width, height } => {
                let x = Vec3::X * width * 0.5;
                let y = Vec3::Y * height;
                push([-x, x, x + y, y - x]);
            }
            Primitive::Box {
                width,
                height,
                depth,
            } => {
                let x = Vec3::X * width * 0.5;
                let z = Vec3::Z * depth * 0.5;
                let y = Vec3::Y * height;
                let corners = [z - x, z + x, x - z, -x - z];
                for i in 0..4 {
                    let a = corners[i];
                    let b = corners[(i + 1) % 4];
                    push([a, b, b + y, a + y]);
                }
                push(corners.map(|p| p + y));
                push([-x - z, x - z, x + z, z - x]);
            }
            Primitive::Cylinder { radius, height } | Primitive::Arc { radius, height, .. } => {
                let (angle, offset, caps) = match self.shape {
                    Primitive::Arc { degrees, .. } => (degrees.to_radians(), radius, false),
                    _ => (std::f32::consts::TAU, 0., true),
                };
                let n = ((angle.to_degrees() / 3.).ceil() as usize)
                    .max(2)
                    .next_multiple_of(2);
                let point = |i: usize| {
                    let t = (i as f32 / n as f32 - 0.5) * angle;
                    vec3(radius * t.sin(), 0., offset - radius * t.cos())
                };
                let y = Vec3::Y * height;
                for i in 0..n {
                    let a = point(i);
                    let b = point(i + 1);
                    push([a, b, b + y, a + y]);
                    if caps {
                        push([y, b + y, a + y, y]);
                        push([Vec3::ZERO, a, b, Vec3::ZERO]);
                    }
                }
            }
        }
        faces
    }
}
