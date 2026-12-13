use eframe::egui;
use venom::{playback::PlaybackCommand, producer::CueEdit};

use super::{ProducerApp, SettingsDialog};
use crate::{
    pending_action::PendingAction, picker_kind::PickerKind, ribbon::RibbonCommand,
    timeline_command::TimelineCommand,
};

impl ProducerApp {
    pub(super) fn run_ribbon_command(
        &mut self,
        ctx: &egui::Context,
        workspace: egui::Id,
        command: RibbonCommand,
    ) {
        match command {
            RibbonCommand::Home => self.confirm_or_perform(PendingAction::Home, ctx),
            RibbonCommand::Settings => {
                self.clipboard_target = None;
                self.settings = Some(SettingsDialog::default());
            }
            RibbonCommand::New => self.choose(PickerKind::NewProject),
            RibbonCommand::Open => self.choose(PickerKind::OpenProject),
            RibbonCommand::Save => self.save(ctx),
            RibbonCommand::Validate => self.validate(ctx),
            RibbonCommand::Publish => self.open_publications(),
            RibbonCommand::Import => self.choose(PickerKind::Import),
            RibbonCommand::First => self.preview_command(PlaybackCommand::Seek(0)),
            RibbonCommand::Previous => {
                self.preview_command(PlaybackCommand::Seek(self.position.frame.saturating_sub(1)))
            }
            RibbonCommand::Next => {
                self.preview_command(PlaybackCommand::Seek(self.position.frame.saturating_add(1)))
            }
            RibbonCommand::Last => {
                if let Some(document) = &self.document {
                    self.preview_command(PlaybackCommand::Seek(
                        document.project().duration_frames().saturating_sub(1),
                    ));
                }
            }
            RibbonCommand::Split => {
                if let Some(id) = self.timeline_view.selected() {
                    self.apply_cue_edit(
                        ctx,
                        CueEdit::split(id, self.position.frame),
                        self.position.frame,
                    );
                }
            }
            RibbonCommand::AddTrack => {
                self.run_timeline_command(ctx, TimelineCommand::AddTrack);
            }
            RibbonCommand::DeleteCue => {
                self.run_timeline_command(
                    ctx,
                    TimelineCommand::Batch {
                        edit: venom::producer::CueBatch::Delete {
                            ids: self.timeline_view.selected_ids().to_vec(),
                            close_gap: false,
                        },
                        seek: None,
                    },
                );
            }
            RibbonCommand::Undo | RibbonCommand::Redo => {
                self.history_step(if matches!(command, RibbonCommand::Undo) {
                    venom::producer::HistoryDirection::Undo
                } else {
                    venom::producer::HistoryDirection::Redo
                });
            }
            RibbonCommand::History => self.history_open = !self.history_open,
            RibbonCommand::LivePlayback => {
                if let Some(doc) = &self.document {
                    self.console.reset_message();
                    self.live
                        .start(doc, self.stage.unsaved_routing(doc.project()));
                }
                ctx.request_repaint();
            }
            RibbonCommand::LiveResume => self.live.command(PlaybackCommand::Play),
            RibbonCommand::LivePause => self.live.command(PlaybackCommand::Pause),
            RibbonCommand::LiveStop => self.live.stop(),
            RibbonCommand::LiveGo => self.live.command(PlaybackCommand::Go),
            RibbonCommand::LiveSettings => self.live.open = !self.live.open,
            RibbonCommand::Go => {
                self.preview_command(PlaybackCommand::Go);
            }
            RibbonCommand::Play => {
                self.preview_command(PlaybackCommand::Play);
            }
            RibbonCommand::Pause => self.preview_command(PlaybackCommand::Pause),
            RibbonCommand::Stop => self.preview_command(PlaybackCommand::Stop),
            RibbonCommand::MediaPanel => {
                self.ribbon.show_media = self.stage.expanded || !self.ribbon.show_media;
                self.stage.expanded = false;
            }
            RibbonCommand::InspectorPanel => {
                self.ribbon.show_inspector = self.stage.expanded || !self.ribbon.show_inspector;
                self.stage.expanded = false;
            }
            RibbonCommand::TimelinePanel => {
                self.ribbon.show_timeline = self.stage.expanded || !self.ribbon.show_timeline;
                self.stage.expanded = false;
            }
            RibbonCommand::ResetLayout => {
                self.stage.expanded = false;
                self.ribbon.show_media = true;
                self.ribbon.show_inspector = true;
                self.ribbon.show_timeline = true;
                self.timeline_dock.reset();
                ctx.data_mut(|data| {
                    for panel in ["media", "inspector"] {
                        data.remove::<egui::containers::panel::PanelState>(
                            workspace.with_salt(egui::IdSalt::new(panel)),
                        );
                    }
                });
            }
        }
    }
}
