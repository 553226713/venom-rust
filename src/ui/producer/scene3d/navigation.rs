use super::{Camera, theme};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, vec2};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};
use venom::localization::tr;

/// Viewport overlay. Axis directions are expressed in the same Y-up frame as Camera.
pub(super) struct Navigation {
    response: Response,
    center: Pos2,
    radius: f32,
    perspective: Rect,
}

const AXES: [(Vec3, &str, &str, f32, f32, Color32); 6] = [
    (
        Vec3::X,
        "X",
        "Right view",
        FRAC_PI_2,
        0.,
        Color32::from_rgb(248, 109, 122),
    ),
    (
        Vec3::NEG_X,
        "−X",
        "Left view",
        -FRAC_PI_2,
        0.,
        Color32::from_rgb(248, 109, 122),
    ),
    (
        Vec3::Y,
        "Y",
        "Top",
        0.,
        FRAC_PI_2,
        Color32::from_rgb(136, 218, 137),
    ),
    (
        Vec3::NEG_Y,
        "−Y",
        "Bottom view",
        0.,
        -FRAC_PI_2,
        Color32::from_rgb(136, 218, 137),
    ),
    (
        Vec3::Z,
        "Z",
        "Front",
        0.,
        0.,
        Color32::from_rgb(103, 175, 255),
    ),
    (
        Vec3::NEG_Z,
        "−Z",
        "Rear view",
        PI,
        0.,
        Color32::from_rgb(103, 175, 255),
    ),
];

impl Navigation {
    pub fn new(ui: &mut Ui, viewport: Rect) -> Option<Self> {
        let radius = ((viewport.height() - 45.) * 0.5)
            .min((viewport.width() - 16.) * 0.5)
            .min((viewport.width() * 0.10).clamp(42., 58.));
        if radius < 39. {
            return None;
        }
        let center = viewport.right_top() + vec2(-radius - 8., radius + 8.);
        let perspective = Rect::from_center_size(center + vec2(0., radius + 15.), vec2(78., 23.));
        let bounds = Rect::from_min_max(
            center - vec2(radius, radius),
            egui::pos2(center.x + radius, perspective.bottom()),
        );
        let response = ui.interact(
            bounds,
            ui.scope_id().with("scene-navigation"),
            Sense::click_and_drag(),
        );
        Some(Self {
            response,
            center,
            radius,
            perspective,
        })
    }

    pub fn active(&self) -> bool {
        self.response.hovered()
            || self.response.is_pointer_button_down_on()
            || self.response.drag_stopped()
            || self.response.clicked()
    }

    /// Draw distant ends first. When looking directly down an axis, clicking
    /// the center reverses that view so the hidden end is always accessible.
    fn nodes(&self, camera: Camera) -> [(usize, Pos2, f32); 6] {
        let inverse = camera.orientation().conjugate();
        let mut nodes = std::array::from_fn(|i| {
            let d = inverse * AXES[i].0;
            let offset = vec2(d.x, -d.y);
            let projected = if offset.length_sq() < 0.00001 {
                egui::Vec2::ZERO
            } else {
                offset.normalized() * (self.radius - 12.) * offset.length().max(0.55)
            };
            (i, self.center + projected, d.z)
        });
        nodes.sort_by(|a, b| a.2.total_cmp(&b.2));
        nodes
    }
    fn hit(&self, camera: Camera, pos: Pos2) -> Option<usize> {
        self.nodes(camera)
            .into_iter()
            .rev()
            .find(|(_, p, _)| p.distance(pos) <= 12.)
            .map(|(i, p, _)| {
                if p == self.center && camera.ortho {
                    i ^ 1
                } else {
                    i
                }
            })
    }
    pub fn navigate(&self, camera: &mut Camera) {
        if self.response.dragged_by(egui::PointerButton::Primary) {
            let delta = self.response.drag_delta();
            camera.yaw -= delta.x * 0.012;
            camera.pitch = (camera.pitch + delta.y * 0.012).clamp(-FRAC_PI_2, FRAC_PI_2);
            camera.ortho = false;
        } else if self.response.clicked()
            && let Some(pos) = self.response.interact_pointer_pos()
        {
            if self.perspective.contains(pos) {
                let default = Camera::default();
                camera.yaw = default.yaw;
                camera.pitch = default.pitch;
                camera.ortho = false;
            } else if let Some(i) = self.hit(*camera, pos) {
                let (_, _, _, yaw, pitch, _) = AXES[i];
                camera.yaw = yaw;
                camera.pitch = pitch;
                camera.ortho = true;
            }
        }
    }
    pub fn paint(&self, ui: &Ui, camera: Camera) {
        let painter = ui.painter_at(self.response.rect.expand(2.));
        let pointer = self.response.hover_pos();
        let hovered = pointer.and_then(|p| self.hit(camera, p));
        let over_button = pointer.is_some_and(|p| self.perspective.contains(p));
        painter.circle(
            self.center,
            self.radius,
            Color32::from_black_alpha(if self.active() { 140 } else { 78 }),
            Stroke::new(1., theme::BORDER),
        );
        let nodes = self.nodes(camera);
        for (i, p, _) in nodes {
            let color = AXES[i].5;
            painter.line_segment(
                [self.center, p],
                Stroke::new(if i % 2 == 0 { 2. } else { 1. }, color),
            );
        }
        for (i, p, depth) in nodes {
            if p == self.center && depth < 0. {
                continue;
            }
            let (_, label, _, _, _, color) = AXES[i];
            let hot = hovered == Some(i) || (p == self.center && hovered == Some(i ^ 1));
            let filled = i % 2 == 0 || hot || p == self.center;
            let outline = if hot || p == self.center {
                Stroke::new(2., theme::TEXT)
            } else {
                Stroke::new(1., color)
            };
            painter.circle(
                p,
                if hot { 11. } else { 9.5 },
                if filled { color } else { theme::PANEL },
                outline,
            );
            painter.text(
                p,
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(11.),
                if filled { theme::BACKGROUND } else { color },
            );
        }
        let accent = !camera.ortho || over_button;
        painter.rect(
            self.perspective,
            6.,
            if accent { theme::BORDER } else { theme::CARD },
            Stroke::new(1., if accent { theme::ACCENT } else { theme::BORDER }),
            egui::StrokeKind::Inside,
        );
        painter.text(
            self.perspective.center(),
            Align2::CENTER_CENTER,
            tr("Perspective"),
            FontId::proportional(12.),
            theme::TEXT,
        );
        if !over_button {
            let hint = hovered.map_or("Orbit around the view center", |i| AXES[i].2);
            self.response
                .clone()
                .on_hover_text(tr(hint))
                .on_hover_cursor(egui::CursorIcon::Grab);
        } else {
            self.response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    fn frame(ctx: &egui::Context, camera: &mut Camera, events: Vec<Event>) -> [Pos2; 8] {
        let mut targets = [Pos2::ZERO; 8];
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640., 440.))),
                events,
                ..Default::default()
            },
            |ui| {
                let (rect, stage) =
                    ui.allocate_exact_size(vec2(600., 400.), Sense::click_and_drag());
                let nav = Navigation::new(ui, rect).unwrap();
                nav.navigate(camera);
                nav.paint(ui, *camera);
                for (i, pos, _) in nav.nodes(*camera) {
                    targets[i] = pos;
                }
                targets[6] = nav.perspective.center();
                targets[7] = nav.center;
                assert!(!stage.clicked() && !stage.dragged());
            },
        );
        out.textures_delta.clear();
        targets
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn axis_clicks_reverse_and_orbit_preserve_focus_and_do_not_select_objects() {
        let ctx = egui::Context::default();
        let initial = Camera {
            target: Vec3::new(-3., 4., 5.),
            distance: 21.,
            ..Default::default()
        };
        let mut camera = initial;
        let targets = frame(&ctx, &mut camera, vec![]);
        let click = |cam: &mut Camera, pos| {
            frame(&ctx, cam, vec![Event::PointerMoved(pos), button(pos, true)]);
            frame(&ctx, cam, vec![button(pos, false)]);
        };
        for i in 0..6 {
            click(&mut camera, targets[i]);
            assert!(camera.ortho);
            assert!((camera.orientation() * Vec3::Z).distance(AXES[i].0) < 1e-5);
            click(&mut camera, targets[7]);
            assert!((camera.orientation() * Vec3::Z).distance(-AXES[i].0) < 1e-5);
            click(&mut camera, targets[6]);
            assert!(camera == initial);
        }
        let p = targets[7] + vec2(8., 5.);
        let q = p + vec2(64., 30.);
        frame(
            &ctx,
            &mut camera,
            vec![Event::PointerMoved(p), button(p, true)],
        );
        frame(&ctx, &mut camera, vec![Event::PointerMoved(q)]);
        frame(&ctx, &mut camera, vec![button(q, false)]);
        assert_ne!(camera.yaw, initial.yaw);
        assert_ne!(camera.pitch, initial.pitch);
        assert_eq!(camera.target, initial.target);
        assert_eq!(camera.distance, initial.distance);
    }
}
