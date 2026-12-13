use glam::{Mat4, Quat, Vec3, vec3};
use venom::model::SceneObject;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Camera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub ortho: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0., 1.5, 1.),
            yaw: 0.34,
            pitch: 0.38,
            distance: 11.,
            ortho: false,
        }
    }
}

impl Camera {
    pub fn orientation(self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }
    pub fn matrix(self, aspect: f32) -> Mat4 {
        let view = Mat4::from_translation(-Vec3::Z * self.distance)
            * Mat4::from_quat(self.orientation().conjugate())
            * Mat4::from_translation(-self.target);
        let h = self.distance * 0.45;
        let w = h * aspect;
        let projection = if self.ortho {
            Mat4::orthographic_rh(-w, w, -h, h, -500000., 500000.)
        } else {
            Mat4::perspective_rh(
                2.0 * 0.45_f32.atan(),
                aspect,
                self.distance * 0.001,
                self.distance * 2000.,
            )
        };
        projection * view
    }
    pub fn fit(&mut self, objects: &[SceneObject], models: &super::Models, aspect: f32) {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        let rotation = self.orientation();
        for p in objects.iter().filter(|o| o.visible).flat_map(|o| {
            let transform = o.transform();
            if let Some(corners) = models.get(o) {
                corners.map(|p| transform.transform_point3(p)).to_vec()
            } else {
                o.patches().into_iter().flatten().collect()
            }
        }) {
            let p = rotation.conjugate() * p;
            min = min.min(p);
            max = max.max(p);
        }
        if !min.is_finite() {
            return;
        }
        self.target = rotation * ((min + max) * 0.5);
        let extent = (max - min) * 0.5;
        self.distance = ((extent.x / aspect).max(extent.y) * 2.8
            + if self.ortho { 0. } else { extent.z })
        .clamp(0.01, 1000000.);
    }
}

impl Camera {
    pub fn eye(self) -> Vec3 {
        self.target + self.orientation() * Vec3::Z * self.distance
    }
    /// World-space ray through a point in the viewport.
    pub fn ray(self, rect: eframe::egui::Rect, pos: eframe::egui::Pos2) -> Option<(Vec3, Vec3)> {
        let ndc = eframe::egui::vec2(
            (pos.x - rect.left()) / rect.width() * 2. - 1.,
            1. - (pos.y - rect.top()) / rect.height() * 2.,
        );
        let inverse = self.matrix(rect.aspect_ratio()).inverse();
        let near = inverse.project_point3(vec3(ndc.x, ndc.y, 0.));
        let far = inverse.project_point3(vec3(ndc.x, ndc.y, 1.));
        let direction = (far - near).normalize_or_zero();
        (direction != Vec3::ZERO).then_some((near, direction))
    }
    pub fn project(self, rect: eframe::egui::Rect, point: Vec3) -> Option<eframe::egui::Pos2> {
        let q = self.matrix(rect.aspect_ratio()) * point.extend(1.);
        (q.w > 0. && q.z >= 0. && q.z <= q.w).then(|| {
            rect.center()
                + eframe::egui::vec2(q.x * rect.width(), -q.y * rect.height()) * (0.5 / q.w)
        })
    }
    pub fn navigate(&mut self, ui: &eframe::egui::Ui, r: &eframe::egui::Response) {
        use eframe::egui::{Key, PointerButton};
        let d = r.drag_delta();
        if r.dragged_by(PointerButton::Middle) {
            self.target += self.orientation() * Vec3::new(-d.x, d.y, 0.) * self.distance * 0.9
                / r.rect.height();
        } else if r.dragged_by(PointerButton::Secondary)
            || (r.hovered() && ui.input(|i| i.pointer.secondary_down()))
        {
            let eye = self.target + self.orientation() * Vec3::Z * self.distance;
            if r.dragged_by(PointerButton::Secondary) {
                self.ortho = false;
                self.yaw -= d.x * 0.004;
                self.pitch = (self.pitch + d.y * 0.004).clamp(-1.56, 1.56);
                self.target = eye - self.orientation() * Vec3::Z * self.distance;
            }
            if !ui.ctx().text_edit_focused() {
                let movement = ui.input(|i| {
                    let axis = |a, b| (i.key_down(a) as i32 - i.key_down(b) as i32) as f32;
                    let dir = Vec3::new(
                        axis(Key::D, Key::A),
                        axis(Key::E, Key::Q),
                        axis(Key::S, Key::W),
                    );
                    if i.modifiers.command {
                        return Vec3::ZERO;
                    }
                    dir.normalize_or_zero()
                        * i.stable_dt.min(0.05)
                        * if i.modifiers.shift { 2. } else { 0.5 }
                });
                if movement != Vec3::ZERO {
                    self.target += self.orientation() * movement * self.distance;
                    ui.ctx().request_repaint();
                }
            }
        }
        if r.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.distance = (self.distance * (-scroll * 0.003).exp()).clamp(0.01, 1000000.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_center_ray_points_at_the_camera_target() {
        let camera = Camera::default();
        let rect = eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(0., 0.),
            eframe::egui::vec2(1280., 720.),
        );
        let (origin, direction) = camera.ray(rect, rect.center()).unwrap();
        let to_target = (camera.target - origin).normalize();
        assert!(direction.dot(to_target) > 0.9999);
    }
}
