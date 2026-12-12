use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, ProjectionShape},
    producer::ShapeEdit,
};

use crate::{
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
    original: Option<ProjectionShape>,
    draft: Option<ProjectionShape>,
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
        if self.identity.as_deref() != Some(current.id.as_str())
            || self.original.as_ref() != Some(&current)
        {
            self.identity = Some(current.id.clone());
            self.original = Some(current.clone());
            self.draft = Some(current.clone());
            self.confirm_delete = false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        preview::surface(ui, draft, &project.stage);

        let header = section::header(ui, "surface-identity", tr("IDENTITY"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit && !draft.locked, |ui| {
                field::text(ui, tr("Name"), &mut draft.name);
            });
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.checkbox(&mut draft.locked, tr("Locked"));
            });
        }
        section::gap(ui);

        let header = section::header(ui, "surface-shape", tr("SHAPE"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit && !draft.locked, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label(tr("Feather"));
                    ui.add(
                        egui::DragValue::new(&mut draft.feather)
                            .range(0..=ProjectionShape::MAX_FEATHER)
                            .suffix(" px"),
                    )
                    .labelled_by(label.id);
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Mode"));
                    if ui
                        .selectable_label(!draft.keep_inside, tr("Hide outside"))
                        .clicked()
                    {
                        draft.keep_inside = false;
                    }
                    if ui
                        .selectable_label(draft.keep_inside, tr("Keep inside"))
                        .clicked()
                    {
                        draft.keep_inside = true;
                    }
                });
            });
            let nodes = draft.outline.contours.iter().map(Vec::len).sum::<usize>();
            ui.label(theme::muted(message(
                "{count} node(s) in {paths} path(s)",
                &[("count", &nodes), ("paths", &draft.outline.contours.len())],
            )));
        }
        section::gap(ui);

        let selected_nodes = selection.nodes();
        if !selected_nodes.is_empty() {
            let header = section::header(ui, "surface-nodes", tr("NODES"), true, None);
            if header.open {
                if selected_nodes.len() == 1 {
                    let node_ref = selected_nodes[0];
                    let locked = draft.locked;
                    if let Some(node) = draft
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
                            let (rx, ry) = field::pair_i32(ui, "X", &mut px, "Y", &mut py);
                            if rx.changed() || ry.changed() {
                                node.position = [
                                    (f64::from(px) * units).round() as i32,
                                    (f64::from(py) * units).round() as i32,
                                ];
                            }
                            let mut ix = (node.incoming[0] as f64 / units).round() as i32;
                            let mut iy = (node.incoming[1] as f64 / units).round() as i32;
                            let (rx, ry) =
                                field::pair_i32(ui, tr("In X"), &mut ix, tr("In Y"), &mut iy);
                            if rx.changed() || ry.changed() {
                                node.incoming = [
                                    (f64::from(ix) * units).round() as i32,
                                    (f64::from(iy) * units).round() as i32,
                                ];
                            }
                            let mut ox = (node.outgoing[0] as f64 / units).round() as i32;
                            let mut oy = (node.outgoing[1] as f64 / units).round() as i32;
                            let (rx, ry) =
                                field::pair_i32(ui, tr("Out X"), &mut ox, tr("Out Y"), &mut oy);
                            if rx.changed() || ry.changed() {
                                node.outgoing = [
                                    (f64::from(ox) * units).round() as i32,
                                    (f64::from(oy) * units).round() as i32,
                                ];
                            }
                            ui.checkbox(&mut node.smooth, tr("Smooth"));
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

        let changed = self.original.as_ref() != Some(&*draft);
        if changed {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ctx.can_edit, egui::Button::new(tr("Apply")))
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Shape(
                        ShapeEdit::Save {
                            output: None,
                            shape: draft.clone(),
                        },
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

        let links = project
            .layers
            .iter()
            .flat_map(|layer| &layer.cues)
            .filter(|cue| cue.surface_id.as_deref() == Some(draft.id.as_str()))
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
        if self.confirm_delete {
            ui.label(message(
                "Delete this shape? {count} cue(s) will return to the full stage.",
                &[("count", &links)],
            ));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete")))
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Shape(
                        ShapeEdit::Delete {
                            output: None,
                            id: draft.id.clone(),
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
            let header = section::header(ui, "surface-advanced", tr("ADVANCED"), false, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("ID")));
                    ui.add(egui::Label::new(theme::mono(draft.id.clone())).truncate());
                });
            }
        }
    }
}
