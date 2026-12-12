use eframe::egui::{self, Ui};
use venom::{
    asset_manager::AssetHealth,
    localization::{message, tr},
    model::{CueEffects, MediaCue, MediaEnd, Project, VisualPlacement},
    producer::CueEdit,
};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    theme,
    timeline_command::TimelineCommand,
};

#[derive(Default)]
pub struct CueEditor {
    identity: Option<String>,
    original: Option<MediaCue>,
    start: String,
    duration: String,
    source_in: String,
    timing_error: Option<String>,
    placement: Option<VisualPlacement>,
    placement_original: Option<VisualPlacement>,
    track_placement: Option<VisualPlacement>,
    effects: CueEffects,
    effects_original: CueEffects,
}

impl CueEditor {
    fn target<'a>(&self, selection: &Selection, project: &'a Project) -> Option<&'a MediaCue> {
        let Some(SelectionTarget::Cue(id)) = selection.primary() else {
            return None;
        };
        project.cue(id)
    }

    fn effective_placement(
        cue: &MediaCue,
        track_default: Option<VisualPlacement>,
        project: &Project,
    ) -> VisualPlacement {
        cue.placement
            .or(track_default)
            .unwrap_or_else(|| VisualPlacement::in_output(&project.stage, cue.output_id.as_deref()))
    }
}

impl PropertyEditor for CueEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Cue(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(cue) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        let asset = project.asset_for(cue);
        let name = asset.map_or_else(
            || tr("Test pattern").to_owned(),
            |asset| asset.display_name().into_owned(),
        );
        let track = project.cue_track(&cue.id);
        InspectorSummary {
            kind: tr("CUE"),
            title: name,
            subtitle: track.map_or_else(
                || {
                    message(
                        "{start} – {end} fr",
                        &[("start", &cue.start_frame), ("end", &cue.end_frame())],
                    )
                },
                |track| {
                    message(
                        "{track} · {start} – {end} fr",
                        &[
                            ("track", &track.name),
                            ("start", &cue.start_frame),
                            ("end", &cue.end_frame()),
                        ],
                    )
                },
            ),
            color: if asset.is_some_and(|asset| asset.is_video()) {
                theme::ACCENT
            } else {
                theme::GOOD
            },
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
        let Some(current) = self.target(selection, project).cloned() else {
            return;
        };
        let Some(track) = project.cue_track(&current.id).cloned() else {
            return;
        };
        let asset = project.asset_for(&current);
        let name = asset.map_or_else(
            || tr("Test pattern").to_owned(),
            |asset| asset.display_name().into_owned(),
        );
        let video = asset.is_some_and(|asset| asset.is_video());
        let effective = Self::effective_placement(&current, track.settings.placement, project);
        if self.identity.as_deref() != Some(current.id.as_str())
            || self.original.as_ref() != Some(&current)
            || (self.placement == self.placement_original
                && self.track_placement != track.settings.placement)
        {
            self.identity = Some(current.id.clone());
            self.original = Some(current.clone());
            self.start = current.start_frame.to_string();
            self.duration = current.duration_frames.to_string();
            self.source_in = current.source_in_frame.to_string();
            self.timing_error = None;
            self.placement = Some(effective);
            self.placement_original = Some(effective);
            self.track_placement = track.settings.placement;
            self.effects = current.effects;
            self.effects_original = current.effects;
        }
        let editable = ctx.can_edit && !track.settings.locked;

        preview::cue(ui, &current, &name, video, project.duration_frames());
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(name.clone())
                        .font(theme::semibold(12.0))
                        .color(theme::TEXT),
                )
                .truncate(),
            );
            if let Some(asset) = asset
                && let Some(status) = ctx.document.asset_status(&asset.id)
            {
                let (label, color) = match status.health {
                    AssetHealth::Ready => (tr("Ready"), theme::GOOD),
                    AssetHealth::Missing => (tr("Missing"), theme::ERROR),
                    AssetHealth::Corrupt => (tr("Corrupt"), theme::ERROR),
                    AssetHealth::Unreadable => (tr("Unreadable"), theme::WARNING),
                };
                ui.label(field::badge(label, color));
            }
            if !editable && track.settings.locked {
                ui.label(field::badge(tr("Track locked"), theme::WARNING));
            }
        });
        let header = section::header(ui, "cue-timing", tr("TIMING"), true, None);
        if header.open {
            ui.add_enabled_ui(editable, |ui| {
                ui.columns(2, |columns| {
                    field::text(&mut columns[0], tr("Start frame"), &mut self.start);
                    field::text(&mut columns[1], tr("Duration"), &mut self.duration);
                });
                ui.columns(2, |columns| {
                    field::text(&mut columns[0], tr("Source in"), &mut self.source_in);
                    columns[1].label(theme::muted(tr("End frame")));
                    let end = self.start.trim().parse::<u64>().ok().and_then(|start| {
                        self.duration
                            .trim()
                            .parse::<u64>()
                            .ok()
                            .map(|duration| start.saturating_add(duration))
                    });
                    columns[1].label(theme::mono(
                        end.map_or_else(|| "—".into(), |end| end.to_string()),
                    ));
                });
            });
            let changed = self.start != current.start_frame.to_string()
                || self.duration != current.duration_frames.to_string()
                || self.source_in != current.source_in_frame.to_string();
            if let Some(error) = &self.timing_error {
                ui.colored_label(theme::ERROR, error);
            }
            if ui
                .add_enabled(editable && changed, egui::Button::new(tr("Apply timing")))
                .clicked()
            {
                match (
                    self.start.trim().parse::<u64>(),
                    self.duration.trim().parse::<u64>(),
                    self.source_in.trim().parse::<u64>(),
                ) {
                    (Ok(start), Ok(duration), Ok(source_in)) if duration > 0 => {
                        self.timing_error = None;
                        actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit {
                            cue_id: current.id.clone(),
                            action: venom::producer::CueAction::SetRange {
                                start,
                                duration,
                                source_in,
                            },
                        })));
                    }
                    _ => {
                        self.timing_error = Some(
                            tr("Enter whole frame numbers and a duration greater than zero.")
                                .to_owned(),
                        );
                    }
                }
            }
        }
        section::gap(ui);

        let header = section::header(ui, "cue-placement", tr("PLACEMENT"), true, None);
        if header.open {
            let source = if current.placement.is_some() {
                tr("Custom")
            } else if track.settings.placement.is_some() {
                tr("Track default")
            } else {
                tr("Stage placement")
            };
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr("Source")));
                ui.label(field::badge(source, theme::ACCENT));
            });
            if let Some(placement) = self.placement.as_mut() {
                super::placement::fields(ui, placement, editable);
            }
            let changed = self.placement != self.placement_original;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        editable && changed,
                        egui::Button::new(tr("Apply placement")),
                    )
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit {
                        cue_id: current.id.clone(),
                        action: venom::producer::CueAction::SetPlacement(self.placement),
                    })));
                }
                if ui
                    .add_enabled(
                        editable && current.placement.is_some(),
                        egui::Button::new(tr("Reset to inherited")),
                    )
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit {
                        cue_id: current.id.clone(),
                        action: venom::producer::CueAction::SetPlacement(None),
                    })));
                }
                if ui
                    .add_enabled(
                        editable && self.placement.is_some(),
                        egui::Button::new(tr("Use as track default")),
                    )
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Track {
                        id: track.id.clone(),
                        edit: venom::producer::TrackEdit::SetPlacement(self.placement),
                    }));
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "cue-links", tr("OUTPUT & SURFACE"), true, None);
        if header.open {
            ui.add_enabled_ui(editable, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Output")));
                    let mut output = current.output_id.clone();
                    egui::ComboBox::from_id_salt(("cue-output", &current.id))
                        .selected_text(
                            output
                                .as_ref()
                                .and_then(|id| {
                                    project.stage.outputs.iter().find(|item| &item.id == id)
                                })
                                .map_or(tr("Full stage"), |output| output.display_name()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut output, None, tr("Full stage"));
                            for screen in &project.stage.outputs {
                                ui.selectable_value(
                                    &mut output,
                                    Some(screen.id.clone()),
                                    screen.display_name(),
                                );
                            }
                        });
                    if output != current.output_id {
                        actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit {
                            cue_id: current.id.clone(),
                            action: venom::producer::CueAction::SetOutput(output),
                        })));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Projection surface")));
                    let mut surface = current.surface_id.clone();
                    egui::ComboBox::from_id_salt(("cue-surface", &current.id))
                        .selected_text(
                            surface
                                .as_ref()
                                .and_then(|id| {
                                    project.stage.surfaces.iter().find(|shape| &shape.id == id)
                                })
                                .map_or(tr("No projection surface"), |shape| shape.name.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut surface, None, tr("No projection surface"));
                            for shape in &project.stage.surfaces {
                                ui.selectable_value(
                                    &mut surface,
                                    Some(shape.id.clone()),
                                    &shape.name,
                                );
                            }
                        });
                    if surface != current.surface_id {
                        actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit {
                            cue_id: current.id.clone(),
                            action: venom::producer::CueAction::SetSurface(surface),
                        })));
                    }
                });
            });
            if let Some(asset) = asset {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Asset")));
                    ui.add(egui::Label::new(theme::mono(asset.display_name())).truncate());
                    if ui.button(tr("Reveal")).clicked() {
                        actions.push(InspectorAction::Timeline(TimelineCommand::RevealMedia(
                            asset.id.clone(),
                        )));
                    }
                });
            }
        }
        section::gap(ui);

        let header = section::header(ui, "cue-effects", tr("PLAYBACK EFFECTS"), true, None);
        if header.open {
            ui.add_enabled_ui(editable, |ui| {
                field::number_u64(ui, tr("Fade in"), &mut self.effects.fade_in_frames);
                field::number_u64(ui, tr("Fade out"), &mut self.effects.fade_out_frames);
                field::number_u64(ui, tr("Crossfade in"), &mut self.effects.crossfade_frames)
                    .on_hover_text(tr("Use at least 2 frames for a crossfade."));
                if self.effects.crossfade_frames == 1 {
                    ui.colored_label(theme::WARNING, tr("Crossfade needs at least 2 frames."));
                }
                if video {
                    ui.horizontal(|ui| {
                        ui.label(theme::muted(tr("At source end")));
                        let previous = self.effects.media_end;
                        egui::ComboBox::from_id_salt(("cue-media-end", &current.id))
                            .selected_text(media_end_label(self.effects.media_end))
                            .show_ui(ui, |ui| {
                                for mode in [
                                    MediaEnd::Fit,
                                    MediaEnd::Stop,
                                    MediaEnd::Loop,
                                    MediaEnd::Hold,
                                ] {
                                    ui.selectable_value(
                                        &mut self.effects.media_end,
                                        mode,
                                        media_end_label(mode),
                                    );
                                }
                            });
                        if self.effects.media_end != previous {
                            self.effects.loop_in_frame = None;
                        }
                    });
                }
            });
            if ui
                .add_enabled(
                    editable && self.effects != self.effects_original,
                    egui::Button::new(tr("Apply effects")),
                )
                .clicked()
            {
                actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit {
                    cue_id: current.id.clone(),
                    action: venom::producer::CueAction::SetEffects(self.effects),
                })));
            }
        }
        section::gap(ui);

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(editable, egui::Button::new(tr("Duplicate")))
                .clicked()
                && let Some((edit, _)) = CueEdit::duplicate(project, &current.id)
            {
                actions.push(InspectorAction::Edit(InspectorEdit::Cue(edit)));
            }
            if ui
                .add_enabled(
                    editable && ctx.frame > current.start_frame && ctx.frame < current.end_frame(),
                    egui::Button::new(tr("Split at playhead")),
                )
                .clicked()
            {
                actions.push(InspectorAction::Edit(InspectorEdit::Cue(CueEdit::split(
                    &current.id,
                    ctx.frame,
                ))));
            }
            if ui
                .add_enabled(editable, egui::Button::new(tr("Delete")))
                .clicked()
            {
                actions.push(InspectorAction::Timeline(TimelineCommand::DeleteCue {
                    id: current.id.clone(),
                    close_gap: false,
                }));
            }
        });

        if ctx.show_advanced {
            section::gap(ui);
            let header = section::header(ui, "cue-advanced", tr("ADVANCED"), false, None);
            if header.open {
                for (label, value) in [
                    (tr("Cue ID"), current.id.clone()),
                    (
                        tr("Group ID"),
                        current
                            .group_id
                            .clone()
                            .unwrap_or_else(|| tr("None").to_owned()),
                    ),
                    (
                        tr("Asset ID"),
                        current
                            .asset_id
                            .clone()
                            .unwrap_or_else(|| tr("None").to_owned()),
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(theme::muted(label));
                        ui.add(egui::Label::new(theme::mono(value)).truncate());
                    });
                }
            }
        }
    }
}

fn media_end_label(mode: MediaEnd) -> &'static str {
    match mode {
        MediaEnd::Fit => tr("Fit source range"),
        MediaEnd::Stop => tr("Stop"),
        MediaEnd::Loop => tr("Loop"),
        MediaEnd::Hold => tr("Hold last frame"),
    }
}
