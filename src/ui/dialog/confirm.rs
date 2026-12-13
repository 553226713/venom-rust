use eframe::egui;
use venom::localization::tr;

use super::{BaseDialog, DialogActions};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    Primary,
    Secondary,
    Cancelled,
    Dismissed,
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
    danger: bool,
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
            danger: false,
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
        self.danger = true;
        self
    }

    pub fn show(self, ctx: &egui::Context) -> Option<ConfirmAction> {
        let response = self.base.show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 180.0).max(80.0))
                .auto_shrink([false, true])
                .show(ui, |ui| ui.add(egui::Label::new(self.message).wrap()));
            DialogActions {
                primary: self.primary.as_deref(),
                secondary: self.secondary.as_deref(),
                cancel: &self.cancel,
                danger: self.danger,
            }
            .show(ui)
        });
        response
            .inner
            .or_else(|| response.closed.then_some(ConfirmAction::Dismissed))
    }
}
