use eframe::egui;
use venom::localization::tr;
use venom::{
    model::{Project, TrackColor},
    producer::TrackEdit,
};

use super::TimelineView;
use crate::{
    clipboard_target::ClipboardTarget, timeline_command::TimelineCommand,
    timeline_interaction::TimelineInteraction, timeline_menus, track_rename::TrackRename,
};

impl TimelineView {
    pub(super) fn track_menu(
        &mut self,
        track_response: &egui::Response,
        project: &Project,
        index: usize,
        frame: u64,
        interaction: &mut TimelineInteraction,
    ) {
        let layer = &project.layers[index];
        track_response.context_menu(|ui| {
            timeline_menus::title(ui, &layer.name);
            if timeline_menus::item(ui, tr("Paste cue at playhead"), !layer.settings.locked) {
                interaction.command = Some(TimelineCommand::Paste(ClipboardTarget::Timeline {
                    track: Some(layer.id.clone()),
                    frame,
                }));
            }
            if timeline_menus::item(ui, tr("Rename track…"), !layer.settings.locked) {
                self.track_rename = Some(TrackRename::new(layer));
                ui.ctx().request_repaint();
            }
            for (label, target) in [
                (tr("Move track up"), index.checked_sub(1)),
                (
                    tr("Move track down"),
                    (index + 1 < project.layers.len()).then_some(index + 1),
                ),
            ] {
                if timeline_menus::item(ui, label, target.is_some() && !layer.settings.locked)
                    && let Some(target) = target
                {
                    interaction.command = Some(TimelineCommand::EditTrack {
                        id: layer.id.clone(),
                        action: TrackEdit::Reorder {
                            target: project.layers[target].id.clone(),
                        },
                    });
                }
            }
            ui.menu_button(tr("Track color"), |ui| {
                for (label, color) in [
                    (tr("Default"), None),
                    (tr("Blue"), Some(TrackColor::Blue)),
                    (tr("Teal"), Some(TrackColor::Teal)),
                    (tr("Green"), Some(TrackColor::Green)),
                    (tr("Amber"), Some(TrackColor::Amber)),
                    (tr("Rose"), Some(TrackColor::Rose)),
                    (tr("Violet"), Some(TrackColor::Violet)),
                ] {
                    if ui
                        .selectable_label(layer.settings.color == color, label)
                        .clicked()
                    {
                        interaction.command = Some(TimelineCommand::EditTrack {
                            id: layer.id.clone(),
                            action: TrackEdit::SetColor(color),
                        });
                        ui.close();
                    }
                }
            });
            if timeline_menus::item(ui, tr("Add track"), true) {
                interaction.command = Some(TimelineCommand::AddTrack);
            }
            let delete_label = if layer.cues.is_empty() {
                tr("Delete track")
            } else {
                tr("Delete track (empty tracks only)")
            };
            if timeline_menus::item(
                ui,
                delete_label,
                layer.cues.is_empty() && !layer.settings.locked,
            ) {
                interaction.command = Some(TimelineCommand::DeleteEmptyTrack(layer.id.clone()));
            }
        });
    }
}
