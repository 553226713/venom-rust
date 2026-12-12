use eframe::egui;
use venom::localization::tr;
use venom::{model::TimelineMarker, producer::TimelineAnnotation};

use super::dialog::{PromptDialog, PromptOutcome};

pub struct MarkerRename {
    id: String,
    prompt: PromptDialog,
}

impl MarkerRename {
    pub fn new(marker: &TimelineMarker) -> Self {
        Self {
            id: marker.id.clone(),
            prompt: PromptDialog::new(
                ("rename_marker", marker.id.clone()),
                tr("Rename marker"),
                tr("Marker name"),
                marker.name.clone(),
            )
            .confirm(tr("Rename"))
            .cancel(tr("Cancel")),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> (bool, Option<TimelineAnnotation>) {
        let outcome = self.prompt.show(ctx, |name| {
            name.is_empty()
                .then(|| tr("Enter a marker name").to_owned())
        });
        match outcome {
            Some(PromptOutcome::Submitted(name)) => (
                true,
                Some(TimelineAnnotation::RenameMarker {
                    id: self.id.clone(),
                    name,
                }),
            ),
            Some(PromptOutcome::Cancelled | PromptOutcome::Dismissed) => (true, None),
            None => (false, None),
        }
    }
}
