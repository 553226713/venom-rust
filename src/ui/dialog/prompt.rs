use eframe::egui::{self, Align, Color32, Layout, RichText, TextEdit, vec2};
use venom::localization::tr;

use super::BaseDialog;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptOutcome {
    Submitted(String),
    Cancelled,
    Dismissed,
}

/// A single-line text prompt shared by folder, track and marker naming.
pub struct PromptDialog {
    id: egui::Id,
    title: String,
    label: String,
    placeholder: String,
    confirm: String,
    cancel: String,
    value: String,
    focus: bool,
    error: Option<String>,
}

impl PromptDialog {
    pub fn new(
        id: impl std::hash::Hash + std::fmt::Debug,
        title: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            id: egui::Id::unique(id),
            title: title.into(),
            label: label.into(),
            placeholder: String::new(),
            confirm: tr("OK").into(),
            cancel: tr("Cancel").into(),
            value: value.into(),
            focus: true,
            error: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn confirm(mut self, label: impl Into<String>) -> Self {
        self.confirm = label.into();
        self
    }

    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = label.into();
        self
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        validate: impl Fn(&str) -> Option<String>,
    ) -> Option<PromptOutcome> {
        let mut submit = false;
        let mut cancel = false;
        let response = BaseDialog::new(self.id, self.title.clone())
            .width(380.0)
            .show(ctx, |ui| {
                ui.label(&self.label);
                let mut output = TextEdit::singleline(&mut self.value)
                    .hint_text(&self.placeholder)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                if std::mem::take(&mut self.focus) {
                    output.response.request_focus();
                    let end = egui::text::CCursor::new(self.value.chars().count());
                    output
                        .state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            end,
                        )));
                    output.state.store(ui.ctx(), output.response.id);
                    ui.ctx().request_repaint();
                }
                if output.response.changed() {
                    self.error = None;
                }
                if output.response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                {
                    submit = true;
                }
                if let Some(error) = &self.error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_sized(
                            vec2(88.0, 30.0),
                            egui::Button::new(RichText::new(&self.confirm).color(Color32::WHITE))
                                .fill(ui.visuals().selection.bg_fill),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                    if ui.button(&self.cancel).clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            return Some(PromptOutcome::Cancelled);
        }
        if submit {
            let value = self.value.trim().to_owned();
            if let Some(error) = validate(&value) {
                self.error = Some(error);
                return None;
            }
            return Some(PromptOutcome::Submitted(value));
        }
        response.closed.then_some(PromptOutcome::Dismissed)
    }
}
