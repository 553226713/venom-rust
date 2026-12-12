use eframe::egui::{self, Align, FontId, Layout, RichText, vec2};
use venom::{
    localization::{message, tr},
    producer::Document,
};

use crate::theme;

use super::format::{compact_button, primary_compact, relative_time, size_text};
use super::{Action, KEEP_VERSIONS, PublicationCenter};

impl PublicationCenter {
    pub(super) fn header(&self, ui: &mut egui::Ui) -> bool {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(tr("Publication center"))
                        .font(theme::semibold(19.0))
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(tr(
                        "Versions store references only. Media is never copied, so a version is usually under 100 KB.",
                    ))
                    .font(FontId::proportional(11.0))
                    .color(theme::MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = ui
                    .add(
                        egui::Button::new(
                            RichText::new(tr("Close"))
                                .font(FontId::proportional(11.5))
                                .color(theme::MUTED),
                        )
                        .frame(false),
                    )
                    .on_hover_text(tr("Close"))
                    .clicked();
            });
        });
        close
    }

    pub(super) fn current_bar(
        &self,
        ui: &mut egui::Ui,
        document: Option<&Document>,
        action: &mut Option<Action>,
    ) {
        theme::panel(theme::BAR, 9, 6)
            .corner_radius(5)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.horizontal(|ui| {
                    let right_width = 206.0;
                    let left_width = (ui.available_width() - right_width).max(230.0);
                    ui.allocate_ui_with_layout(
                        vec2(left_width, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(tr("Current broadcast"))
                                    .font(FontId::proportional(11.0))
                                    .color(theme::MUTED),
                            );
                            if let Some(current) = self
                                .index
                                .active
                                .and_then(|revision| self.index.get(revision))
                            {
                                let value = match &current.label {
                                    Some(label) => {
                                        format!("{:06} · {label}", current.revision)
                                    }
                                    None => format!("{:06}", current.revision),
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(value)
                                            .font(theme::semibold(14.0))
                                            .color(theme::TEXT),
                                    )
                                    .truncate(),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "· {} · {} · {}",
                                        message(
                                            "{count} asset(s)",
                                            &[("count", &current.asset_count)]
                                        ),
                                        message(
                                            "Referenced media {size}",
                                            &[("size", &size_text(current.media_size_bytes))]
                                        ),
                                        relative_time(current.created_at)
                                    ))
                                    .font(FontId::proportional(11.0))
                                    .color(theme::MUTED),
                                );
                            } else {
                                ui.label(theme::title(tr("No publication is on air")));
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                document.is_some(),
                                primary_compact(tr("Publish current project")),
                            )
                            .clicked()
                        {
                            *action = Some(Action::Publish);
                        }
                        if ui
                            .add_enabled(
                                !self.index.publications.is_empty(),
                                compact_button(tr("Verify all")),
                            )
                            .clicked()
                        {
                            *action = Some(Action::VerifyAll);
                        }
                    });
                });
                if document.is_some_and(Document::dirty) {
                    ui.label(
                        RichText::new(tr("Unsaved edits will be included in the publication."))
                            .font(FontId::proportional(11.0))
                            .color(theme::WARNING),
                    );
                }
            });
    }

    pub(super) fn version_header(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Version history"))
                    .font(FontId::proportional(11.0))
                    .color(theme::MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enabled = self.index.publications.len() > KEEP_VERSIONS;
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(
                            RichText::new(tr("Clean old versions"))
                                .font(FontId::proportional(10.5)),
                        )
                        .small()
                        .frame(false),
                    )
                    .clicked()
                {
                    self.confirm_prune = true;
                }
            });
        });
        if self.confirm_prune {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(message(
                        "Keep the newest {count} versions, the broadcast version and labeled versions?",
                        &[("count", &KEEP_VERSIONS)],
                    ))
                    .font(FontId::proportional(11.0))
                    .color(theme::WARNING),
                );
                if ui.small_button(tr("Clean")).clicked() {
                    *action = Some(Action::Prune);
                }
                if ui.small_button(tr("Cancel")).clicked() {
                    self.confirm_prune = false;
                }
            });
        }
    }

    pub(super) fn actions(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let Some(revision) = self.selected else {
            return;
        };
        if let Some(pending) = self.confirm_delete {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(message(
                        "Delete revision {revision}? Media is not deleted.",
                        &[("revision", &pending)],
                    ))
                    .font(FontId::proportional(11.0))
                    .color(theme::WARNING),
                );
                if ui.small_button(tr("Delete version")).clicked() {
                    *action = Some(Action::Delete(pending));
                }
                if ui.small_button(tr("Cancel")).clicked() {
                    self.confirm_delete = None;
                }
            });
            return;
        }

        let active = self.index.active == Some(revision);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Label"))
                    .font(FontId::proportional(11.0))
                    .color(theme::MUTED),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.label)
                    .hint_text(tr("Optional"))
                    .desired_width(160.0)
                    .font(FontId::proportional(12.0)),
            );
            if ui.small_button(tr("Save label")).clicked() {
                *action = Some(Action::SaveLabel(revision));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let delete = ui
                    .add_enabled(!active, egui::Button::new(tr("Delete version")).small())
                    .on_disabled_hover_text(tr("The broadcast version is protected."));
                if delete.clicked() {
                    self.confirm_delete = Some(revision);
                }
                if ui
                    .add(egui::Button::new(tr("Check media")).small())
                    .clicked()
                {
                    *action = Some(Action::Verify(revision));
                }
                let switch = ui
                    .add_enabled(
                        !active,
                        egui::Button::new(tr("Switch to this version")).small(),
                    )
                    .on_disabled_hover_text(tr("The broadcast version is protected."));
                if switch.clicked() {
                    *action = Some(Action::Activate(revision));
                }
            });
        });
    }
}
