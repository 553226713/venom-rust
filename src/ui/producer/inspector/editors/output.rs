use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, StageOutput},
    producer::ScreenEdit,
};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    stage_view, theme,
};

#[derive(Default)]
pub struct OutputEditor {
    identity: Option<String>,
    original: Option<StageOutput>,
    draft: Option<StageOutput>,
    name: String,
    confirm_delete: bool,
}

impl OutputEditor {
    fn target<'a>(&self, selection: &Selection, project: &'a Project) -> Option<&'a StageOutput> {
        let Some(SelectionTarget::Output(id)) = selection.primary() else {
            return None;
        };
        project.stage.outputs.iter().find(|output| &output.id == id)
    }
}

impl PropertyEditor for OutputEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Output(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(output) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        let index = project
            .stage
            .outputs
            .iter()
            .position(|item| item.id == output.id)
            .unwrap_or(0);
        let color = stage_view::output_color(index);
        InspectorSummary {
            kind: tr("OUTPUT"),
            title: output.display_name().to_owned(),
            subtitle: format!("{} × {} px", output.width, output.height),
            color,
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
        if self.identity.as_deref() != Some(current.id.as_str())
            || self.original.as_ref() != Some(&current)
        {
            self.identity = Some(current.id.clone());
            self.original = Some(current.clone());
            self.draft = Some(current.clone());
            self.name = current.display_name().to_owned();
            self.confirm_delete = false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        let index = project
            .stage
            .outputs
            .iter()
            .position(|item| item.id == current.id)
            .unwrap_or(0);
        let color = stage_view::output_color(index);
        preview::output(ui, &project.stage, draft, color);

        let header = section::header(ui, "output-identity", tr("IDENTITY"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let response = field::text(ui, tr("Name"), &mut self.name);
                if response.lost_focus() {
                    draft.name = (!self.name.trim().is_empty() && self.name != draft.id)
                        .then(|| self.name.trim().to_owned());
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "output-crop", tr("CROP"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let mut x = draft.x as u64;
                let mut y = draft.y as u64;
                let (rx, ry) = field::pair_u64(ui, "X", &mut x, "Y", &mut y);
                if rx.changed() || ry.changed() {
                    draft.x = x.min(u32::MAX as u64) as u32;
                    draft.y = y.min(u32::MAX as u64) as u32;
                }
            });
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                field::pair_nonzero(ui, tr("W"), &mut draft.width, tr("H"), &mut draft.height);
            });
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                if ui.button(tr("Use full canvas")).clicked() {
                    (draft.x, draft.y, draft.width, draft.height) =
                        (0, 0, project.stage.width, project.stage.height);
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "output-target", tr("OUTPUT"), true, None);
        if header.open {
            if let Some(routing) = ctx.routing {
                let mut target = routing.binding(&draft.id);
                let before = target.clone();
                routing.choose_target(ui, &draft.id, &mut target);
                if target != before {
                    actions.push(InspectorAction::SetOutputTarget {
                        id: draft.id.clone(),
                        target,
                    });
                }
            } else {
                ui.label(theme::muted(tr(
                    "Open the Layout workspace to bind a display.",
                )));
            }
        }
        section::gap(ui);

        let header = section::header(ui, "output-masks", tr("MASKS"), true, None);
        if header.open {
            ui.horizontal(|ui| {
                ui.label(theme::muted(message(
                    "{count} mask(s)",
                    &[("count", &draft.masks.len())],
                )));
                if ui.button(tr("Edit masks…")).clicked() {
                    actions.push(InspectorAction::EditMasks(draft.id.clone()));
                }
            });
        }

        let changed = self.original.as_ref() != Some(&*draft);
        if changed {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ctx.can_edit, egui::Button::new(tr("Apply")))
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Screen(
                        ScreenEdit::Update(draft.clone()),
                    )));
                }
                if ui.button(tr("Revert")).clicked()
                    && let Some(original) = &self.original
                {
                    *draft = original.clone();
                }
            });
        }

        section::gap(ui);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Preview screen")).clicked() {
                actions.push(InspectorAction::PreviewOutput(draft.id.clone()));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Duplicate")))
                .clicked()
            {
                actions.push(InspectorAction::Edit(InspectorEdit::Screen(
                    ScreenEdit::Duplicate(draft.id.clone()),
                )));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete…")))
                .clicked()
            {
                self.confirm_delete = true;
            }
        });
        if self.confirm_delete {
            let references = project
                .layers
                .iter()
                .flat_map(|layer| &layer.cues)
                .filter(|cue| cue.output_id.as_deref() == Some(draft.id.as_str()))
                .count();
            ui.label(message(
                "Delete {name}? {count} cue(s) will move to the full stage.",
                &[("name", &draft.display_name()), ("count", &references)],
            ));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete")))
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Screen(
                        ScreenEdit::Delete {
                            id: draft.id.clone(),
                            move_cues_to_stage: true,
                        },
                    )));
                    self.confirm_delete = false;
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm_delete = false;
                }
            });
        }

        if ctx.show_advanced {
            section::gap(ui);
            let header = section::header(ui, "output-advanced", tr("ADVANCED"), false, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("ID")));
                    ui.add(egui::Label::new(theme::mono(draft.id.clone())).truncate());
                });
            }
        }
    }
}
