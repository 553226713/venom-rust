use eframe::egui::{self, Align, Color32, Layout, RichText, vec2};
use venom::localization::tr;

use super::ConfirmAction;

/// Common footer for forms, confirmations and settings.
pub struct DialogActions<'a> {
    pub primary: Option<&'a str>,
    pub secondary: Option<&'a str>,
    pub cancel: &'a str,
    pub danger: bool,
}

impl<'a> DialogActions<'a> {
    pub fn submit(label: &'a str) -> Self {
        Self {
            primary: Some(label),
            secondary: None,
            cancel: tr("Cancel"),
            danger: false,
        }
    }

    pub fn close() -> Self {
        Self {
            primary: None,
            secondary: None,
            cancel: tr("Close"),
            danger: false,
        }
    }

    pub fn show(self, ui: &mut egui::Ui) -> Option<ConfirmAction> {
        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = vec2(88.0, 30.0);
            if let Some(label) = self.primary {
                let fill = if self.danger {
                    Color32::from_rgb(150, 62, 68)
                } else {
                    ui.visuals().selection.bg_fill
                };
                let button =
                    egui::Button::new(RichText::new(label).size(13.0).color(Color32::WHITE))
                        .min_size(size)
                        .fill(fill);
                if ui.add(button).clicked() {
                    return Some(ConfirmAction::Primary);
                }
            }
            if let Some(label) = self.secondary
                && ui.add(egui::Button::new(label).min_size(size)).clicked()
            {
                return Some(ConfirmAction::Secondary);
            }
            ui.add(egui::Button::new(self.cancel).min_size(size))
                .clicked()
                .then_some(ConfirmAction::Cancelled)
        })
        .inner
    }
}
