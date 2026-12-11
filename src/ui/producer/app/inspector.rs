use eframe::egui;
use venom::{
    localization::tr,
    producer::{CueAction, CueEdit, TrackEdit},
};

use super::{ProducerApp, active_cues};
use crate::{placement_change::PlacementChange, stage_view, theme};

impl ProducerApp {
    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(document) = &mut self.document else {
            return;
        };
        ui.label(theme::title(tr("Inspector")));
        ui.separator();
        let mut edit = None;
        let mut surface_edit = None;
        let mut placement = None;
        egui::ScrollArea::vertical()
            .id_salt("inspector")
            .show(ui, |ui| {
                ui.label(theme::muted(tr("Project name")));
                let mut name = document.project().name.clone();
                if ui
                    .add_enabled(
                        self.job.is_none(),
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(ui.available_width())
                            .hint_text(tr("Name")),
                    )
                    .changed()
                {
                    document.rename(name);
                }
                ui.add_space(10.0);
                if let Some(cue) = self
                    .timeline_view
                    .selected()
                    .and_then(|id| document.project().cue(id))
                {
                    let asset = cue.asset_id.as_ref().and_then(|id| {
                        document
                            .project()
                            .assets
                            .iter()
                            .find(|asset| &asset.id == id)
                    });
                    let name = asset
                        .map_or_else(|| tr("Test pattern").into(), |asset| asset.display_name());
                    let video = asset.is_some_and(|asset| {
                        matches!(asset.content, venom::model::AssetRef::Media { .. })
                    });
                    let unlocked = document
                        .project()
                        .cue_track(&cue.id)
                        .is_some_and(|track| !track.settings.locked);
                    let track = document.project().cue_track(&cue.id).unwrap();
                    let editable = self.job.is_none()
                        && unlocked
                        && self.timeline_view.selected_ids().len() == 1;
                    placement = self
                        .placement_inspector
                        .draw(
                            ui,
                            cue,
                            &document.project().stage,
                            track.settings.placement,
                            editable,
                        )
                        .map(|edit| (cue.id.clone(), track.id.clone(), edit));
                    let surfaces = &document.project().stage.surfaces;
                    if !surfaces.is_empty() {
                        let mut surface = cue.surface_id.clone();
                        ui.add_enabled_ui(editable, |ui| {
                            ui.label(theme::muted(tr("Projection surface")));
                            egui::ComboBox::from_id_salt("cue-surface")
                                .selected_text(
                                    surfaces
                                        .iter()
                                        .find(|shape| Some(&shape.id) == surface.as_ref())
                                        .map_or(tr("No projection surface"), |shape| &shape.name),
                                )
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut surface,
                                        None,
                                        tr("No projection surface"),
                                    );
                                    for shape in surfaces {
                                        ui.selectable_value(
                                            &mut surface,
                                            Some(shape.id.clone()),
                                            &shape.name,
                                        );
                                    }
                                });
                        });
                        if surface != cue.surface_id {
                            surface_edit = Some(CueEdit {
                                cue_id: cue.id.clone(),
                                action: CueAction::SetSurface(surface),
                            });
                        }
                    }
                    edit = self.cue_inspector.draw(
                        ui,
                        cue,
                        &name,
                        self.job.is_none()
                            && unlocked
                            && self.timeline_view.selected_ids().len() < 2,
                        video,
                    );
                    ui.add_space(10.0);
                    ui.separator();
                }
                ui.label(theme::title(tr("Outputs")));
                if document.project().stage.outputs.is_empty() {
                    ui.label(theme::muted(tr("No output crops")));
                }
                for (index, output) in document.project().stage.outputs.iter().enumerate() {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(output.display_name())
                                .font(theme::semibold(13.0))
                                .color(stage_view::output_color(index)),
                        );
                        ui.label(theme::mono(format!(
                            "{} × {} px",
                            output.width, output.height
                        )));
                        ui.label(theme::mono(format!("X {}   Y {}", output.x, output.y)));
                    });
                }
                ui.add_space(10.0);
                active_cues::active_cues(ui, document, &self.timeline_view, self.position.frame);
            });
        if let Some((cue, track, edit)) = placement {
            let result = match edit {
                PlacementChange::Cue(value) => document.edit_cue(&CueEdit {
                    cue_id: cue,
                    action: CueAction::SetPlacement(value),
                }),
                PlacementChange::Track(value) => {
                    document.edit_track(&track, TrackEdit::SetPlacement(value))
                }
            };
            self.status = Some(result.map(|_| tr("Placement updated").into()));
        }
        if let Some(edit) = surface_edit {
            self.status = Some(document.edit_cue(&edit).map(|_| tr("Shape updated").into()));
        }
        if let Some(edit) = edit {
            let frame = if matches!(edit.action, venom::producer::CueAction::SetEffects(_)) {
                self.position.frame
            } else {
                edit.propose(document.project())
                    .map_or(self.position.frame, |cue| cue.start_frame)
            };
            self.apply_cue_edit(ui.ctx(), edit, frame);
        }
    }
}
