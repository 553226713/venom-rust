use eframe::egui::{self, Align2, CursorIcon, FontId, Rect, Stroke, pos2, vec2};
use venom::model::Project;

use super::{
    media_drop::MediaDrop, media_library::MediaDrag, theme, timeline_snap::TimelineSnap,
    timeline_window::TimelineWindow, track_rows::TrackRows,
};

pub fn media_drop(
    ui: &egui::Ui,
    project: &Project,
    rows: &TrackRows,
    tracks: Rect,
    lane_top: f32,
    window: TimelineWindow,
    snap: &TimelineSnap<'_>,
) -> Option<MediaDrop> {
    if !ui.is_enabled() {
        return None;
    }
    let payload = egui::DragAndDrop::payload::<MediaDrag>(ui.ctx())?;
    let pointer = ui.input(|input| input.pointer.interact_pos())?;
    let drop_rect = Rect::from_min_size(
        pos2(tracks.left(), lane_top),
        vec2(tracks.width(), rows.height()),
    );
    if !drop_rect.contains(pointer) || !ui.clip_rect().contains(pointer) {
        return None;
    }

    let index = rows.index(pointer.y - lane_top)?;
    let track = project.layers.get(index);
    let raw = window.frame_at(f64::from((pointer.x - tracks.left()) / tracks.width()));
    let (frame, _) = snap.point(raw, &(0..=u64::MAX), None);
    let (top, height) = rows.row(index);
    let bounds = Rect::from_min_size(
        pos2(tracks.left(), lane_top + top),
        vec2(tracks.width(), height),
    );
    let painter = ui.painter().with_clip_rect(tracks);
    painter.rect_filled(bounds, 0, theme::ACCENT.linear_multiply(0.12));
    let x = tracks.left() + window.fraction(frame) as f32 * tracks.width();
    painter.vline(x, bounds.y_range(), Stroke::new(2.0, theme::ACCENT));
    let caption_x = x.min(bounds.right() - 72.0).max(bounds.left());
    painter.with_clip_rect(bounds).text(
        pos2(caption_x + 6.0, bounds.top() + 4.0),
        Align2::LEFT_TOP,
        venom::localization::message("Frame {frame}", &[("frame", &frame)]),
        FontId::monospace(12.0),
        theme::TEXT,
    );
    ui.ctx()
        .set_cursor_icon(if track.is_some_and(|track| track.settings.locked) {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Copy
        });
    ui.input(|input| input.pointer.any_released()).then(|| {
        egui::DragAndDrop::take_payload::<MediaDrag>(ui.ctx());
        MediaDrop {
            id: payload.id.clone(),
            track: track.map(|track| track.id.clone()),
            frame,
        }
    })
}
