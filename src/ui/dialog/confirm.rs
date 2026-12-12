use eframe::egui::{self, Align, Color32, Layout, RichText, vec2};
use venom::localization::tr;

use super::BaseDialog;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    Primary,
    Secondary,
    Cancelled,
    Dismissed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmTone {
    Normal,
    Danger,
}

/// A message with two optional actions and a cancel action.
///
/// `None` means that the dialog is still open. Once an action is returned the
/// caller should clear its pending dialog state.
pub struct ConfirmDialog {
    base: BaseDialog,
    message: String,
    primary: Option<String>,
    secondary: Option<String>,
    cancel: String,
    tone: ConfirmTone,
}

impl ConfirmDialog {
    pub fn new(
        id: impl std::hash::Hash + std::fmt::Debug,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            base: BaseDialog::new(id, title).width(390.0),
            message: message.into(),
            primary: None,
            secondary: None,
            cancel: tr("Cancel").into(),
            tone: ConfirmTone::Normal,
        }
    }

    pub fn primary(mut self, label: impl Into<String>) -> Self {
        self.primary = Some(label.into());
        self
    }

    pub fn secondary(mut self, label: impl Into<String>) -> Self {
        self.secondary = Some(label.into());
        self
    }

    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }

    pub fn danger(mut self) -> Self {
        self.tone = ConfirmTone::Danger;
        self
    }

    pub fn show(self, ctx: &egui::Context) -> Option<ConfirmAction> {
        let mut action = None;
        let response = self.base.show(ctx, |ui| {
            ui.add(egui::Label::new(self.message));
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(primary) = &self.primary {
                    let mut button = egui::Button::new(
                        RichText::new(primary)
                            .font(egui::FontId::proportional(13.0))
                            .color(Color32::WHITE),
                    )
                    .min_size(vec2(88.0, 30.0));
                    button = button.fill(if self.tone == ConfirmTone::Danger {
                        Color32::from_rgb(150, 62, 68)
                    } else {
                        ui.visuals().selection.bg_fill
                    });
                    if ui.add(button).clicked() {
                        action = Some(ConfirmAction::Primary);
                    }
                }
                if let Some(secondary) = &self.secondary
                    && ui.button(secondary).clicked()
                {
                    action = Some(ConfirmAction::Secondary);
                }
                if ui.button(&self.cancel).clicked() {
                    action = Some(ConfirmAction::Cancelled);
                }
            });
        });
        action.or_else(|| response.closed.then_some(ConfirmAction::Dismissed))
    }
}
