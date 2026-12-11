use eframe::egui::{self, CursorIcon, Rect, Sense, pos2, vec2};
use venom::localization::tr;
use venom::model::FrameRate;

use super::{theme, timeline_window::TimelineWindow};

const MIN_SPAN: u64 = 16;

#[derive(Default)]
pub struct TimelineNavigation {
    origin: u64,
    span: Option<u64>,
    show_time: bool,
    scroll_grab: f32,
}

impl TimelineNavigation {
    pub fn extent(duration: u64) -> u64 {
        if duration == 0 {
            150
        } else {
            duration.saturating_add((duration / 8).max(12))
        }
    }

    pub fn window(&self, extent: u64) -> TimelineWindow {
        let span = self.span.unwrap_or(extent).min(extent);
        TimelineWindow {
            start: self.origin.min(extent - span),
            span,
        }
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, extent: u64, frame: u64, enabled: bool) {
        ui.add_enabled_ui(enabled, |ui| {
            let window = self.window(extent);
            if ui
                .add_enabled(window.span < extent, egui::Button::new("−"))
                .on_hover_text(tr("Zoom out around playhead"))
                .clicked()
            {
                let anchor = self.playhead_anchor(extent, frame);
                self.zoom(extent, 1.0 / 1.5, anchor);
            }
            if ui
                .add_enabled(window.span > MIN_SPAN, egui::Button::new("+"))
                .on_hover_text(tr("Zoom in around playhead (Ctrl + wheel over timeline)"))
                .clicked()
            {
                let anchor = self.playhead_anchor(extent, frame);
                self.zoom(extent, 1.5, anchor);
            }
            if ui
                .add_enabled(window.span < extent, egui::Button::new(tr("Fit")))
                .on_hover_text(tr("Fit the entire show"))
                .clicked()
            {
                self.span = None;
                self.origin = 0;
            }
            ui.toggle_value(&mut self.show_time, tr("Time"))
                .on_hover_text(tr("Switch ruler between frames and elapsed time"));
        });
    }

    pub fn pointer(&mut self, ui: &egui::Ui, viewport: Rect, extent: u64) {
        let Some(pointer) = ui.input(|input| input.pointer.hover_pos()) else {
            return;
        };
        if !viewport.contains(pointer) || !ui.clip_rect().contains(pointer) {
            return;
        }
        let (zoom, scroll) = ui.input(|input| (input.zoom_delta(), input.smooth_scroll_delta.x));
        if (zoom - 1.0).abs() > f32::EPSILON {
            let anchor = f64::from((pointer.x - viewport.left()) / viewport.width());
            self.zoom(extent, f64::from(zoom), anchor);
            ui.ctx().request_repaint();
        } else if scroll != 0.0 {
            let window = self.window(extent);
            let delta = (-f64::from(scroll) / f64::from(viewport.width()) * window.span as f64)
                .round() as i128;
            self.origin = (i128::from(window.start) + delta)
                .clamp(0, i128::from(extent - window.span)) as u64;
            ui.ctx().request_repaint();
        }
    }

    pub fn scrollbar(&mut self, ui: &mut egui::Ui, extent: u64, track_header_width: f32) {
        let window = self.window(extent);
        if extent == window.span {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(track_header_width);
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::click_and_drag());
            let rail = rect.shrink2(vec2(0.0, 3.0));
            let thumb_width = ((window.span as f64 / extent as f64) as f32 * rail.width())
                .clamp(20.0_f32.min(rail.width()), rail.width());
            let travel = rail.width() - thumb_width;
            if travel <= 0.0 {
                return;
            }
            let limit = extent - window.span;
            let left = rail.left() + (window.start as f64 / limit as f64) as f32 * travel;
            let thumb =
                Rect::from_min_size(pos2(left, rail.top()), vec2(thumb_width, rail.height()));
            if response.drag_started() {
                self.scroll_grab = ui
                    .input(|input| input.pointer.press_origin())
                    .filter(|pos| thumb.contains(*pos))
                    .map_or(thumb_width * 0.5, |pos| pos.x - left);
            }
            if (response.clicked() || response.dragged())
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let offset = if response.clicked() {
                    thumb_width * 0.5
                } else {
                    self.scroll_grab
                };
                let fraction = ((pointer.x - rail.left() - offset) / travel).clamp(0.0, 1.0);
                self.origin = (f64::from(fraction) * limit as f64).round() as u64;
                ui.ctx().request_repaint();
            }
            ui.painter().rect_filled(rail, 4.0, theme::BAR);
            ui.painter().rect_filled(
                thumb,
                4.0,
                if response.hovered() || response.dragged() {
                    theme::ACCENT
                } else {
                    theme::MUTED
                },
            );
            response
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_text(venom::localization::message(
                    "Visible frames {start}–{end}",
                    &[("start", &window.start), ("end", &window.end())],
                ));
        });
    }

    pub fn label(&self, frame: u64, frame_rate: FrameRate) -> String {
        if !self.show_time {
            return frame.to_string();
        }
        let elapsed = frame_rate.frame_time(frame);
        let seconds = elapsed.as_secs();
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60,
            elapsed.subsec_millis()
        )
    }

    fn playhead_anchor(&mut self, extent: u64, frame: u64) -> f64 {
        let window = self.window(extent);
        if (window.start..=window.end()).contains(&frame) {
            window.fraction(frame)
        } else {
            self.origin = frame
                .saturating_sub(window.span / 2)
                .min(extent - window.span);
            self.window(extent).fraction(frame).clamp(0.0, 1.0)
        }
    }

    fn zoom(&mut self, extent: u64, factor: f64, anchor: f64) {
        let before = self.window(extent);
        let span =
            ((before.span as f64 / factor).round() as u64).clamp(MIN_SPAN.min(extent), extent);
        let focus = before.frame_at(anchor);
        self.span = (span < extent).then_some(span);
        self.origin = focus
            .saturating_sub((anchor * span as f64).round() as u64)
            .min(extent - span);
    }
}
