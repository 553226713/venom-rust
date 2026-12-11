use eframe::egui::{self, Color32, CursorIcon, Key, PointerButton, Rect, Stroke, StrokeKind, Vec2};
use venom::localization::tr;
use venom::model::{Stage, StageOutput};

use super::{scene_geometry::fit_stage, theme};

pub struct StageViewport {
    zoom: f32,
    pan: Vec2,
    panning: bool,
}

impl Default for StageViewport {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vec2::ZERO,
            panning: false,
        }
    }
}

impl StageViewport {
    pub fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.label(theme::mono(format!("{:.0}%", self.zoom * 100.0)))
            .on_hover_text(tr("Scroll to zoom. Middle-drag or Space-drag to pan."));
        if ui
            .button(tr("Fit"))
            .on_hover_text(tr("Fit the view to the canvas"))
            .clicked()
        {
            *self = Self::default();
        }
    }

    pub fn panning(&self) -> bool {
        self.panning
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        stage: &Stage,
        output: Option<&StageOutput>,
        (layout, primary_pan, editing): (bool, bool, bool),
    ) -> Option<(egui::Painter, Rect, f32, egui::Response)> {
        let (viewport, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let painter = ui.painter_at(viewport);
        painter.rect_filled(viewport, 6, Color32::from_rgb(12, 14, 18));
        painter.rect_stroke(
            viewport,
            6,
            Stroke::new(1.0, theme::BORDER),
            StrokeKind::Inside,
        );
        let room = viewport.shrink(22.0);
        if !room.is_positive() {
            return None;
        }
        let space = ui.input(|input| input.key_down(Key::Space));
        if response.drag_started() {
            self.panning = response.drag_started_by(PointerButton::Middle)
                || (response.drag_started_by(PointerButton::Primary) && (primary_pan || space));
        }
        if self.panning {
            if response.dragged() {
                self.pan += if response.drag_started() {
                    response.total_drag_delta().unwrap_or_default()
                } else {
                    response.drag_delta()
                };
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            } else {
                self.panning = false;
            }
        }
        if response.hovered() && !editing && !self.panning {
            if space || primary_pan {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            let (scroll, shift, pinch) = ui.input(|input| {
                (
                    input.smooth_scroll_delta(),
                    input.modifiers.shift,
                    input.zoom_delta(),
                )
            });
            if shift && pinch == 1.0 {
                self.pan += Vec2::new(scroll.y + scroll.x, 0.0);
            } else {
                self.pan.x += scroll.x;
                if let Some(pointer) = response.hover_pos()
                    && (scroll.y != 0.0 || pinch != 1.0)
                {
                    let next = (self.zoom * pinch * (scroll.y * 0.004).exp()).clamp(0.25, 16.0);
                    let anchor = pointer - room.center();
                    self.pan = anchor + (self.pan - anchor) * (next / self.zoom);
                    self.zoom = next;
                }
            }
        }
        let guides = Stroke::new(1.0, Color32::from_rgb(28, 34, 42));
        painter.hline(room.x_range(), room.center().y, guides);
        painter.vline(room.center().x, room.y_range(), guides);
        let (canvas, view, scale) = fit_stage(room, stage, output);
        let transform = |rect: Rect| {
            Rect::from_min_size(
                room.center() + self.pan + (rect.min - room.center()) * self.zoom,
                rect.size() * self.zoom,
            )
        };
        let view = transform(view);
        painter.rect_filled(view.expand(1.0), 0, theme::BORDER);
        let clip = viewport.shrink(1.0);
        let clip = if layout { clip } else { clip.intersect(view) };
        Some((
            painter.with_clip_rect(clip),
            transform(canvas),
            scale * self.zoom,
            response,
        ))
    }
}
