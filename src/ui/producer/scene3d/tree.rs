use super::stage_controls::{asset_edit, primitive_edit};
use super::{PreviewFrame, SceneView, StageAction, Tool};
use crate::{
    shape_editor::{Preset, ShapeEditor},
    theme,
};
use eframe::egui::{self, Align, Color32, Layout, Sense, Stroke, Ui, vec2};
use venom::{
    localization::tr,
    model::{Primitive, Project},
    producer::{SceneEdit, ScreenEdit, ShapeEdit, VisibilityEdit, VisibilityTarget},
};

pub(super) struct TreeContext<'a> {
    pub object: Option<&'a str>,
    pub output: Option<&'a str>,
    pub cue: Option<&'a str>,
    pub surface: Option<&'a str>,
    pub expanded: bool,
    pub selected_stage: bool,
}

struct NodeRow {
    response: egui::Response,
    arrow: Option<egui::Response>,
    text: egui::Response,
    eye: Option<egui::Response>,
}

impl SceneView {
    pub(super) fn tree(
        &mut self,
        ui: &mut Ui,
        project: &Project,
        frames: &[PreviewFrame<'_>],
        context: TreeContext<'_>,
    ) -> Option<StageAction> {
        let TreeContext {
            object,
            output,
            cue,
            surface: surface_id,
            expanded,
            selected_stage,
        } = context;
        let outputs_visible = project.stage.outputs.iter().all(|o| o.visible);
        let objects_visible = project.scene_objects.iter().all(|o| o.visible);
        let surfaces_visible = project.stage.surfaces.iter().all(|s| s.visible);
        let stage_visible = outputs_visible && objects_visible && surfaces_visible;
        let stage_empty = project.stage.outputs.is_empty()
            && project.scene_objects.is_empty()
            && project.stage.surfaces.is_empty();
        let mut action = None;

        egui::ScrollArea::vertical()
            .id_salt("scene-tree")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                let mut stage_state =
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        ui.make_persistent_id("stage-root"),
                        true,
                    );
                let stage = node_row(
                    ui,
                    Some(stage_state.is_open()),
                    egui::RichText::new(tr("Stage")).size(14.0).strong(),
                    Some(selected_stage),
                    None,
                    Some(stage_visible),
                    !stage_empty,
                );
                if stage.arrow.is_some_and(|arrow| arrow.clicked()) {
                    stage_state.toggle(ui);
                }
                if stage.text.clicked() {
                    self.finish_tool();
                    action = Some(StageAction::SelectScene(None));
                }
                stage.text.context_menu(|ui| {
                    stage_menu(ui, project, self, object, expanded, &mut action);
                });
                if !stage_empty && stage.eye.is_some_and(|eye| eye.clicked()) {
                    action = Some(StageAction::Visibility(VisibilityEdit {
                        target: VisibilityTarget::Everything,
                        visible: !stage_visible,
                    }));
                }
                stage_state.show_body_indented(&stage.response, ui, |ui| {
                    section_gap(ui);
                    let mut outputs_state =
                        egui::collapsing_header::CollapsingState::load_with_default_open(
                            ui.ctx(),
                            ui.make_persistent_id("stage-projectors"),
                            true,
                        );
                    let count = project.stage.outputs.len();
                    let row = node_row(
                        ui,
                        Some(outputs_state.is_open()),
                        egui::RichText::new(tr("Projectors")).size(13.0),
                        None,
                        Some(count),
                        Some(outputs_visible),
                        count > 0,
                    );
                    if row.arrow.is_some_and(|arrow| arrow.clicked()) {
                        outputs_state.toggle(ui);
                    }
                    row.text.context_menu(|ui| {
                        add_projector(ui, project, self, &mut action);
                    });
                    if count > 0 && row.eye.is_some_and(|eye| eye.clicked()) {
                        action = Some(StageAction::Visibility(VisibilityEdit {
                            target: VisibilityTarget::Outputs,
                            visible: !outputs_visible,
                        }));
                    }
                    let selected_mask = self.shapes.selected_id().map(str::to_owned);
                    outputs_state.show_body_indented(&row.response, ui, |ui| {
                        for o in &project.stage.outputs {
                            let name = o.display_name();
                            let mask_count = o.masks.len();
                            let mut masks_state =
                                egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ui.ctx(),
                                    ui.make_persistent_id(("output-masks", &o.id)),
                                    true,
                                );
                            let row = node_row(
                                ui,
                                (mask_count > 0).then(|| masks_state.is_open()),
                                egui::RichText::new(name),
                                Some(output == Some(&o.id)),
                                (mask_count > 0).then_some(mask_count),
                                Some(o.visible),
                                true,
                            );
                            if row.arrow.is_some_and(|arrow| arrow.clicked()) {
                                masks_state.toggle(ui);
                            }
                            if row.text.clicked() {
                                self.finish_tool();
                                if self.hide_projectors {
                                    self.hide_projectors = false;
                                    self.fit = true;
                                }
                                action = Some(StageAction::Projector(o.id.clone()));
                            }
                            row.text.context_menu(|ui| {
                                ui.menu_button(tr("Add mask"), |ui| {
                                    for preset in Preset::ALL {
                                        if ui.button(preset.label()).clicked() {
                                            action = Some(StageAction::Shape(ShapeEdit::Save {
                                                output: Some(o.id.clone()),
                                                shape: ShapeEditor::new_mask(o, preset),
                                            }));
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    if ui.button(tr("Custom mask…")).clicked() {
                                        action = Some(StageAction::DrawMask {
                                            output: o.id.clone(),
                                            mask: None,
                                        });
                                        ui.close();
                                    }
                                });
                                ui.separator();
                                if ui
                                    .button(tr(if o.visible { "Hide" } else { "Show" }))
                                    .clicked()
                                {
                                    action = Some(StageAction::Visibility(VisibilityEdit {
                                        target: VisibilityTarget::Output(o.id.clone()),
                                        visible: !o.visible,
                                    }));
                                    ui.close();
                                }
                                if ui.button(tr("Duplicate projector")).clicked() {
                                    action = Some(StageAction::Screen(Box::new(
                                        ScreenEdit::Duplicate(o.id.clone()),
                                    )));
                                    ui.close();
                                }
                                if ui.button(tr("Delete projector")).clicked() {
                                    action = Some(StageAction::DeleteProjector(o.id.clone()));
                                    ui.close();
                                }
                            });
                            if row.eye.is_some_and(|eye| eye.clicked()) {
                                action = Some(StageAction::Visibility(VisibilityEdit {
                                    target: VisibilityTarget::Output(o.id.clone()),
                                    visible: !o.visible,
                                }));
                            }
                            masks_state.show_body_indented(&row.response, ui, |ui| {
                                for mask in &o.masks {
                                    let selected =
                                        selected_mask.as_deref() == Some(mask.id.as_str());
                                    let mask_row = node_row(
                                        ui,
                                        None,
                                        egui::RichText::new(&mask.name),
                                        Some(selected),
                                        None,
                                        Some(mask.visible),
                                        true,
                                    );
                                    if mask_row.text.clicked() {
                                        action = Some(StageAction::Masks {
                                            output: o.id.clone(),
                                            mask: Some(mask.id.clone()),
                                        });
                                    }
                                    mask_row.text.context_menu(|ui| {
                                        if ui
                                            .add_enabled(
                                                !mask.locked,
                                                egui::Button::new(tr("Draw hole…")),
                                            )
                                            .clicked()
                                        {
                                            action = Some(StageAction::DrawMask {
                                                output: o.id.clone(),
                                                mask: Some(mask.id.clone()),
                                            });
                                            ui.close();
                                        }
                                        ui.separator();
                                        if ui
                                            .button(tr(if mask.visible { "Hide" } else { "Show" }))
                                            .clicked()
                                        {
                                            let mut next = mask.clone();
                                            next.visible = !mask.visible;
                                            action = Some(StageAction::Shape(ShapeEdit::Save {
                                                output: Some(o.id.clone()),
                                                shape: next,
                                            }));
                                            ui.close();
                                        }
                                        if ui.button(tr("Delete mask")).clicked() {
                                            action = Some(StageAction::Shape(ShapeEdit::Delete {
                                                output: Some(o.id.clone()),
                                                id: mask.id.clone(),
                                            }));
                                            ui.close();
                                        }
                                    });
                                    if mask_row.eye.is_some_and(|eye| eye.clicked()) {
                                        let mut next = mask.clone();
                                        next.visible = !mask.visible;
                                        action = Some(StageAction::Shape(ShapeEdit::Save {
                                            output: Some(o.id.clone()),
                                            shape: next,
                                        }));
                                    }
                                }
                            });
                        }
                    });

                    section_gap(ui);
                    let mut objects_state =
                        egui::collapsing_header::CollapsingState::load_with_default_open(
                            ui.ctx(),
                            ui.make_persistent_id("stage-objects"),
                            true,
                        );
                    let count = project.scene_objects.len();
                    let row = node_row(
                        ui,
                        Some(objects_state.is_open()),
                        egui::RichText::new(tr("Scene objects")).size(13.0),
                        None,
                        Some(count),
                        Some(objects_visible),
                        count > 0,
                    );
                    if row.arrow.is_some_and(|arrow| arrow.clicked()) {
                        objects_state.toggle(ui);
                    }
                    row.text.context_menu(|ui| {
                        add_scene_object(ui, project, &mut action);
                    });
                    if count > 0 && row.eye.is_some_and(|eye| eye.clicked()) {
                        action = Some(StageAction::Visibility(VisibilityEdit {
                            target: VisibilityTarget::Objects,
                            visible: !objects_visible,
                        }));
                    }
                    objects_state.show_body_indented(&row.response, ui, |ui| {
                        for o in &project.scene_objects {
                            let mut label = egui::RichText::new(&o.name);
                            if !o.visible {
                                label = label.weak();
                            }
                            let row = node_row(
                                ui,
                                None,
                                label,
                                Some(object == Some(&o.id)),
                                None,
                                Some(o.visible),
                                true,
                            );
                            if row.text.clicked() {
                                self.finish_tool();
                                action = Some(StageAction::SelectScene(Some(o.id.clone())));
                            }
                            row.text.context_menu(|ui| {
                                if ui
                                    .button(tr(if o.visible { "Hide" } else { "Show" }))
                                    .clicked()
                                {
                                    action = Some(StageAction::Visibility(VisibilityEdit {
                                        target: VisibilityTarget::Object(o.id.clone()),
                                        visible: !o.visible,
                                    }));
                                    ui.close();
                                }
                                if ui.button(tr("Delete scene object")).clicked() {
                                    action =
                                        Some(StageAction::Scene(SceneEdit::Delete(o.id.clone())));
                                    ui.close();
                                }
                            });
                            if row.eye.is_some_and(|eye| eye.clicked()) {
                                action = Some(StageAction::Visibility(VisibilityEdit {
                                    target: VisibilityTarget::Object(o.id.clone()),
                                    visible: !o.visible,
                                }));
                            }
                        }
                    });

                    section_gap(ui);
                    let mut surfaces_state =
                        egui::collapsing_header::CollapsingState::load_with_default_open(
                            ui.ctx(),
                            ui.make_persistent_id("stage-surfaces"),
                            true,
                        );
                    let count = project.stage.surfaces.len();
                    let row = node_row(
                        ui,
                        Some(surfaces_state.is_open()),
                        egui::RichText::new(tr("Projection surfaces")).size(13.0),
                        None,
                        Some(count),
                        Some(surfaces_visible),
                        count > 0,
                    );
                    if row.arrow.is_some_and(|arrow| arrow.clicked()) {
                        surfaces_state.toggle(ui);
                    }
                    row.text.context_menu(|ui| {
                        add_projection_surface(ui, project, &mut action);
                    });
                    if count > 0 && row.eye.is_some_and(|eye| eye.clicked()) {
                        action = Some(StageAction::Visibility(VisibilityEdit {
                            target: VisibilityTarget::Surfaces,
                            visible: !surfaces_visible,
                        }));
                    }
                    surfaces_state.show_body_indented(&row.response, ui, |ui| {
                        for shape in &project.stage.surfaces {
                            let mut label = egui::RichText::new(&shape.name);
                            if !shape.visible {
                                label = label.weak();
                            }
                            let row = node_row(
                                ui,
                                None,
                                label,
                                Some(surface_id == Some(&shape.id)),
                                None,
                                Some(shape.visible),
                                true,
                            );
                            if row.text.clicked() {
                                self.select_surface(shape.id.clone());
                                action = Some(StageAction::Surface(shape.id.clone()));
                            }
                            row.text.context_menu(|ui| {
                                if ui
                                    .button(tr(if shape.visible { "Hide" } else { "Show" }))
                                    .clicked()
                                {
                                    action = Some(StageAction::Visibility(VisibilityEdit {
                                        target: VisibilityTarget::Surface(shape.id.clone()),
                                        visible: !shape.visible,
                                    }));
                                    ui.close();
                                }
                                if ui.button(tr("Edit projection surface")).clicked() {
                                    self.select_surface(shape.id.clone());
                                    action = Some(StageAction::Surface(shape.id.clone()));
                                    ui.close();
                                }
                                if ui.button(tr("Delete projection surface")).clicked() {
                                    action = Some(StageAction::Shape(ShapeEdit::Delete {
                                        output: None,
                                        id: shape.id.clone(),
                                    }));
                                    ui.close();
                                }
                            });
                            if row.eye.is_some_and(|eye| eye.clicked()) {
                                action = Some(StageAction::Visibility(VisibilityEdit {
                                    target: VisibilityTarget::Surface(shape.id.clone()),
                                    visible: !shape.visible,
                                }));
                            }
                        }
                    });
                });

                if !frames.is_empty() {
                    section_gap(ui);
                    let mut cues_state =
                        egui::collapsing_header::CollapsingState::load_with_default_open(
                            ui.ctx(),
                            ui.make_persistent_id("stage-cues"),
                            true,
                        );
                    let row = node_row(
                        ui,
                        Some(cues_state.is_open()),
                        egui::RichText::new(tr("Active cues")).size(13.0),
                        None,
                        None,
                        Some(!self.hide_content),
                        true,
                    );
                    if row.arrow.is_some_and(|arrow| arrow.clicked()) {
                        cues_state.toggle(ui);
                    }
                    if row.eye.is_some_and(|eye| eye.clicked()) {
                        self.hide_content = !self.hide_content;
                    }
                    cues_state.show_body_indented(&row.response, ui, |ui| {
                        for f in frames.iter().rev() {
                            let row = node_row(
                                ui,
                                None,
                                egui::RichText::new(f.name),
                                Some(cue == Some(f.cue_id)),
                                None,
                                None,
                                false,
                            );
                            if row.text.clicked() {
                                self.finish_tool();
                                self.tool = Tool::Placement;
                                action = Some(StageAction::Select(Some(f.cue_id.to_owned())));
                            }
                        }
                    });
                }
            });
        action
    }

    fn select_surface(&mut self, id: String) {
        self.open_surfaces();
        self.shapes.select_shape(id);
    }
}

fn section_gap(ui: &mut Ui) {
    ui.add_space(4.0);
}

fn node_row(
    ui: &mut Ui,
    open: Option<bool>,
    label: impl Into<egui::WidgetText>,
    selected: Option<bool>,
    count: Option<usize>,
    visible: Option<bool>,
    eye_enabled: bool,
) -> NodeRow {
    let row = ui.horizontal(|ui| {
        let arrow = open.map(|open| arrow_button(ui, open));
        let text = match selected {
            Some(selected) => ui.selectable_label(selected, label),
            None => ui.label(label),
        };
        if let Some(count) = count {
            ui.label(theme::mono(count.to_string()).size(11.0));
        }
        let eye = visible.map(|visible| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                eye_button(ui, visible, eye_enabled)
            })
            .inner
        });
        (arrow, text, eye)
    });
    NodeRow {
        response: row.response,
        arrow: row.inner.0,
        text: row.inner.1,
        eye: row.inner.2,
    }
}

fn arrow_button(ui: &mut Ui, open: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
    let center = rect.center();
    let points = if open {
        vec![
            center + vec2(-4.0, -2.0),
            center + vec2(4.0, -2.0),
            center + vec2(0.0, 3.0),
        ]
    } else {
        vec![
            center + vec2(-2.0, -4.0),
            center + vec2(3.0, 0.0),
            center + vec2(-2.0, 4.0),
        ]
    };
    let color = if response.hovered() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    response
}

fn eye_button(ui: &mut Ui, visible: bool, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let color = if !enabled {
        Color32::from_rgb(80, 88, 100)
    } else if response.hovered() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    let center = rect.center();
    let lens = vec![
        center + vec2(-7.0, 0.0),
        center + vec2(-3.5, -3.0),
        center + vec2(3.5, -3.0),
        center + vec2(7.0, 0.0),
        center + vec2(3.5, 3.0),
        center + vec2(-3.5, 3.0),
    ];
    let painter = ui.painter();
    painter.add(egui::Shape::closed_line(lens, Stroke::new(1.2, color)));
    if visible {
        painter.circle_filled(center, 2.2, color);
    } else {
        painter.line_segment(
            [center + vec2(-6.0, -6.0), center + vec2(6.0, 6.0)],
            Stroke::new(1.4, color),
        );
    }
    let hint = if !enabled {
        tr("Empty section")
    } else if visible {
        tr("Hide")
    } else {
        tr("Show")
    };
    response.on_hover_text(hint)
}

fn stage_menu(
    ui: &mut Ui,
    project: &Project,
    view: &mut SceneView,
    object: Option<&str>,
    expanded: bool,
    action: &mut Option<StageAction>,
) {
    add_scene_object(ui, project, action);
    add_projection_surface(ui, project, action);
    add_projector(ui, project, view, action);
    ui.separator();
    let mut show_projectors = !view.hide_projectors;
    if ui
        .checkbox(&mut show_projectors, tr("Show projectors"))
        .changed()
    {
        view.toggle_projectors();
    }
    let mut show_content = !view.hide_content;
    if ui.checkbox(&mut show_content, tr("Show content")).changed() {
        view.toggle_content();
    }
    if project
        .scene_objects
        .iter()
        .any(|o| o.shape.asset_id().is_some())
    {
        let mut uv_grid = view.checker;
        if ui.checkbox(&mut uv_grid, tr("UV grid")).changed() {
            view.toggle_uv_grid();
        }
    }
    ui.separator();
    if ui.button(tr("Stage setup")).clicked() {
        *action = Some(StageAction::SelectScene(None));
        ui.close();
    }
    let label = if expanded {
        tr("Restore layout")
    } else {
        tr("Expand stage")
    };
    if ui.button(label).clicked() {
        *action = Some(StageAction::ToggleExpanded);
        ui.close();
    }
    if ui.button(tr("Fit")).clicked() {
        view.fit_scene();
        ui.close();
    }
    if object.is_some() && ui.button(tr("Frame selected")).clicked() {
        view.frame_selected();
        ui.close();
    }
}

fn add_scene_object(ui: &mut Ui, project: &Project, action: &mut Option<StageAction>) {
    ui.menu_button(tr("Add scene object"), |ui| {
        if let Some(edit) = scene_menu(ui, project) {
            *action = Some(edit);
        }
    });
}

fn add_projection_surface(ui: &mut Ui, project: &Project, action: &mut Option<StageAction>) {
    if ui.button(tr("Add projection surface")).clicked() {
        *action = Some(add_surface(project));
        ui.close();
    }
}

fn add_projector(
    ui: &mut Ui,
    project: &Project,
    view: &mut SceneView,
    action: &mut Option<StageAction>,
) {
    if ui.button(tr("Add projector")).clicked() {
        if let Some(edit) = view.add_projector(project) {
            *action = Some(StageAction::Screen(Box::new(edit)));
        }
        ui.close();
    }
}

pub(super) fn scene_menu(ui: &mut Ui, project: &Project) -> Option<StageAction> {
    let mut action = None;
    for template in [1usize, 0, 2, 3] {
        let shape = &Primitive::TEMPLATES[template];
        if ui.button(tr(shape.label())).clicked() {
            action = primitive_edit(project, template).map(StageAction::Scene);
            ui.close();
        }
    }
    ui.separator();
    if ui.button(tr("Import GLB / OBJ…")).clicked() {
        action = Some(StageAction::ImportModel);
        ui.close();
    }
    ui.separator();
    for asset in project
        .assets
        .iter()
        .filter(|asset| asset.managed && matches!(asset.content.extension(), Some("glb" | "obj")))
    {
        if ui.button(&asset.name).clicked() {
            action = asset_edit(project, &asset.id).map(StageAction::Scene);
            ui.close();
        }
    }
    action
}

fn add_surface(project: &Project) -> StageAction {
    StageAction::Shape(ShapeEdit::Save {
        output: None,
        shape: ShapeEditor::new_surface(&project.stage, &project.stage.surfaces),
    })
}
