use eframe::egui;
use venom::localization::tr;
use venom::{
    playback::{PlaybackCommand, PlaybackState},
    producer::{CueBatch, SectionEdit, TimelineAnnotation},
};

use super::ProducerApp;
use crate::selection::{SelectionOrigin, SelectionTarget};
use crate::timeline_command::TimelineCommand;

impl ProducerApp {
    pub(super) fn run_timeline_command(&mut self, ctx: &egui::Context, command: TimelineCommand) {
        let changes_timing = matches!(
            &command,
            TimelineCommand::Annotate(
                TimelineAnnotation::SetIn(_)
                    | TimelineAnnotation::SetOut(_)
                    | TimelineAnnotation::ClearRange
                    | TimelineAnnotation::SetLoop(_)
            )
        );
        let resume = changes_timing && self.position.state == PlaybackState::Playing;
        if changes_timing && self.position.state != PlaybackState::Stopped {
            let frame = self.position.frame;
            if resume {
                self.preview_command(PlaybackCommand::Pause);
            }
            self.preview_command(PlaybackCommand::Seek(frame));
        }
        if matches!(
            &command,
            TimelineCommand::Batch { .. }
                | TimelineCommand::RollCut { .. }
                | TimelineCommand::EditSection(_)
        ) {
            self.preview_command(PlaybackCommand::Pause);
        }
        let Some(document) = &mut self.document else {
            return;
        };
        match command {
            TimelineCommand::Batch { edit, seek } => {
                let result = document.edit_cue_batch(&edit);
                if matches!(result, Ok(true)) {
                    if matches!(edit, CueBatch::Delete { .. }) {
                        self.timeline_view.select(None);
                    }
                    if let Some(frame) = seek {
                        self.preview_command(PlaybackCommand::Seek(frame));
                    }
                }
                self.status = Some(result.map(|changed| {
                    if changed {
                        match edit {
                            CueBatch::Move(_) => tr("Selection moved"),
                            CueBatch::Delete { .. } => tr("Selection deleted"),
                            CueBatch::Group(_) => tr("Cues grouped"),
                            CueBatch::Ungroup(_) => tr("Cues ungrouped"),
                        }
                    } else {
                        tr("Selection unchanged")
                    }
                    .into()
                }));
            }
            TimelineCommand::EditCut { edit, frame } => {
                let selection = edit.cue_id.clone();
                self.edit_media(ctx, move |document| {
                    document.edit_cut(&edit)?;
                    Ok(tr("Cut trimmed").into())
                });
                if self.job.is_some() {
                    self.after_cue_edit = Some((selection, frame));
                }
            }
            TimelineCommand::RollCut { left, frame } => {
                let selection = left.clone();
                self.edit_media(ctx, move |document| {
                    document.roll_cut(&left, frame)?;
                    Ok(tr("Cut rolled").into())
                });
                if self.job.is_some() {
                    self.after_cue_edit = Some((selection, frame));
                }
            }
            TimelineCommand::Annotate(edit) => {
                let message = if matches!(edit, TimelineAnnotation::RemoveMarker(_)) {
                    tr("Marker deleted")
                } else {
                    tr("Timeline updated")
                };
                self.status = Some(document.annotate_timeline(edit).map(|()| message.into()));
                if resume {
                    self.preview_command(PlaybackCommand::Play);
                }
            }
            TimelineCommand::EditSection(edit) => {
                let message = match &edit {
                    SectionEdit::Add(_) => tr("Section added"),
                    SectionEdit::Delete(_) => tr("Section deleted"),
                    SectionEdit::Update(_) => tr("Section updated"),
                };
                self.status = Some(document.edit_section(edit).map(|()| message.into()));
            }
            TimelineCommand::InspectSection(id) => {
                self.select(SelectionTarget::Section(id), SelectionOrigin::Timeline);
            }
            TimelineCommand::AddTrack => {
                document.add_track();
                self.ribbon.show_timeline = true;
                self.status = Some(Ok(tr("Track added").into()));
            }
            TimelineCommand::EditTrack { id, action } => {
                self.status = Some(document.edit_track(&id, action).map(|changed| {
                    if changed {
                        tr("Track updated")
                    } else {
                        tr("Track unchanged")
                    }
                    .into()
                }));
            }
            TimelineCommand::SoloTrack(id) => {
                let active = self.timeline_view.toggle_solo(id);
                self.stage.show_preview();
                self.status = Some(Ok(if active {
                    tr("Solo preview")
                } else {
                    tr("Solo preview off")
                }
                .into()));
            }
            TimelineCommand::DeleteCue { id, close_gap } => {
                if document.delete_cue(&id, close_gap) {
                    self.timeline_view.select(None);
                    self.status = Some(Ok(tr("Cue deleted").into()));
                }
            }
            TimelineCommand::DeleteEmptyTrack(id) => {
                if document.delete_empty_track(&id) {
                    self.status = Some(Ok(tr("Track deleted").into()));
                }
            }
            TimelineCommand::RenameTrack { id, name } => {
                self.status = Some(
                    document
                        .rename_track(&id, &name)
                        .map(|()| tr("Track renamed").into()),
                );
            }
            TimelineCommand::RevealMedia(id) => {
                self.ribbon.show_media = true;
                self.media_library.reveal(id);
                if let Some(id) = self
                    .media_library
                    .take_selection_event()
                    .and_then(|ids| ids.into_iter().next())
                {
                    self.select(SelectionTarget::Asset(id), SelectionOrigin::MediaLibrary);
                }
            }
            TimelineCommand::CopyCue(id) => self.copy_to_clipboard(ctx, &id, false),
            TimelineCommand::Paste(target) => self.request_paste(ctx, target),
        }
    }
}
