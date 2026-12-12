use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, ProjectionShape},
    producer::ShapeEdit,
};

use crate::{
    dialog::{ConfirmAction, ConfirmDialog},
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    theme,
};

#[derive(Default)]
pub struct SurfaceEditor {
    identity: Option<String>,
    confirm_delete: bool,
}

impl SurfaceEditor {
    fn target<'a>(
        &self,
        selection: &Selection,
        project: &'a Project,
    ) -> Option<&'a ProjectionShape> {
        let Some(SelectionTarget::Surface(id)) = selection.primary() else {
            return None;
        };
        project.stage.surfaces.iter().find(|shape| &shape.id == id)
    }
}

impl PropertyEditor for SurfaceEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Surface(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(shape) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        InspectorSummary {
            kind: tr("SURFACE"),
            title: shape.name.clone(),
            subtitle: message(
                "{count} node(s)",
                &[(
                    "count",
                    &shape.outline.contours.iter().map(Vec::len).sum::<usize>(),
                )],
            ),
            color: egui::Color32::from_rgb(117, 169, 168),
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
        if self.identity.as_deref() != Some(current.id.as_str()) {
            self.identity = Some(current.id.clone());
            self.confirm_delete = false;
        }
        let mut edited = current.clone();
        let mut changed = false;
        preview::surface(ui, &edited, &project.stage);

        let header = section::header(ui, "surface-identity", tr("IDENTITY"), true, None);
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
            });
        }
        section::gap(ui);

        let header = section::header(ui, "surface-shape", tr("SHAPE"), true, None);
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
                        .selectable_label(!edited.keep_inside, tr("Hide outside"))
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

        let selected_nodes = selection.nodes();
        if !selected_nodes.is_empty() {
            let header = section::header(ui, "surface-nodes", tr("NODES"), true, None);
            if header.open {
                if selected_nodes.len() == 1 {
                    let node_ref = selected_nodes[0];
                    let locked = edited.locked;
                    if let Some(node) = edited
                        .outline
                        .contours
                        .get_mut(node_ref.contour)
                        .and_then(|path| path.get_mut(node_ref.index))
                    {
                        let units = ProjectionShape::STAGE_UNITS_PER_PIXEL;
                        ui.label(theme::muted(message(
                            "Node {node} · path {path}",
                            &[("node", &node_ref.index), ("path", &node_ref.contour)],
                        )));
                        ui.add_enabled_ui(!locked && ctx.can_edit, |ui| {
                            let mut px = (node.position[0] as f64 / units).round() as i32;
                            let mut py = (node.position[1] as f64 / units).round() as i32;
                            let before = (px, py);
                            field::pair_i32(ui, "X", &mut px, "Y", &mut py);
                            if (px, py) != before {
                                node.position = [
                                    (f64::from(px) * units).round() as i32,
                                    (f64::from(py) * units).round() as i32,
                                ];
                                changed = true;
                            }
                            let mut ix = (node.incoming[0] as f64 / units).round() as i32;
                            let mut iy = (node.incoming[1] as f64 / units).round() as i32;
                            let before = (ix, iy);
                            field::pair_i32(ui, tr("In X"), &mut ix, tr("In Y"), &mut iy);
                            if (ix, iy) != before {
                                node.incoming = [
                                    (f64::from(ix) * units).round() as i32,
                                    (f64::from(iy) * units).round() as i32,
                                ];
                                changed = true;
                            }
                            let mut ox = (node.outgoing[0] as f64 / units).round() as i32;
                            let mut oy = (node.outgoing[1] as f64 / units).round() as i32;
                            let before = (ox, oy);
                            field::pair_i32(ui, tr("Out X"), &mut ox, tr("Out Y"), &mut oy);
                            if (ox, oy) != before {
                                node.outgoing = [
                                    (f64::from(ox) * units).round() as i32,
                                    (f64::from(oy) * units).round() as i32,
                                ];
                                changed = true;
                            }
                            if ui.checkbox(&mut node.smooth, tr("Smooth")).changed() {
                                changed = true;
                            }
                        });
                    }
                } else {
                    ui.label(message(
                        "{count} nodes selected",
                        &[("count", &selected_nodes.len())],
                    ));
                }
            }
            section::gap(ui);
        }

        if changed {
            actions.push(InspectorAction::Edit(InspectorEdit::Shape(
                ShapeEdit::Save {
                    output: None,
                    shape: edited.clone(),
                },
            )));
        }

        let links = project
            .layers
            .iter()
            .flat_map(|layer| &layer.cues)
            .filter(|cue| cue.surface_id.as_deref() == Some(edited.id.as_str()))
            .count();
        ui.label(theme::muted(message(
            "Used by {count} cue(s)",
            &[("count", &links)],
        )));
        if ui
            .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete shape…")))
            .clicked()
        {
            self.confirm_delete = true;
        }
        if self.confirm_delete && ctx.can_edit {
            let choice = ConfirmDialog::new(
                ("delete-surface", edited.id.clone()),
                tr("Delete shape"),
                message(
                    "Delete this shape? {count} cue(s) will return to the full stage.",
                    &[("count", &links)],
                ),
            )
            .primary(tr("Delete"))
            .cancel(tr("Cancel"))
            .danger()
            .show(ui.ctx());
            match choice {
                Some(ConfirmAction::Primary) => {
                    actions.push(InspectorAction::Edit(InspectorEdit::Shape(
                        ShapeEdit::Delete {
                            output: None,
                            id: edited.id.clone(),
                        },
                    )));
                    self.confirm_delete = false;
                }
                Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {
                    self.confirm_delete = false;
                }
                Some(ConfirmAction::Secondary) | None => {}
            }
        }

        if ctx.show_advanced {
            section::gap(ui);
            let header = section::header(ui, "surface-advanced", tr("ADVANCED"), false, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("ID")));
                    ui.add(egui::Label::new(theme::mono(edited.id.clone())).truncate());
                });
            }
        }
    }
}
