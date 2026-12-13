use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::Project,
    producer::{BatchCueMove, CueBatch},
};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, PropertyEditor, section, summary::InspectorSummary,
    },
    media_library::MediaAction,
    selection::{Selection, SelectionTarget},
    theme,
    timeline_command::TimelineCommand,
};

#[derive(Default)]
pub struct MultiEditor {
    folder: Option<String>,
}

impl PropertyEditor for MultiEditor {
    fn supports(&self, selection: &Selection) -> bool {
        selection.items().len() > 1
    }

    fn summary(&self, selection: &Selection, _project: &Project) -> InspectorSummary {
        let kind = if selection.items().iter().all(SelectionTarget::is_cue) {
            tr("cues")
        } else if selection.items().iter().all(SelectionTarget::is_asset) {
            tr("media items")
        } else {
            tr("objects")
        };
        InspectorSummary {
            kind: tr("MULTI"),
            title: message(
                "{count} {kind} selected",
                &[("count", &selection.items().len()), ("kind", &kind)],
            ),
            subtitle: tr("Common properties").to_owned(),
            color: theme::ACCENT,
            badges: Vec::new(),
        }
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        selection: &Selection,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    ) {
        let project = ctx.project();
        let items = selection.items();
        if items.iter().all(SelectionTarget::is_cue) {
            let ids: Vec<String> = items
                .iter()
                .filter_map(|item| match item {
                    SelectionTarget::Cue(id) => Some(id.clone()),
                    _ => None,
                })
                .collect();
            let tracks: Vec<_> = ids
                .iter()
                .filter_map(|id| project.cue_track(id))
                .map(|track| track.id.clone())
                .collect();
            let common_track = tracks
                .first()
                .filter(|first| tracks.iter().all(|id| id == *first));
            let outputs: Vec<_> = ids
                .iter()
                .filter_map(|id| project.cue(id))
                .map(|cue| cue.output_id.clone())
                .collect();
            let common_output = outputs
                .first()
                .filter(|first| outputs.iter().all(|id| id == *first));

            let header = section::header(ui, "multi-summary", tr("SELECTION"), true, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Track")));
                    ui.label(theme::mono(
                        common_track
                            .and_then(|id| project.layers.iter().find(|track| track.id == **id))
                            .map_or_else(|| tr("Mixed").to_owned(), |track| track.name.clone()),
                    ));
                });
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Output")));
                    let output_label = match common_output {
                        Some(Some(id)) => project
                            .stage
                            .outputs
                            .iter()
                            .find(|output| &output.id == id)
                            .map_or_else(
                                || tr("Mixed").to_owned(),
                                |output| output.display_name().to_owned(),
                            ),
                        Some(None) => tr("Full stage").to_owned(),
                        None => tr("Mixed").to_owned(),
                    };
                    ui.label(theme::mono(output_label));
                });
                let writable = ids.iter().all(|id| {
                    project
                        .cue_track(id)
                        .is_some_and(|track| !track.settings.locked)
                });
                ui.add_enabled_ui(writable && ctx.can_edit, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Nudge left")).clicked() {
                            actions.push(InspectorAction::Timeline(TimelineCommand::Batch {
                                edit: CueBatch::Move(BatchCueMove {
                                    ids: ids.clone(),
                                    frame_delta: -1,
                                    track_delta: 0,
                                }),
                                seek: None,
                            }));
                        }
                        if ui.button(tr("Nudge right")).clicked() {
                            actions.push(InspectorAction::Timeline(TimelineCommand::Batch {
                                edit: CueBatch::Move(BatchCueMove {
                                    ids: ids.clone(),
                                    frame_delta: 1,
                                    track_delta: 0,
                                }),
                                seek: None,
                            }));
                        }
                        if ui.button(tr("Group")).clicked() {
                            actions.push(InspectorAction::Timeline(TimelineCommand::Batch {
                                edit: CueBatch::Group(ids.clone()),
                                seek: None,
                            }));
                        }
                        if ui.button(tr("Ungroup")).clicked() {
                            actions.push(InspectorAction::Timeline(TimelineCommand::Batch {
                                edit: CueBatch::Ungroup(ids.clone()),
                                seek: None,
                            }));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Delete selection")).clicked() {
                            actions.push(InspectorAction::Timeline(TimelineCommand::Batch {
                                edit: CueBatch::Delete {
                                    ids: ids.clone(),
                                    close_gap: false,
                                },
                                seek: None,
                            }));
                        }
                        if ui.button(tr("Delete and close the gap")).clicked() {
                            actions.push(InspectorAction::Timeline(TimelineCommand::Batch {
                                edit: CueBatch::Delete {
                                    ids: ids.clone(),
                                    close_gap: true,
                                },
                                seek: None,
                            }));
                        }
                    });
                });
            }
        } else if items.iter().all(SelectionTarget::is_asset) {
            let ids: Vec<String> = items
                .iter()
                .filter_map(|item| match item {
                    SelectionTarget::Asset(id) => Some(id.clone()),
                    _ => None,
                })
                .collect();
            let used = ids.iter().any(|id| {
                ctx.document
                    .asset_status(id)
                    .is_some_and(|status| status.is_used())
            });
            if self
                .folder
                .as_ref()
                .is_some_and(|id| project.asset_folder(id).is_none())
            {
                self.folder = None;
            }
            let header = section::header(ui, "multi-media", tr("MEDIA SELECTION"), true, None);
            if header.open {
                ui.label(message(
                    "Selected {count} media item(s)",
                    &[("count", &ids.len())],
                ));
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Move selected")));
                    egui::ComboBox::from_id_salt("multi-asset-folder")
                        .selected_text(
                            self.folder
                                .as_deref()
                                .and_then(|id| project.asset_folder(id))
                                .map_or(tr("No folder"), |folder| folder.name.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.folder, None, tr("No folder"));
                            for folder in &project.asset_folders {
                                ui.selectable_value(
                                    &mut self.folder,
                                    Some(folder.id.clone()),
                                    &folder.name,
                                );
                            }
                        });
                    if ui
                        .add_enabled(ctx.can_edit, egui::Button::new(tr("Move selected")))
                        .clicked()
                    {
                        actions.push(InspectorAction::Media(MediaAction::Move {
                            ids: ids.clone(),
                            folder: self.folder.clone(),
                        }));
                    }
                });
                ui.add_enabled_ui(ctx.can_edit, |ui| {
                    if ui.button(tr("Copy media")).clicked()
                        && let Some(first) = ids.first()
                    {
                        actions.push(InspectorAction::Media(MediaAction::Copy(first.clone())));
                    }
                    if ui
                        .add_enabled(!used, egui::Button::new(tr("Remove selected")))
                        .on_hover_text(if used {
                            tr("Remove the cues that use these media items first")
                        } else {
                            tr("Remove these unused media items")
                        })
                        .clicked()
                    {
                        actions.push(InspectorAction::Media(MediaAction::Remove {
                            ids: ids.clone(),
                        }));
                    }
                });
            }
        } else {
            let mut counts = [0usize; 8];
            for item in items {
                let index = match item {
                    SelectionTarget::Cue(_) => 0,
                    SelectionTarget::Track(_) => 1,
                    SelectionTarget::Output(_) => 2,
                    SelectionTarget::Surface(_) => 3,
                    SelectionTarget::Asset(_) => 4,
                    SelectionTarget::Marker(_) => 5,
                    SelectionTarget::Section(_) => 6,
                    SelectionTarget::Mask { .. } => 7,
                    _ => continue,
                };
                counts[index] += 1;
            }
            let labels = [
                tr("Cues"),
                tr("Tracks"),
                tr("Screens"),
                tr("Projection surfaces"),
                tr("Media"),
                tr("Markers"),
                tr("Sections"),
                tr("Masks"),
            ];
            let header = section::header(ui, "multi-mixed", tr("SELECTION"), true, None);
            if header.open {
                ui.label(theme::muted(tr("Multiple object types selected.")));
                egui::Grid::new("multi-type-counts")
                    .num_columns(2)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for (label, count) in labels.into_iter().zip(counts) {
                            if count > 0 {
                                ui.label(theme::muted(label));
                                ui.label(theme::mono(count.to_string()));
                                ui.end_row();
                            }
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Select stage")).clicked() {
                        actions.push(InspectorAction::Select(SelectionTarget::Stage));
                    }
                    if ui.button(tr("Clear selection")).clicked() {
                        actions.push(InspectorAction::Select(SelectionTarget::Project));
                    }
                });
            }
        }
    }
}
