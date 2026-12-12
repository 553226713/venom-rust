use eframe::egui::{self, Color32, FontId, RichText, vec2};
use venom::localization::{message, tr};

use crate::theme;

pub(super) fn primary_compact(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        RichText::new(text)
            .font(theme::semibold(12.0))
            .color(Color32::from_rgb(12, 27, 43)),
    )
    .fill(theme::ACCENT)
    .min_size(vec2(96.0, 26.0))
}

pub(super) fn compact_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).font(FontId::proportional(11.5)))
        .min_size(vec2(0.0, 26.0))
}

pub(super) fn relative_time(created_at: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seconds = now.saturating_sub(created_at);
    if seconds < 60 {
        tr("Just now").into()
    } else if seconds < 3_600 {
        message("{count} min ago", &[("count", &(seconds / 60))])
    } else if seconds < 86_400 {
        message("{count} h ago", &[("count", &(seconds / 3_600))])
    } else {
        message("{count} d ago", &[("count", &(seconds / 86_400))])
    }
}

pub(super) fn size_text(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * MB;
    let bytes = bytes as f64;
    if bytes >= GB {
        format!("{:.1} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes / MB)
    } else if bytes >= 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{:.0} B", bytes)
    }
}
