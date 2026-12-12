use eframe::egui;
use venom::localization::tr;
use venom::model::ProjectLayer;

use super::{
    dialog::{PromptDialog, PromptOutcome},
    timeline_command::TimelineCommand,
};

pub struct TrackRename {
    id: String,
    prompt: PromptDialog,
}

impl TrackRename {
    pub fn new(track: &ProjectLayer) -> Self {
        Self {
            id: track.id.clone(),
            prompt: PromptDialog::new(
                ("rename_track", track.id.clone()),
                tr("Rename track"),
                tr("Track name"),
                track.name.clone(),
            )
            .confirm(tr("Rename"))
            .cancel(tr("Cancel")),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> (bool, Option<TimelineCommand>) {
        let outcome = self.prompt.show(ctx, |name| {
            name.is_empty().then(|| tr("Enter a track name").to_owned())
        });
        match outcome {
            Some(PromptOutcome::Submitted(name)) => (
                true,
                Some(TimelineCommand::RenameTrack {
                    id: self.id.clone(),
                    name,
                }),
            ),
            Some(PromptOutcome::Cancelled | PromptOutcome::Dismissed) => (true, None),
            None => (false, None),
        }
    }
}
