use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, ProjectionShape, StageOutput},
    producer::ShapeEdit,
};

use crate::{
    dialog::{ConfirmAction, ConfirmDialog},
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    stage_view, theme,
};

#[derive(Default)]
pub struct MaskEditor {
    identity: Option<String>,
    confirm_delete: bool,
}

impl MaskEditor {
    fn target<'a>(
        &self,
        selection: &Selection,
        project: &'a Project,
    ) -> Option<(&'a StageOutput, &'a ProjectionShape)> {
        let Some(SelectionTarget::Mask { output, id }) = selection.primary() else {
            return None;
        };
        let output = project
            .stage
            .outputs
            .iter()
            .find(|screen| &screen.id == output)?;
        let mask = output.masks.iter().find(|mask| &mask.id == id)?;
        Some((output, mask))
    }
}

impl PropertyEditor for MaskEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Mask { .. }))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some((output, mask)) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        let index = project
            .stage
            .outputs
            .iter()
            .position(|screen| screen.id == output.id)
            .unwrap_or(0);
        InspectorSummary {
            kind: tr("MASK"),
            title: mask.name.clone(),
            subtitle: output.display_name().to_owned(),
            color: stage_view::output_color(index),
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
        let Some((output, current)) = self.target(selection, project) else {
            return;
        };
        let output = output.clone();
        let current = current.clone();
        let index = project
            .stage
            .outputs
            .iter()
            .position(|screen| screen.id == output.id)
            .unwrap_or(0);
        let color = stage_view::output_color(index);
        if self.identity.as_deref() != Some(current.id.as_str()) {
            self.identity = Some(current.id.clone());
            self.confirm_delete = false;
        }
        let mut edited = current.clone();
        let mut changed = false;
        preview::mask(ui, &edited, &output, color);

        let header = section::header(ui, "mask-identity", tr("IDENTITY"), true, None);
        if header.open {
            let mut name = edited.name.clone();
            ui.add_enabled_ui(ctx.can_edit && !edited.locked, |ui| {
                let response = field::text(ui, tr("Name"), &mut name);
                if response.changed() && edited.name != name {
                    edited.name = name;
                    changed = true;
                }
            });
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                if ui.checkbox(&mut edited.locked, tr("Locked")).changed() {
                    changed = true;
                }
                if ui.checkbox(&mut edited.visible, tr("Visible")).changed() {
                    changed = true;
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "mask-shape", tr("SHAPE"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit && !edited.locked, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label(tr("Feather"));
                    if ui
                        .add(
                            egui::DragValue::new(&mut edited.feather)
                                .range(0..=ProjectionShape::MAX_FEATHER)
                                .suffix(" px"),
                        )
                        .labelled_by(label.id)
                        .changed()
                    {
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Mode"));
                    if ui
                        .selectable_label(!edited.keep_inside, tr("Hide inside"))
                        .clicked()
                        && edited.keep_inside
                    {
                        edited.keep_inside = false;
                        changed = true;
                    }
                    if ui
                        .selectable_label(edited.keep_inside, tr("Keep inside"))
                        .clicked()
                        && !edited.keep_inside
                    {
                        edited.keep_inside = true;
                        changed = true;
                    }
                });
            });
            ui.label(theme::muted(message(
                "{count} node(s) in {paths} path(s)",
                &[
                    (
                        "count",
                        &edited.outline.contours.iter().map(Vec::len).sum::<usize>(),
                    ),
                    ("paths", &edited.outline.contours.len()),
                ],
            )));
        }
        section::gap(ui);

        if changed {
            actions.push(InspectorAction::Edit(InspectorEdit::Shape(
                ShapeEdit::Save {
                    output: Some(output.id.clone()),
                    shape: edited.clone(),
                },
            )));
        }

        if ui
            .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete mask…")))
            .clicked()
        {
            self.confirm_delete = true;
        }
        if self.confirm_delete && ctx.can_edit {
            let choice = ConfirmDialog::new(
                ("delete-mask", &output.id, &edited.id),
                tr("Delete mask"),
                tr("Delete this mask?"),
            )
            .primary(tr("Delete"))
            .cancel(tr("Cancel"))
            .danger()
            .show(ui.ctx());
            match choice {
                Some(ConfirmAction::Primary) => {
                    actions.push(InspectorAction::Edit(InspectorEdit::Shape(
                        ShapeEdit::Delete {
                            output: Some(output.id.clone()),
                            id: edited.id.clone(),
                        },
                    )));
                    actions.push(InspectorAction::Select(SelectionTarget::Output(
                        output.id.clone(),
                    )));
                    self.confirm_delete = false;
                }
                Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {
                    self.confirm_delete = false;
                }
                Some(ConfirmAction::Secondary) | None => {}
            }
        }
    }
}
