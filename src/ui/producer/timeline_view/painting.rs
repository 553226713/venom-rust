use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, StrokeKind, pos2, vec2};
use venom::localization::tr;
use venom::model::MediaCue;

use super::{PLAYHEAD, RULER_HEIGHT, TimelineWindow, theme};

pub(super) fn draw_grid(
    painter: &egui::Painter,
    rect: Rect,
    tracks: Rect,
    window: TimelineWindow,
    time_x: impl Fn(u64) -> f32,
    label: impl Fn(u64) -> String,
) -> Rect {
    painter.rect_filled(rect, 5, theme::BACKGROUND);
    painter.rect_filled(
        Rect::from_min_max(rect.min, pos2(tracks.left(), rect.bottom())),
        0,
        theme::BAR,
    );
    let ruler = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + RULER_HEIGHT));
    painter.rect_filled(ruler, 0, theme::CARD);
    painter.hline(
        rect.x_range(),
        ruler.bottom(),
        Stroke::new(1.0, theme::BORDER),
    );
    painter.text(
        ruler.left_top() + vec2(10.0, 9.0),
        Align2::LEFT_TOP,
        tr("Track"),
        theme::semibold(11.0),
        theme::MUTED,
    );
    let density = ruler_steps(tracks.width(), label(window.start).len());
    for at in window.ticks(density) {
        let last = at == window.end();
        let x = time_x(at);
        painter.vline(x, rect.y_range(), Stroke::new(1.0, theme::BORDER));
        painter.text(
            pos2(x + if last { -4.0 } else { 4.0 }, rect.top() + 9.0),
            if last {
                Align2::RIGHT_TOP
            } else {
                Align2::LEFT_TOP
            },
            label(at),
            FontId::monospace(10.0),
            theme::MUTED,
        );
    }
    ruler
}

pub(super) fn ruler_steps(width: f32, label_length: usize) -> u64 {
    (width / (label_length as f32 * 7.0 + 20.0)).clamp(1.0, 8.0) as u64
}

pub(super) fn cue_bounds(cue: &MediaCue, y: f32, height: f32, time_x: impl Fn(u64) -> f32) -> Rect {
    let left = time_x(cue.start_frame);
    let end = time_x(cue.end_frame());
    Rect::from_min_max(
        pos2(left, y + 4.0),
        pos2((end - 1.0).max(left + 1.0), y + height - 4.0),
    )
}

pub(super) fn cue_name<'a>(
    cue: &'a MediaCue,
    names: &'a std::collections::HashMap<&str, std::borrow::Cow<'_, str>>,
) -> &'a str {
    cue.asset_id.as_deref().map_or(tr("Test pattern"), |id| {
        names
            .get(id)
            .map_or(tr("Missing media"), |name| name.as_ref())
    })
}

pub(super) fn draw_cue(
    painter: &egui::Painter,
    bounds: Rect,
    name: &str,
    selected: bool,
    invalid: bool,
    ghost: bool,
    grouped: bool,
) {
    let fill = if ghost {
        Color32::from_rgb(31, 43, 61)
    } else if selected {
        Color32::from_rgb(49, 90, 132)
    } else {
        Color32::from_rgb(39, 51, 69)
    };
    painter.rect_filled(bounds, 4, fill);
    if selected || invalid {
        let color = if invalid { theme::ERROR } else { PLAYHEAD };
        painter.rect_stroke(bounds, 4, Stroke::new(1.25, color), StrokeKind::Inside);
        if bounds.width() >= 22.0 {
            for x in [bounds.left() + 4.0, bounds.right() - 4.0] {
                painter.vline(
                    x,
                    bounds.center().y - 5.0..=bounds.center().y + 5.0,
                    Stroke::new(1.0, color),
                );
            }
        }
    }
    let badge = grouped && bounds.width() > 42.0;
    if badge {
        let right = bounds.right_center() - vec2(10.0, 0.0);
        let stroke = Stroke::new(1.0, theme::TEXT);
        let canvas = painter.with_clip_rect(bounds);
        canvas.circle_stroke(right + vec2(-3.0, 0.0), 2.2, stroke);
        canvas.circle_stroke(right + vec2(1.0, 0.0), 2.2, stroke);
    }
    if bounds.width() > 20.0 {
        let mut caption = bounds;
        if badge {
            caption.max.x -= 19.0;
        }
        painter.with_clip_rect(caption).text(
            bounds.left_center() + vec2(9.0, 0.0),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(12.0),
            theme::TEXT,
        );
    }
}

pub(super) fn draw_cue_effects(
    painter: &egui::Painter,
    bounds: Rect,
    cue: &MediaCue,
    neighbors: [Option<&MediaCue>; 2],
    time_x: impl Fn(u64) -> f32,
) {
    let [previous, next] = neighbors;
    let bottom = bounds.bottom() - 2.0;
    if let Some(frames) = previous.and_then(|previous| cue.crossfade_from(previous)) {
        let before = frames / 2;
        let rect = Rect::from_min_max(
            pos2(time_x(cue.start_frame - before), bottom - 3.0),
            pos2(time_x(cue.start_frame + frames - before), bottom),
        );
        painter.rect_filled(rect, 1, theme::WARNING);
    }
    let fade = |frames: u64| cue.duration_frames.get().min(frames);
    let stroke = Stroke::new(1.5, theme::ACCENT);
    if cue.effects.fade_in_frames > 0
        && previous.and_then(|left| cue.crossfade_from(left)).is_none()
    {
        painter.line_segment(
            [
                pos2(bounds.left() + 1.0, bottom),
                pos2(
                    time_x(cue.start_frame + fade(cue.effects.fade_in_frames)).min(bounds.right()),
                    bottom - 5.0,
                ),
            ],
            stroke,
        );
    }
    if cue.effects.fade_out_frames > 0 && next.and_then(|right| right.crossfade_from(cue)).is_none()
    {
        painter.line_segment(
            [
                pos2(
                    time_x(cue.end_frame() - fade(cue.effects.fade_out_frames)),
                    bottom - 5.0,
                ),
                pos2(bounds.right() - 1.0, bottom),
            ],
            stroke,
        );
    }
}
