use eframe::egui;
use venom::{
    localization::tr,
    playback::PlaybackCommand,
    producer::{CueEdit, ScreenEdit},
};

use super::ProducerApp;
use crate::{
    inspector::{InspectorAction, InspectorContext, InspectorEdit},
    selection::{SelectionOrigin, SelectionTarget},
    timeline_command::TimelineCommand,
};

impl ProducerApp {
    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        self.selection.reconcile(document.project());
        let poster = match self.selection.primary() {
            Some(SelectionTarget::Asset(id)) => document
                .asset(id)
                .and_then(|asset| self.media_library.poster(ui.ctx(), document, asset)),
            _ => None,
        };
        let ctx = InspectorContext {
            document,
            frame: self.position.frame,
            can_edit: self.job.is_none() && self.media_import.is_none(),
            show_advanced: false,
            routing: Some(self.stage.routing()),
            poster: poster.as_ref(),
        };
        let actions = self.inspector.draw(ui, &self.selection, &ctx);
        for action in actions {
            self.apply_inspector_action(ui.ctx(), action);
        }
    }

    pub(super) fn select(&mut self, target: SelectionTarget, origin: SelectionOrigin) {
        if !matches!(target, SelectionTarget::Surface(_)) {
            self.stage.clear_surface_nodes();
        }
        match &target {
            SelectionTarget::Cue(id) => {
                self.timeline_view.select(Some(id.clone()));
                self.stage.set_selected_output(None);
            }
            SelectionTarget::Track(id) => {
                self.timeline_view.select(None);
                self.timeline_view.focus_track(Some(id.clone()));
                self.stage.set_selected_output(None);
            }
            SelectionTarget::Output(id) => {
                if self.selection.is_cue() {
                    self.timeline_view.select(None);
                }
                self.stage.set_selected_output(Some(id.clone()));
            }
            SelectionTarget::Stage => {
                if self.selection.is_cue() {
                    self.timeline_view.select(None);
                }
                self.stage.set_selected_output(None);
            }
            _ => {
                if self.selection.is_cue() {
                    self.timeline_view.select(None);
                }
                self.stage.set_selected_output(None);
            }
        }
        self.selection.select(target, origin);
    }

    pub(super) fn sync_cue_selection(&mut self, ids: &[String], origin: SelectionOrigin) {
        if ids.is_empty() {
            if self.selection.is_cue() {
                self.selection.select_project(origin);
            }
        } else {
            self.selection.select_cues(ids.iter().cloned(), origin);
        }
    }

    fn apply_inspector_action(&mut self, ctx: &egui::Context, action: InspectorAction) {
        if self.job.is_some()
            && matches!(
                &action,
                InspectorAction::Edit(_) | InspectorAction::Media(_) | InspectorAction::Timeline(_)
            )
        {
            return;
        }
        match action {
            InspectorAction::Edit(edit) => self.apply_inspector_edit(ctx, edit),
            InspectorAction::Select(target) => self.select(target, SelectionOrigin::Inspector),
            InspectorAction::Media(action) => self.media_action(action, ctx),
            InspectorAction::Timeline(command) => self.run_timeline_command(ctx, command),
            InspectorAction::SetOutputTarget { id, target } => {
                self.stage.set_output_target(id, target);
                self.status = Some(Ok(tr("Output binding updated").into()));
            }
            InspectorAction::PreviewOutput(id) => {
                self.stage.show_preview();
                self.stage.set_preview_output(Some(id));
            }
            InspectorAction::EditMasks(id) => self.stage.open_masks(id),
            InspectorAction::Playback(command) => {
                self.stage.show_preview();
                self.preview_command(command);
            }
        }
    }

    fn apply_inspector_edit(&mut self, ctx: &egui::Context, edit: InspectorEdit) {
        match edit {
            InspectorEdit::ProjectName(name) => {
                if let Some(document) = &mut self.document {
                    self.status =
                        Some(document.rename(name).map(|()| tr("Project renamed").into()));
                }
            }
            InspectorEdit::Cue(edit) => self.apply_inspector_cue_edit(ctx, edit),
            InspectorEdit::Track { id, edit } => {
                self.run_timeline_command(ctx, TimelineCommand::EditTrack { id, action: edit })
            }
            InspectorEdit::Screen(edit) => self.apply_screen_edit(edit),
            InspectorEdit::Shape(edit) => {
                if let Some(document) = &mut self.document {
                    self.status = Some(
                        document
                            .edit_shape(edit)
                            .map(|()| tr("Shape updated").into()),
                    );
                }
            }
            InspectorEdit::Section(edit) => {
                self.run_timeline_command(ctx, TimelineCommand::EditSection(edit))
            }
            InspectorEdit::Marker(edit) => {
                self.run_timeline_command(ctx, TimelineCommand::Annotate(edit))
            }
        }
    }

    fn apply_inspector_cue_edit(&mut self, ctx: &egui::Context, edit: CueEdit) {
        if self.job.is_some() {
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let proposed = match edit.propose(document.project()) {
            Ok(cue) => cue,
            Err(error) => {
                self.status = Some(Err(error));
                return;
            }
        };
        self.preview_command(PlaybackCommand::Pause);
        let frame = if matches!(edit.action, venom::producer::CueAction::SetEffects(_)) {
            self.position.frame
        } else {
            proposed.start_frame
        };
        self.apply_cue_edit(ctx, edit, frame);
    }

    fn apply_screen_edit(&mut self, edit: ScreenEdit) {
        let message = match &edit {
            ScreenEdit::Add(_) => tr("Screen added"),
            ScreenEdit::Duplicate(_) => tr("Screen duplicated"),
            ScreenEdit::Update(_) => tr("Screen updated"),
            ScreenEdit::Calibrate { .. } => tr("Screen calibrated"),
            ScreenEdit::Move { .. } => tr("Screen order updated"),
            ScreenEdit::Delete { .. } => tr("Screen deleted"),
            ScreenEdit::ResizeStage { .. } => tr("Stage resized"),
        };
        let result = self
            .document
            .as_mut()
            .map(|document| document.edit_screen(edit));
        match result {
            Some(Ok(selected)) => {
                if let Some(id) = selected {
                    self.select(SelectionTarget::Output(id), SelectionOrigin::Layout);
                }
                self.status = Some(Ok(message.into()));
            }
            Some(Err(error)) => self.status = Some(Err(error)),
            None => {}
        }
    }
}
