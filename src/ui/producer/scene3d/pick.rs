use super::{Camera, readback::Readback, viewport::Viewport};
use eframe::egui::{Context, Pos2, Rect};
use glam::{Mat4, Vec3, vec3};

pub(super) struct Pick {
    pub pos: Pos2,
    pub drag: bool,
    ndc: Vec3,
    inverse: Mat4,
    result: Readback<2>,
}
impl Pick {
    pub fn new(view: &Viewport, camera: Camera, rect: Rect, pos: Pos2, drag: bool) -> Self {
        let [w, h] = view.surface.size;
        let uv = (pos - rect.min) / rect.size();
        let x = ((uv.x * w as f32) as u32).min(w - 1);
        let y = ((uv.y * h as f32) as u32).min(h - 1);
        let ndc = vec3(
            (x as f32 + 0.5) * 2. / w as f32 - 1.,
            1. - (y as f32 + 0.5) * 2. / h as f32,
            0.,
        );
        Self {
            pos,
            drag,
            ndc,
            inverse: camera.matrix(rect.aspect_ratio()).inverse(),
            result: view.sample(x, y),
        }
    }
    pub fn poll(&self, view: &Viewport, ctx: &Context) -> Option<Option<(usize, Vec3)>> {
        let [id, z] = self.result.poll(&view.gpu, ctx)?;
        Some(id.checked_sub(1).map(|i| {
            (
                i as usize,
                self.inverse
                    .project_point3(self.ndc.with_z(f32::from_bits(z))),
            )
        }))
    }
}
