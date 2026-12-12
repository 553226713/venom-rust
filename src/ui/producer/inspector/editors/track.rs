use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, TrackColor, VisualPlacement},
    producer::TrackEdit,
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
pub struct TrackEditor {
    identity: Option<String>,
    name: String,
    color: Option<TrackColor>,
    locked: bool,
    hidden: bool,
    placement: Option<VisualPlacement>,
    original_placement: Option<VisualPlacement>,
}

impl TrackEditor {
    fn target<'a>(
        &self,
        selection: &Selection,
        project: &'a Project,
    ) -> Option<&'a venom::model::ProjectLayer> {
        let Some(SelectionTarget::Track(id)) = selection.primary() else {
            return None;
        };
        project.layers.iter().find(|track| &track.id == id)
    }
}

impl PropertyEditor for TrackEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Track(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(track) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        InspectorSummary {
            kind: tr("TRACK"),
            title: track.name.clone(),
            subtitle: message(
                "{count} cue(s) · {duration} fr",
                &[
                    ("count", &track.cues.len()),
                    ("duration", &project.duration_frames()),
                ],
            ),
            color: track
                .settings
                .color
                .map(crate::track_header::TrackHeader::color)
                .unwrap_or(theme::ACCENT),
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
        let Some(track) = self.target(selection, project).cloned() else {
            return;
        };
        if self.identity.as_deref() != Some(track.id.as_str()) {
            self.identity = Some(track.id.clone());
            self.name = track.name.clone();
            self.color = track.settings.color;
            self.locked = track.settings.locked;
            self.hidden = track.settings.hidden;
            self.placement = track.settings.placement;
            self.original_placement = track.settings.placement;
        }
        self.color = track.settings.color;
        self.locked = track.settings.locked;
        self.hidden = track.settings.hidden;
        if self.placement == self.original_placement
            && track.settings.placement != self.original_placement
        {
            self.placement = track.settings.placement;
            self.original_placement = track.settings.placement;
        }
        preview::track(ui, &track, project);

        let header = section::header(ui, "track-identity", tr("IDENTITY"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let response = field::text(ui, tr("Name"), &mut self.name);
                if response.lost_focus() && self.name.trim() != track.name {
                    actions.push(InspectorAction::Timeline(TimelineCommand::RenameTrack {
                        id: track.id.clone(),
                        name: self.name.trim().to_owned(),
                    }));
                }
            });
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr("Color")));
                for color in [
                    TrackColor::Blue,
                    TrackColor::Teal,
                    TrackColor::Green,
                    TrackColor::Amber,
                    TrackColor::Rose,
                    TrackColor::Violet,
                ] {
                    let selected = self.color == Some(color);
                    let fill = crate::track_header::TrackHeader::color(color);
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(20.0, 18.0), egui::Sense::click());
                    ui.painter().rect_filled(
                        rect.shrink(2.0),
                        3,
                        if selected {
                            fill
                        } else {
                            fill.linear_multiply(0.45)
                        },
                    );
                    if selected {
                        ui.painter().rect_stroke(
                            rect.shrink(1.0),
                            3,
                            egui::Stroke::new(1.0, theme::TEXT),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if response.clicked() && ctx.can_edit {
                        self.color = Some(color);
                        actions.push(InspectorAction::Edit(InspectorEdit::Track {
                            id: track.id.clone(),
                            edit: TrackEdit::SetColor(Some(color)),
                        }));
                    }
                }
                if ui.button(tr("None")).clicked() && ctx.can_edit {
                    self.color = None;
                    actions.push(InspectorAction::Edit(InspectorEdit::Track {
                        id: track.id.clone(),
                        edit: TrackEdit::SetColor(None),
                    }));
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "track-state", tr("STATE"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let locked = ui.checkbox(&mut self.locked, tr("Lock edits"));
                if locked.changed() {
                    actions.push(InspectorAction::Edit(InspectorEdit::Track {
                        id: track.id.clone(),
                        edit: TrackEdit::SetLocked(self.locked),
                    }));
                }
                let hidden = ui.checkbox(&mut self.hidden, tr("Hide from programme"));
                if hidden.changed() {
                    actions.push(InspectorAction::Edit(InspectorEdit::Track {
                        id: track.id.clone(),
                        edit: TrackEdit::SetHidden(self.hidden),
                    }));
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "track-placement", tr("DEFAULT PLACEMENT"), true, None);
        if header.open {
            let inherited = self.placement.is_none();
            if inherited {
                ui.label(theme::muted(tr("Cues inherit the stage placement.")));
                if ui.button(tr("Set default placement")).clicked() {
                    self.placement = Some(VisualPlacement::in_output(&project.stage, None));
                    self.original_placement = None;
                }
            } else if let Some(placement) = self.placement.as_mut() {
                super::placement::fields(ui, placement, ctx.can_edit && !track.settings.locked);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            ctx.can_edit && self.placement != self.original_placement,
                            egui::Button::new(tr("Apply placement")),
                        )
                        .clicked()
                    {
                        actions.push(InspectorAction::Edit(InspectorEdit::Track {
                            id: track.id.clone(),
                            edit: TrackEdit::SetPlacement(self.placement),
                        }));
                        self.original_placement = self.placement;
                    }
                    if ui.button(tr("Clear default")).clicked() {
                        self.placement = None;
                        actions.push(InspectorAction::Edit(InspectorEdit::Track {
                            id: track.id.clone(),
                            edit: TrackEdit::SetPlacement(None),
                        }));
                    }
                });
            }
        }

        if ctx.show_advanced {
            section::gap(ui);
            let header = section::header(ui, "track-advanced", tr("ADVANCED"), false, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("ID")));
                    ui.add(egui::Label::new(theme::mono(track.id.clone())).truncate());
                });
            }
        }
    }
}
