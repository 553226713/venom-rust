use crate::{layout_routing::LayoutRouting, stage_action::StageAction, theme};
use eframe::egui::{self, Color32, Key, Stroke, Ui, pos2, vec2};
use glam::{Vec2, Vec3};
use venom::{
    localization::{message, tr},
    model::StageOutput,
    producer::ScreenEdit,
};

/// An unconfirmed target is local to this session and never participates in the pose fit.
pub(super) struct Survey {
    pub id: String,
    pending: Option<(Vec3, Vec2)>,
    index: Option<usize>,
    active: bool,
    failed: bool,
}
impl Survey {
    pub fn new(o: &StageOutput) -> Self {
        Self {
            id: o.id.clone(),
            pending: None,
            index: None,
            active: false,
            failed: false,
        }
    }
    pub fn point(&self) -> Option<Vec3> {
        self.pending.map(|(world, _)| world)
    }
    pub fn pick(&mut self, o: &StageOutput, point: Vec3) {
        if o.projector.as_ref().is_none_or(|p| p.points.len() >= 128) || self.pending.is_some() {
            return;
        }
        let size = Vec2::new(o.width.get() as f32, o.height.get() as f32);
        let guess = o
            .projector
            .as_ref()
            .and_then(|p| p.project(point, size))
            .map(|v| v / size)
            .unwrap_or(Vec2::splat(0.5));
        self.pending = Some((point, guess.clamp(Vec2::ZERO, Vec2::ONE)));
    }
    pub fn overlay(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        camera: super::Camera,
        o: &StageOutput,
    ) -> bool {
        let rect = response.rect;
        let p = o.projector.as_ref().unwrap();
        let pointer = super::drag_position(response).filter(|_| {
            response.clicked()
                || response.dragged_by(egui::PointerButton::Primary)
                || response.drag_stopped_by(egui::PointerButton::Primary)
        });
        let Some((world, target)) = &mut self.pending else {
            if let Some(pos) = pointer
                && let Some((i, &point)) = p.points.iter().enumerate().find(|(_, (w, _))| {
                    camera
                        .project(rect, *w)
                        .is_some_and(|q| q.distance(pos) < 9.)
                })
            {
                self.index = Some(i);
                self.pending = Some(point);
                ui.ctx().request_repaint();
                return true;
            }
            return false;
        };
        let size = Vec2::new(o.width.get() as f32, o.height.get() as f32);
        let lens = p.matrix(size.x / size.y);
        let normal = lens.row(3).truncate();
        let depth = normal.dot(*world - p.position).max(0.06);
        let plane = p.position + depth * normal;
        if let Some(pos) = pointer {
            let q = (pos - rect.min) / rect.size();
            let inv = camera.matrix(rect.aspect_ratio()).inverse();
            let a = inv.project_point3(Vec3::new(2. * q.x - 1., 1. - 2. * q.y, 0.));
            let b = inv.project_point3(Vec3::new(2. * q.x - 1., 1. - 2. * q.y, 0.5));
            let ray = b - a;
            let denom = normal.dot(ray);
            if denom.abs() > 1e-8
                && let Some(px) = p.project(a + ray * (normal.dot(plane - a) / denom), size)
            {
                *target = (px / size).clamp(Vec2::ZERO, Vec2::ONE);
                ui.ctx().request_repaint();
            }
        }
        let near =
            lens.inverse()
                .project_point3(Vec3::new(2. * target.x - 1., 1. - 2. * target.y, 0.));
        if let Some(c) = camera.project(rect, p.position + (near - p.position) * (depth / 0.05)) {
            let painter = ui.painter_at(rect);
            if let Some(q) = camera.project(rect, *world) {
                painter.line_segment([q, c], Stroke::new(1., theme::ACCENT));
            }
            for d in [vec2(16., 0.), vec2(0., 16.)] {
                painter.line_segment([c - d, c + d], Stroke::new(3., Color32::BLACK));
                painter.line_segment([c - d, c + d], Stroke::new(1.5, theme::ACCENT));
            }
        }
        true
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        o: &StageOutput,
        routing: &LayoutRouting,
    ) -> (bool, Option<StageAction>) {
        let p = o.projector.as_ref().unwrap();
        let size = Vec2::new(o.width.get() as f32, o.height.get() as f32);
        if self.index.is_some_and(|i| i >= p.points.len()) {
            self.index = None;
            self.pending = None;
        }
        let mut done = false;
        let mut cancel = false;
        let mut confirm = false;
        let mut edit = None;
        let mut display = routing.display(&self.id);
        let mut reason = "Bind a local display for the crosshair or enter measured pixels.";
        if let Some(d) = display {
            let scale = ui.ctx().pixels_per_point();
            let [x, y] = d.origin.map(|v| f32::from(v) / scale);
            let [w, h] = d.size.map(|v| f32::from(v) / scale);
            let monitor = egui::Rect::from_min_size(pos2(x, y), vec2(w, h));
            if ui.input(|i| {
                i.viewport()
                    .outer_rect
                    .is_some_and(|r| monitor.contains(r.center()))
            }) {
                reason = "Choose an extended display for calibration.";
                display = None;
            } else if d.size.map(u32::from) != [o.width.get(), o.height.get()] {
                reason = "Match the output resolution to the display before calibration.";
                display = None;
            }
        }
        let compact = ui.available_width() < 460.;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.label(message(
                "Matched points · {count}",
                &[("count", &p.points.len())],
            ));
            if self.pending.is_none() && !p.points.is_empty() {
                ui.menu_button(tr("Edit match"), |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(200.)
                        .show(ui, |ui| {
                            for (i, &point) in p.points.iter().enumerate() {
                                let px = point.1 * size;
                                if ui
                                    .button(format!("#{}    {:.1}, {:.1} px", i + 1, px.x, px.y))
                                    .clicked()
                                {
                                    self.index = Some(i);
                                    self.pending = Some(point);
                                    ui.close();
                                }
                            }
                        });
                });
            }
            if display.is_none() {
                self.active = false;
                ui.add_enabled(false, egui::Button::new(tr("Project crosshair")))
                    .on_disabled_hover_text(tr(reason));
            } else {
                ui.checkbox(&mut self.active, tr("Project crosshair"));
            }
            if self.pending.is_none() {
                if p.points.len() >= 128 {
                    ui.colored_label(theme::WARNING, tr("Maximum of 128 calibration points"));
                }
                done = ui.button(tr("Finish calibration")).clicked();
                ui.end_row();
                if ui
                    .add_enabled(
                        p.points.len() >= 4,
                        egui::Button::new(tr("Solve projector pose")),
                    )
                    .clicked()
                {
                    if let Some(solution) = p.solve(size) {
                        let mut next = o.clone();
                        next.projector = Some(solution);
                        edit = Some(StageAction::Screen(Box::new(ScreenEdit::Survey(next))));
                    } else {
                        self.failed = true;
                    }
                }
                if let Some(error) = p.rms(size)
                    && (!compact || p.points.len() >= 4)
                {
                    ui.label(message(
                        "RMS error: {pixels} px",
                        &[("pixels", &format!("{error:.2}"))],
                    ));
                }
                if !compact && p.points.len() < 4 {
                    ui.weak(tr("Click a recognizable point on the model."));
                }
            }
        });
        if self.failed {
            ui.colored_label(
                theme::WARNING,
                tr("Check point spread, pixel measurements and starting pose"),
            );
        }
        if let Some((world, target)) = &mut self.pending {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.menu_button("XYZ", |ui| {
                    for j in 0..3 {
                        ui.add(
                            egui::DragValue::new(&mut world[j])
                                .prefix(["X ", "Y ", "Z "][j])
                                .speed(0.001)
                                .range(-10000.0..=10000.0)
                                .suffix(" m"),
                        );
                    }
                });
                if let Some(index) = self.index
                    && ui.button(tr("Delete")).clicked()
                {
                    let mut next = o.clone();
                    next.projector.as_mut().unwrap().points.remove(index);
                    edit = Some(StageAction::Screen(Box::new(ScreenEdit::Survey(next))));
                    cancel = true;
                }
                for j in 0..2 {
                    let mut px = target[j] * size[j];
                    if ui
                        .add(
                            egui::DragValue::new(&mut px)
                                .prefix(["X ", "Y "][j])
                                .suffix(" px")
                                .range(0.0..=size[j])
                                .max_decimals(1),
                        )
                        .changed()
                    {
                        target[j] = px / size[j];
                    }
                }
                confirm = ui
                    .button(tr("Confirm match"))
                    .on_hover_text(tr("Align the crosshair with the same physical point."))
                    .clicked();
                cancel |= ui.button(tr("Cancel")).clicked();
            });
            if !ui.ctx().text_edit_focused() {
                ui.input_mut(|input| {
                    let m = input.modifiers;
                    let step = if m.shift { 10. } else { 1. };
                    for (key, d) in [
                        (Key::ArrowUp, -Vec2::Y),
                        (Key::ArrowDown, Vec2::Y),
                        (Key::ArrowLeft, -Vec2::X),
                        (Key::ArrowRight, Vec2::X),
                    ] {
                        if input.consume_key(m, key) {
                            *target = (*target + d * step / size).clamp(Vec2::ZERO, Vec2::ONE);
                        }
                    }
                    confirm |= input.consume_key(m, Key::Enter);
                    cancel |= input.consume_key(m, Key::Escape);
                });
            }
            if self.active
                && let Some(display) = display
            {
                let scale = ui.ctx().pixels_per_point();
                let [x, y] = display.origin.map(|v| f32::from(v) / scale);
                let [w, h] = display.size.map(|v| f32::from(v) / scale);
                let window = egui::ViewportBuilder::default()
                    .with_active(false)
                    .with_title(tr("Calibrate"))
                    .with_position(pos2(x, y))
                    .with_inner_size(vec2(w, h))
                    .with_decorations(false)
                    .with_resizable(false)
                    .with_always_on_top()
                    .with_mouse_passthrough(true)
                    .with_clamp_size_to_monitor_size(false);
                let q = *target;
                ui.ctx().show_viewport_immediate(
                    egui::ViewportId::from_hash_of(("survey", &self.id)),
                    window,
                    |ui, _| {
                        cross(ui, ui.ctx().content_rect(), q);
                        if ui.input(|i| i.viewport().close_requested()) {
                            self.active = false;
                        }
                    },
                );
            }
            if confirm && !cancel && !done && (self.index.is_some() || p.points.len() < 128) {
                let mut next = o.clone();
                let points = &mut next.projector.as_mut().unwrap().points;
                if let Some(i) = self.index {
                    points[i] = (*world, *target);
                } else {
                    points.push((*world, *target));
                }
                edit = Some(StageAction::Screen(Box::new(ScreenEdit::Survey(next))));
            }
            if confirm || cancel {
                self.index = None;
                self.pending = None;
            }
        }
        if edit.is_some() {
            self.failed = false;
        }
        (done, edit)
    }
}
fn cross(ui: &Ui, rect: egui::Rect, q: Vec2) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0, Color32::BLACK);
    let c = rect.min + rect.size() * vec2(q.x, q.y);
    for d in [vec2(24., 0.), vec2(0., 24.)] {
        painter.line_segment([c - d, c + d], Stroke::new(1.5, Color32::WHITE));
    }
    painter.circle_stroke(c, 8., Stroke::new(1., Color32::YELLOW));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene3d::Camera;

    #[test]
    fn edit_existing_match_in_viewport_and_confirm_once() {
        let mut o = ScreenEdit::new_projector(&Default::default());
        let world = Vec3::new(0., 1.5, 0.);
        o.projector
            .as_mut()
            .unwrap()
            .points
            .push((world, Vec2::splat(0.5)));
        let mut survey = Survey::new(&o);
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            target: world,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(pos2(0., 0.), vec2(900., 600.));
        let point = camera.project(rect, world + Vec3::X).unwrap();
        let routing = LayoutRouting::default();
        let mut result = None;
        for frame in 0..6 {
            let mut input = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            if (1..=4).contains(&frame) {
                let pos = if frame <= 2 { rect.center() } else { point };
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: frame % 2 == 1,
                    modifiers: Default::default(),
                });
            }
            if frame == 5 {
                input.events.push(egui::Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                });
            }
            let mut out = ctx.run_ui(input, |ui| {
                if frame == 5 {
                    result = survey.draw(ui, &o, &routing).1;
                } else {
                    let r = ui.interact(
                        rect,
                        egui::Id::unique("survey-test"),
                        egui::Sense::click_and_drag(),
                    );
                    survey.overlay(ui, &r, camera, &o);
                }
            });
            out.textures_delta.clear();
        }
        let Some(StageAction::Screen(edit)) = result else {
            panic!("expected match")
        };
        let ScreenEdit::Survey(next) = *edit else {
            panic!("expected survey")
        };
        let p = next.projector.unwrap();
        assert_eq!(p.points.len(), 1);
        assert_eq!(p.points[0].0, world);
        assert!(p.points[0].1.distance(Vec2::new(0.6, 0.5)) < 0.001);
        assert!(survey.pending.is_none() && survey.index.is_none());
    }
}
