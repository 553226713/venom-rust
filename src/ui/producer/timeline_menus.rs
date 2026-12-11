use eframe::egui;
use venom::localization::tr;
use venom::{
    model::{MediaCue, Project},
    producer::{BatchCueMove, CueBatch, CueEdit},
};

use super::{theme, timeline_command::TimelineCommand, timeline_interaction::TimelineInteraction};

pub fn cue_menu(
    response: &egui::Response,
    project: &Project,
    cue: &MediaCue,
    name: &str,
    playhead: u64,
    selection: &[String],
    interaction: &mut TimelineInteraction,
) {
    response.context_menu(|ui| {
        let multiple = selection.len() > 1;
        if multiple {
            title(ui, &format!("{} cues selected", selection.len()));
        } else {
            title(ui, name);
        }
        let editable = project
            .cue_track(&cue.id)
            .is_some_and(|track| !track.settings.locked);
        if item(ui, tr("Go to cue start"), true) {
            interaction.seek = Some(cue.start_frame);
        }
        ui.separator();
        if multiple {
            batch_menu(ui, project, selection, interaction);
            return;
        }
        let can_split = (cue.start_frame + 1..cue.end_frame()).contains(&playhead);
        if item(ui, tr("Split at playhead"), can_split && editable) {
            interaction.edit = Some((CueEdit::split(&cue.id, playhead), playhead));
        }
        if item(ui, tr("Copy cue"), true) {
            interaction.command = Some(TimelineCommand::CopyCue(cue.id.clone()));
        }
        if item(ui, tr("Duplicate"), editable) {
            interaction.edit = CueEdit::duplicate(project, &cue.id);
            if interaction.edit.is_none() {
                interaction.error =
                    Some(tr("The duplicate would exceed the timeline range").into());
            }
        }
        if item(ui, tr("Delete cue"), editable) {
            interaction.command = Some(TimelineCommand::DeleteCue {
                id: cue.id.clone(),
                close_gap: false,
            });
        }
        if item(ui, tr("Delete and close the gap"), editable) {
            interaction.command = Some(TimelineCommand::DeleteCue {
                id: cue.id.clone(),
                close_gap: true,
            });
        }
        if editable
            && let Some(track) = project.cue_track(&cue.id)
            && let Some(index) = track.cues.iter().position(|item| item.id == cue.id)
        {
            let before = index.checked_sub(1).and_then(|i| track.cues.get(i));
            let after = track.cues.get(index + 1);
            for (caption, pair) in [
                (
                    tr("Roll previous cut to playhead"),
                    before.map(|other| (other, cue)),
                ),
                (
                    tr("Roll next cut to playhead"),
                    after.map(|other| (cue, other)),
                ),
            ] {
                if let Some((left, right)) =
                    pair.filter(|(left, right)| left.end_frame() == right.start_frame)
                    && item(
                        ui,
                        caption,
                        left.group_id.is_none()
                            && right.group_id.is_none()
                            && left.start_frame < playhead
                            && playhead < right.end_frame()
                            && playhead != right.start_frame,
                    )
                {
                    interaction.command = Some(TimelineCommand::RollCut {
                        left: left.id.clone(),
                        frame: playhead,
                    });
                }
            }
        }
        if let Some(id) = &cue.asset_id {
            ui.separator();
            if item(ui, tr("Show in media library"), true) {
                interaction.command = Some(TimelineCommand::RevealMedia(id.clone()));
            }
        }
    });
}

fn batch_menu(
    ui: &mut egui::Ui,
    project: &Project,
    selection: &[String],
    interaction: &mut TimelineInteraction,
) {
    let writable = selection.iter().all(|id| {
        project
            .cue_track(id)
            .is_some_and(|track| !track.settings.locked)
    });
    let grouped = selection
        .iter()
        .any(|id| project.cue(id).is_some_and(|cue| cue.group_id.is_some()));
    for (label, edit, enabled) in [
        (
            tr("Group selection"),
            CueBatch::Group(selection.to_vec()),
            writable,
        ),
        (
            tr("Ungroup selection"),
            CueBatch::Ungroup(selection.to_vec()),
            writable && grouped,
        ),
        (
            tr("Delete selection"),
            CueBatch::Delete {
                ids: selection.to_vec(),
                close_gap: false,
            },
            writable,
        ),
        (
            tr("Delete and close the gap"),
            CueBatch::Delete {
                ids: selection.to_vec(),
                close_gap: true,
            },
            writable,
        ),
    ] {
        if item(ui, label, enabled) {
            interaction.command = Some(TimelineCommand::Batch { edit, seek: None });
        }
    }
    ui.separator();
    for (label, frame_delta) in [
        (tr("Nudge left one frame"), -1),
        (tr("Nudge right one frame"), 1),
    ] {
        if item(ui, label, writable) {
            interaction.command = Some(TimelineCommand::Batch {
                edit: CueBatch::Move(BatchCueMove {
                    ids: selection.to_vec(),
                    frame_delta,
                    track_delta: 0,
                }),
                seek: None,
            });
        }
    }
}

pub fn title(ui: &mut egui::Ui, name: &str) {
    ui.set_width(209.0);
    ui.add(egui::Label::new(theme::muted(name)).truncate());
    ui.separator();
}

pub fn item(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let clicked = ui
        .add_enabled(
            enabled,
            egui::Button::new(label)
                .min_size(egui::vec2(ui.available_width(), 22.0))
                .frame_when_inactive(false),
        )
        .clicked();
    if clicked {
        ui.close();
    }
    clicked
}
