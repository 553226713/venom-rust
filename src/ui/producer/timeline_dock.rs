use eframe::egui::{self, Align2, CursorIcon, Sense, vec2};

use super::theme;

const DEFAULT_HEIGHT: f32 = 200.0;
const MIN_HEIGHT: f32 = 124.0;
const MIN_STAGE_HEIGHT: f32 = 165.0;

pub struct TimelineDock {
    height: f32,
    drag_start: f32,
}

impl Default for TimelineDock {
    fn default() -> Self {
        Self {
            height: DEFAULT_HEIGHT,
            drag_start: DEFAULT_HEIGHT,
        }
    }
}

impl TimelineDock {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn show<R>(&mut self, ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let limit = (ui.available_height() - MIN_STAGE_HEIGHT).max(MIN_HEIGHT);
        let current = self.height.clamp(MIN_HEIGHT, limit);
        egui::Panel::bottom("timeline")
            .exact_size(current)
            .show_separator_line(false)
            .frame(theme::panel(theme::PANEL, 12, 2))
            .show(ui, |ui| {
                ui.take_available_height();
                let (rect, handle) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::drag());
                let handle = handle.on_hover_cursor(CursorIcon::ResizeVertical);
                if handle.drag_started() {
                    self.drag_start = current;
                }
                if let Some(delta) = handle.total_drag_delta() {
                    self.height = (self.drag_start - delta.y).clamp(MIN_HEIGHT, limit);
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                    ui.ctx().request_repaint();
                }
                let grip = Align2::CENTER_CENTER.align_size_within_rect(vec2(44.0, 3.0), rect);
                let color = if handle.hovered() || handle.dragged() {
                    theme::ACCENT
                } else {
                    theme::MUTED
                };
                ui.painter_at(rect).rect_filled(grip, 1.5, color);
                contents(ui)
            })
            .inner
    }
}
