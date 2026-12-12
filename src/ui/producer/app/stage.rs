use eframe::egui;
use venom::{
    localization::tr,
    model::VisualPlacement,
    playback::PlaybackCommand,
    producer::{CueAction, CueEdit},
};

use super::ProducerApp;
use crate::{
    output_routing::display,
    selection::{SelectionOrigin, SelectionTarget},
    stage_action::StageAction,
};

impl ProducerApp {
    pub(super) fn draw_stage(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let stage_enabled = self.job.is_none() && !self.dialog_open(ui.ctx());
        let Some(document) = &mut self.document else {
            self.welcome(ui);
            return;
        };
        let selected = (self.timeline_view.selected_ids().len() == 1)
            .then(|| self.timeline_view.selected())
            .flatten();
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
            Some(StageAction::Screen(edit)) => {
                self.stage.screen_edited(document.edit_screen(edit));
            }
            Some(StageAction::ResizeStage(edit)) => {
                self.stage.stage_edited(document.edit_screen(edit));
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
            let origin = match target {
                SelectionTarget::Output(_) => SelectionOrigin::Layout,
                SelectionTarget::Surface(_) => SelectionOrigin::Surfaces,
                _ => SelectionOrigin::Stage,
            };
            self.select(target, origin);
        }
        if !matches!(self.selection.primary(), Some(SelectionTarget::Surface(_)))
            && !self.stage.selected_surface_nodes().is_empty()
            && let Some(id) = self.stage.selected_surface_id().map(str::to_owned)
        {
            self.select(SelectionTarget::Surface(id), SelectionOrigin::Surfaces);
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
