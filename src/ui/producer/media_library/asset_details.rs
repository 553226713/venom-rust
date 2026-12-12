use eframe::egui;
use venom::{asset_manager::AssetHealth, localization::tr};

use super::theme;

pub(super) fn health_label(health: AssetHealth) -> (&'static str, egui::Color32) {
    match health {
        AssetHealth::Ready => (tr("Ready"), theme::GOOD),
        AssetHealth::Missing => (tr("Missing"), theme::ERROR),
        AssetHealth::Corrupt => (tr("Corrupt"), theme::ERROR),
        AssetHealth::Unreadable => (tr("Unreadable"), theme::WARNING),
    }
}
