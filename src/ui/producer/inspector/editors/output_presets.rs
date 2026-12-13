use crate::{
    inspector::{InspectorAction, InspectorContext, section},
    theme,
};
use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    producer::PresetEdit,
};

#[derive(Default)]
pub struct PresetEditor {
    name: String,
    pending_delete: Option<String>,
    project: String,
}

impl PresetEditor {
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    ) {
        let project = ctx.project();
        if self.project != project.id {
            *self = Self {
                project: project.id.clone(),
                ..Default::default()
            };
        }
        if section::header(ui, "output-presets", tr("CALIBRATION PRESETS"), false, None).open {
            ui.label(theme::muted(message(
                "All {count} outputs · test patterns and device bindings stay unchanged",
                &[("count", &project.stage.outputs.len())],
            )));
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .hint_text(tr("Preset name"))
                        .desired_width(f32::INFINITY),
                );
                let name = self.name.trim().to_owned();
                let duplicate = project.calibration_presets.iter().any(|p| p.name == name);
                if duplicate {
                    ui.colored_label(
                        theme::WARNING,
                        tr("This calibration preset name is already in use"),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !duplicate && !name.is_empty(),
                            egui::Button::new(tr("Save current settings")),
                        )
                        .clicked()
                    {
                        actions.push(InspectorAction::Preset(PresetEdit::Save(name)));
                        self.name.clear();
                    }
                    if ui.button(tr("Import preset…")).clicked() {
                        actions.push(InspectorAction::ImportPreset);
                    }
                });
                for preset in &project.calibration_presets {
                    ui.separator();
                    ui.push_id(&preset.name, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(&preset.name);
                            if preset.matches(&project.stage) {
                                ui.colored_label(theme::ACCENT, tr("Matching settings"));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr("Apply")).clicked() {
                                actions.push(InspectorAction::Preset(PresetEdit::Apply(
                                    preset.name.clone(),
                                )));
                            }
                            if ui.button(tr("Export…")).clicked() {
                                actions.push(InspectorAction::ExportPreset(preset.name.clone()));
                            }
                            if ui.button(tr("Delete")).clicked() {
                                self.pending_delete = Some(preset.name.clone());
                            }
                        });
                        if self.pending_delete.as_ref() == Some(&preset.name) {
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(tr("Confirm deletion")).clicked() {
                                    actions.push(InspectorAction::Preset(PresetEdit::Delete(
                                        preset.name.clone(),
                                    )));
                                    self.pending_delete = None;
                                }
                                if ui.button(tr("Cancel")).clicked() {
                                    self.pending_delete = None;
                                }
                            });
                        }
                    });
                }
            });
            ui.label(theme::muted(tr(
                "Save the project to keep presets. Import adds a preset without applying it.",
            )));
        }
        section::gap(ui);
    }
}
