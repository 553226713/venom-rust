use eframe::egui;
use venom::{
    localization::tr,
    model::VisualPlacement,
    playback::PlaybackCommand,
    producer::{CueAction, CueEdit},
};

use super::{ProducerApp, SettingsDialog, theme};
use crate::{
    output_routing::display,
    selection::{SelectionOrigin, SelectionTarget},
    stage_action::StageAction,
};

impl ProducerApp {
    pub(super) fn stage_side_panels(&mut self, ui: &mut egui::Ui) {
        if self.stage.expanded || self.document.is_none() {
            return;
        }
        if self.ribbon.show_media {
            egui::Panel::left("media")
                .default_size(300.0)
                .min_size(250.0)
                .max_size(340.0)
                .frame(theme::panel(theme::PANEL, 12, 12))
                .resizable(true)
                .show(ui, |ui| self.assets(ui));
        }
        if self.ribbon.show_inspector {
            egui::Panel::right("inspector")
                .default_size(320.0)
                .min_size(280.0)
                .max_size(480.0)
                .frame(theme::panel(theme::PANEL, 13, 12))
                .resizable(true)
                .show(ui, |ui| self.inspector(ui));
        }
    }

    pub(super) fn draw_stage(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let stage_enabled = self.job.is_none() && !self.dialog_open(ui.ctx());
        let Some(document) = &mut self.document else {
            self.welcome(ui);
            return;
        };
        let selected = (self.timeline_view.selected_ids().len() == 1)
            .then(|| self.timeline_view.selected())
            .flatten();
        self.stage.selected_projector = match self.selection.primary() {
            Some(SelectionTarget::Output(id)) => Some(id.clone()),
            _ => None,
        };
        self.stage.scene_selection = match self.selection.primary() {
            Some(SelectionTarget::SceneObject(id)) => Some(id.clone()),
            _ => None,
        };
        let action = self.stage.draw(
            ui,
            document,
            self.position,
            self.timeline_view.draft(document.project()),
            (self.timeline_view.solo(), selected),
            (
                &mut self.preview_sound,
                display::is_x11(frame),
                stage_enabled,
            ),
        );
        let selection_target = self.stage.take_selection();
        match action {
            Some(StageAction::Projector(id)) => {
                self.select(SelectionTarget::Output(id), SelectionOrigin::Stage);
            }
            Some(StageAction::DeleteProjector(id)) => {
                self.ribbon.show_inspector = true;
                ui.data_mut(|d| {
                    d.insert_temp(egui::Id::unique(("request-delete-projector", id)), true)
                });
            }
            Some(StageAction::ImportModel) => {
                self.choose(crate::picker_kind::PickerKind::ImportModel)
            }
            Some(StageAction::Scene(edit)) => self.edit_scene(edit),
            Some(StageAction::SelectScene(id)) => self.select_scene(id),
            Some(StageAction::Screen(edit)) => {
                self.apply_screen_edit(*edit);
            }
            Some(StageAction::OpenCanvasSettings) => {
                self.clipboard_target = None;
                self.settings = Some(SettingsDialog::stage_canvas());
            }
            Some(StageAction::Shape(edit)) => {
                self.status = Some(
                    document
                        .edit_shape(edit)
                        .map(|()| tr("Shape updated").into()),
                );
            }
            Some(StageAction::AssignSurface { cue, surface }) => {
                let seek = document
                    .project()
                    .cue(&cue)
                    .filter(|cue| {
                        self.position.frame < cue.start_frame
                            || self.position.frame >= cue.end_frame()
                    })
                    .map(|cue| cue.start_frame);
                let result = document.edit_cue(&CueEdit {
                    cue_id: cue,
                    action: CueAction::SetSurface(Some(surface)),
                });
                let assigned = result.is_ok();
                self.status = Some(result.map(|_| tr("Projection surface assigned").into()));
                if assigned && let Some(frame) = seek {
                    self.preview_command(PlaybackCommand::Seek(frame));
                }
            }
            Some(StageAction::Select(id)) => {
                if let Some(id) = id {
                    self.select(SelectionTarget::Cue(id), SelectionOrigin::Stage);
                } else {
                    self.timeline_view.select(None);
                    self.selection.select_project(SelectionOrigin::Stage);
                }
            }
            Some(StageAction::Place(id, placement)) => {
                let edit = CueEdit {
                    cue_id: id,
                    action: CueAction::SetPlacement(Some(placement)),
                };
                self.status = Some(
                    document
                        .edit_cue(&edit)
                        .map(|_| tr("Placement updated").into()),
                );
            }
            Some(StageAction::DropMedia(asset, placement, surface)) => {
                self.place_on_stage(ui.ctx(), asset, placement, surface)
            }
            None => {}
        }
        if let Some(target) = selection_target {
            self.select(target, SelectionOrigin::Surfaces);
        }
        if !matches!(self.selection.primary(), Some(SelectionTarget::Surface(_)))
            && !self.stage.selected_surface_nodes().is_empty()
            && let Some(id) = self.stage.selected_surface_id().map(str::to_owned)
        {
            self.select(SelectionTarget::Surface(id), SelectionOrigin::Surfaces);
        }
        if let Some(SelectionTarget::Output(id)) = self.selection.primary() {
            self.selection.set_point(self.stage.selected_point(id));
        }
        if let Some(SelectionTarget::Surface(id)) = self.selection.primary()
            && self.stage.selected_surface_id() == Some(id.as_str())
        {
            let nodes = self.stage.selected_surface_nodes();
            self.selection.set_nodes(nodes);
        }
        ui.ctx().request_repaint();
    }
    fn place_on_stage(
        &mut self,
        ctx: &egui::Context,
        asset: String,
        placement: VisualPlacement,
        surface: Option<String>,
    ) {
        self.preview_command(PlaybackCommand::Pause);
        let frame = self.position.frame;
        let cue_id = uuid::Uuid::new_v4().to_string();
        let selection = cue_id.clone();
        self.edit_media(ctx, move |document| {
            document.place_stage_media(&asset, frame, cue_id, placement, surface)?;
            Ok(tr("Cue added").into())
        });
        if self.job.is_some() {
            self.ribbon.show_timeline = true;
            self.after_cue_edit = Some((selection, frame));
        }
    }
}
