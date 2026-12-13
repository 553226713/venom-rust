use std::io;

use eframe::egui::{self, Align, Layout, vec2};
use venom::{
    localization::{Language, language, message, set_language, tr},
    producer::Document,
};

use crate::{
    dialog::{BaseDialog, DialogActions},
    settings_category::SettingsCategory,
    stage_setup::StageSetup,
    theme,
};

#[derive(Default)]
pub struct SettingsDialog {
    category: SettingsCategory,
    stage: Option<StageSetup>,
    save_error: Option<io::Error>,
}

impl SettingsDialog {
    pub fn stage_canvas() -> Self {
        Self {
            category: SettingsCategory::StageCanvas,
            ..Self::default()
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, document: Option<&mut Document>) -> bool {
        let available = ctx.content_rect().size();
        let width = (available.x - 80.0).clamp(380.0, 704.0);
        let height = (available.y - 96.0).clamp(280.0, 440.0);
        let modal = BaseDialog::new(egui::Id::unique("producer-settings"), tr("Settings"))
            .width(width)
            .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                let category_column = ui.allocate_ui_with_layout(
                    vec2(155.0, height - 12.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_size(vec2(155.0, height - 12.0));
                        for category in SettingsCategory::ALL {
                            if ui
                                .add_sized(
                                    vec2(147.0, 33.0),
                                    egui::Button::selectable(
                                        self.category == category,
                                        category.label(),
                                    ),
                                )
                                .clicked()
                            {
                                self.category = category;
                            }
                        }
                    },
                );
                let category_rect = category_column.response.rect;
                ui.painter().vline(
                    category_rect.right() + 3.0,
                    category_rect.y_range(),
                    egui::Stroke::new(1.0, theme::BORDER),
                );
                ui.add_space(8.0);
                let content_width = ui.available_width();
                ui.allocate_ui_with_layout(
                    vec2(content_width, height - 12.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(content_width);
                        egui::ScrollArea::vertical()
                            .id_salt("settings-category")
                            .max_height(height - 12.0)
                            .show(ui, |ui| match self.category {
                                SettingsCategory::General => self.general(ui),
                                SettingsCategory::Devices => Self::panel(ui, crate::local_show::Devices::draw),
                                SettingsCategory::Startup => Self::panel(ui, crate::local_show::Policy::draw),
                                SettingsCategory::Schedule => Self::panel(ui, crate::local_show::Schedule::draw),
                                SettingsCategory::StageCanvas => {
                                    if let Some(document) = document {
                                        self.stage
                                            .get_or_insert_with(|| {
                                                StageSetup::new(&document.project().stage)
                                            })
                                            .draw(ui, document);
                                    } else {
                                        ui.label(theme::title(tr("Master canvas")));
                                        ui.label(theme::muted(tr(
                                            "Open or create a project to set its stage canvas size.",
                                        )));
                                    }
                                }
                            });
                    },
                );
            });
            DialogActions::close().show(ui).is_some()
        });
        modal.inner || modal.closed
    }

    fn panel(ui: &mut egui::Ui, draw: fn(&mut egui::Ui) -> io::Result<()>) {
        if let Err(e) = draw(ui) {
            ui.colored_label(theme::ERROR, e.to_string());
        }
    }
    fn general(&mut self, ui: &mut egui::Ui) {
        ui.label(theme::title(tr("Language")));
        let current = language();
        let mut selected = current;
        ui.horizontal_wrapped(|ui| {
            for choice in Language::ALL {
                ui.radio_value(&mut selected, choice, choice.name());
            }
        });
        if selected != current {
            self.save_error = selected.save().err();
            if self.save_error.is_none() {
                set_language(selected);
            }
            ui.ctx().request_repaint();
        }
        if let Some(error) = &self.save_error {
            ui.colored_label(
                theme::ERROR,
                message(
                    "Could not save the language preference: {error}",
                    &[("error", error)],
                ),
            );
        }
    }
}
