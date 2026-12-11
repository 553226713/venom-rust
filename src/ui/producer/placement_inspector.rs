use eframe::egui;
use venom::{
    localization::tr,
    model::{MediaCue, PlacementFit, Stage, VisualPlacement},
};

use super::{placement_change::PlacementChange, theme};

#[derive(Default)]
pub struct PlacementInspector {
    identity: String,
    original: Option<VisualPlacement>,
    draft: Option<VisualPlacement>,
}

impl PlacementInspector {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        cue: &MediaCue,
        stage: &Stage,
        track_default: Option<VisualPlacement>,
        editable: bool,
    ) -> Option<PlacementChange> {
        let effective = cue
            .placement
            .or(track_default)
            .unwrap_or_else(|| VisualPlacement::in_output(stage, cue.output_id.as_deref()));
        if self.identity != cue.id || self.original != Some(effective) {
            self.identity.clone_from(&cue.id);
            self.original = Some(effective);
            self.draft = Some(effective);
        }
        let draft = self.draft.as_mut()?;
        let mut action = None;
        egui::CollapsingHeader::new(theme::title(tr("Placement")))
            .default_open(true)
            .show(ui, |ui| {
                ui.add_enabled_ui(editable, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::DragValue::new(&mut draft.x).prefix("X "));
                        ui.add(egui::DragValue::new(&mut draft.y).prefix("Y "));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::DragValue::new(&mut draft.width).prefix(tr("W ")));
                        ui.add(egui::DragValue::new(&mut draft.height).prefix(tr("H ")));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Fit mode"));
                        egui::ComboBox::from_id_salt("cue-placement-fit")
                            .selected_text(fit_label(draft.fit))
                            .show_ui(ui, |ui| {
                                for fit in [
                                    PlacementFit::Contain,
                                    PlacementFit::Cover,
                                    PlacementFit::Stretch,
                                ] {
                                    ui.selectable_value(&mut draft.fit, fit, fit_label(fit));
                                }
                            });
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Opacity"));
                        ui.add(
                            egui::DragValue::new(&mut draft.opacity)
                                .range(0..=100)
                                .suffix("%"),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                *draft != effective,
                                egui::Button::new(tr("Apply placement")),
                            )
                            .clicked()
                        {
                            action = Some(PlacementChange::Cue(Some(*draft)));
                        }
                        ui.menu_button(tr("Placement options"), |ui| {
                            if ui
                                .add_enabled(
                                    cue.placement.is_some(),
                                    egui::Button::new(tr("Reset cue placement")),
                                )
                                .clicked()
                            {
                                action = Some(PlacementChange::Cue(None));
                                ui.close();
                            }
                            if ui.button(tr("Use as track default")).clicked() {
                                action = Some(PlacementChange::Track(Some(*draft)));
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    track_default.is_some(),
                                    egui::Button::new(tr("Clear track placement")),
                                )
                                .clicked()
                            {
                                action = Some(PlacementChange::Track(None));
                                ui.close();
                            }
                        });
                    });
                });
            });
        action
    }
}

fn fit_label(fit: PlacementFit) -> &'static str {
    match fit {
        PlacementFit::Contain => tr("Fit inside"),
        PlacementFit::Cover => tr("Fill and crop"),
        PlacementFit::Stretch => tr("Stretch"),
    }
}
