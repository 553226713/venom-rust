mod editing;
mod framing;
mod geometry;
mod tool;
mod toolbar;
mod tree;
use tool::Tool;
mod camera;
mod coverage;
mod drag_target;
mod interaction;
mod models;
mod navigation;
mod pick;
mod pointer;
mod polygon;
pub(crate) use pointer::drag_position;
mod projector_gizmo;
mod projectors;
mod readback;
mod stage_controls;
mod survey;
#[cfg(test)]
mod tests;
mod transform;
mod viewport;

use crate::stage_preview::StagePreviewRenderer;
use survey::Survey;
use venom::producer::{PreviewFrame, ScreenEdit};

pub fn model_object(asset: &venom::model::ProjectAsset) -> Option<SceneObject> {
    let asset_id = asset.id.clone();
    let shape = match asset.content.extension()? {
        "obj" => Primitive::Obj { asset_id },
        "glb" => Primitive::Glb { asset_id },
        _ => return None,
    };
    Some(SceneObject::new(shape, asset.name.clone()))
}

use crate::gpu_scene;
use crate::{stage_action::StageAction, theme};
use camera::Camera;
use eframe::egui::{self, Color32, Rect, Stroke, Ui, pos2, vec2};
use glam::{Vec3, vec3};
use models::Models;
use venom::{
    localization::tr,
    model::{Primitive, SceneObject},
    producer::SceneEdit,
};

type ViewKey = (glam::Mat4, Vec<SceneObject>, Option<usize>, [u32; 2]);
#[derive(Default)]
pub struct SceneView {
    tool: Tool,
    framing: framing::Framing,
    geometry: geometry::Geometry,
    pub(crate) shapes: crate::shape_editor::ShapeEditor,
    placement: crate::stage_placement::StagePlacement,
    models: Models,
    checker: bool,
    camera: Camera,
    fit: bool,
    focus: bool,
    has_mesh: bool,
    viewport: Option<viewport::Viewport>,
    gpu_scene: gpu_scene::Scene,
    pending_pick: Option<pick::Pick>,
    gpu_error: Option<String>,
    last: Option<ViewKey>,
    hide_content: bool,
    survey: Option<Survey>,
    hide_projectors: bool,
    drag: Option<transform::Transform>,
    bounds: Option<Rect>,
    keyboard: bool,
    projector_labels: Vec<(usize, Rect)>,
    aim_handle: Option<projector_gizmo::AimHandle>,
    zoom_handle: Option<projector_gizmo::ZoomHandle>,
    projector_drag: Option<projector_gizmo::ProjectorDrag>,
    coverage: Option<coverage::CoverageDrag>,
    /// A modal dialog owns the screen; hide the floating toolbar so it does
    /// not peek over the dialog.
    dialog_open: bool,
}

impl SceneView {
    pub fn finish_tool(&mut self) {
        self.last = None;
        self.tool = Tool::Select;
        self.shapes.suspend();
        self.shapes.clear_nodes();
        self.geometry = Default::default();
        self.placement = Default::default();
        self.framing = Default::default();
        self.pending_pick = None;
        self.drag = None;
        self.projector_drag = None;
        self.coverage = None;
        self.survey = None;
    }
    pub fn set_dialog_open(&mut self, open: bool) {
        self.dialog_open = open;
    }
    pub fn projector(&mut self, id: String) {
        self.finish_tool();
        self.tool = Tool::Lens(id);
    }
    pub fn masks(&mut self, id: String) {
        self.finish_tool();
        self.tool = Tool::Masks(id);
    }
    pub fn wants_inspector(&self) -> bool {
        matches!(
            self.tool,
            Tool::Geometry(_) | Tool::Masks(_) | Tool::Surfaces
        )
    }
    pub fn edit_masks(&mut self, output: String, mask: Option<String>) {
        self.masks(output.clone());
        self.shapes.set_output(Some(output));
        if let Some(mask) = mask {
            self.shapes.select_shape(mask);
        } else {
            self.shapes.clear_selection();
        }
    }
    pub fn draw_mask(&mut self, output: String, mask: Option<String>) {
        let append_hole = mask.is_some();
        self.edit_masks(output, mask);
        self.shapes.start_pen(append_hole);
    }
    /// Selects a calibration point from the inspector and opens geometry
    /// adjustment so the same handle is highlighted on the stage.
    pub fn select_point(
        &mut self,
        output: &str,
        handle: crate::calibration_handle::CalibrationHandle,
    ) {
        if !matches!(&self.tool, Tool::Geometry(id) if id == output) {
            self.finish_tool();
            self.tool = Tool::Geometry(output.to_owned());
        }
        self.geometry.select(output, Some(handle));
    }
    pub fn selected_point(&self, id: &str) -> Option<crate::calibration_handle::CalibrationHandle> {
        self.geometry.selected_point(id)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        document: &venom::producer::Document,
        selected: Option<&str>,
        selected_output: Option<&str>,
        selected_surface: Option<&str>,
        selected_stage: bool,
        editable: bool,
        preview: (&mut StagePreviewRenderer, Vec<PreviewFrame<'_>>),
        routing: &crate::layout_routing::LayoutRouting,
        selected_cue: Option<&str>,
        expanded: bool,
    ) -> Option<StageAction> {
        let available = ui.available_rect_before_wrap();
        let width = (available.width() * 0.2)
            .clamp(135., 210.)
            .min(available.width() * 0.36);
        let (tree_rect, scene_rect) = available.split_left_right_at_x(available.left() + width);
        ui.allocate_rect(available, egui::Sense::hover());
        let mut tree = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("tree")
                .max_rect(tree_rect.shrink2(vec2(4., 0.))),
        );
        let mut action = self.tree(
            &mut tree,
            document.project(),
            &preview.1,
            tree::TreeContext {
                object: selected,
                output: selected_output,
                cue: selected_cue,
                surface: selected_surface,
                expanded,
                selected_stage,
            },
        );
        ui.painter().vline(
            tree_rect.right(),
            tree_rect.y_range(),
            egui::Stroke::new(1., theme::BORDER),
        );
        let mut scene_rect = scene_rect;
        scene_rect.min.x += 6.;
        let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt("scene").max_rect(scene_rect));
        let dropping = editable
            && egui::DragAndDrop::has_payload_of_type::<crate::media_library::MediaDrag>(ui.ctx())
            && ui.rect_contains_pointer(scene_rect);
        if self.tool == Tool::Placement
            && !dropping
            && action.is_none()
            && !preview.1.iter().any(|f| Some(f.cue_id) == selected_cue)
        {
            self.finish_tool();
        }
        if self.tool == Tool::Select && self.survey.is_none() && dropping {
            self.tool = Tool::Placement;
        }
        if ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !ui.max_rect().contains(p))
        }) {
            self.keyboard = false;
        }

        let objects = &document.project().scene_objects;
        let outputs = &document.project().stage.outputs;
        let current = outputs.iter().find(|o| {
            Some(o.id.as_str()) == selected_output
                && o.projector.as_ref().is_some_and(|p| p.enabled)
        });
        self.has_mesh = objects.iter().any(|o| o.shape.asset_id().is_some());
        if !self.has_mesh {
            self.checker = false;
        }
        if self.models.refresh(document, ui.ctx(), &mut self.gpu_scene) {
            self.last = None;
            self.fit = true;
        }
        if !editable || current.map(|o| &o.id) != self.survey.as_ref().map(|s| &s.id) {
            self.survey = None;
        }
        let empty = objects.is_empty() && outputs.is_empty();
        if self
            .tool
            .output()
            .is_some_and(|id| !outputs.iter().any(|o| o.id == id))
        {
            self.finish_tool();
        }
        if self.survey.is_none()
            && self.tool == Tool::Select
            && empty
            && (selected_output.is_none() || ui.available_width() >= 400.)
        {
            ui.add_space((ui.available_height() * 0.22).max(0.));
            ui.vertical_centered(|ui| {
                ui.heading(tr("Create your stage"));
                let help =
                    "Add a model from the stage tree, then set its dimensions in the inspector.";
                ui.label(theme::muted(tr(help)));
                ui.add_space(12.);
                ui.add_enabled_ui(editable, |ui| {
                    ui.menu_button(tr("Add model"), |ui| {
                        if let Some(edit) = tree::scene_menu(ui, document.project()) {
                            action = Some(edit);
                        }
                    })
                });
            });
            if preview.1.is_empty() {
                self.fit = true;
                return action;
            }
        }
        if self.models.pending() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Preparing 3D model…"));
            });
        }
        let mut retry = false;
        for error in self.models.errors() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(theme::WARNING, tr("Cannot load 3D model"));
                ui.label(error);
                retry |= ui.button(tr("Retry")).clicked();
            });
        }
        if retry {
            self.models.retry();
            ui.ctx().request_repaint();
        }
        if let (Some(survey), Some(o)) = (&mut self.survey, current) {
            let (finish, edit) = survey.draw(ui, o, routing);
            if finish {
                self.finish_tool();
            }
            action = edit;
        }
        let output = self
            .tool
            .output()
            .and_then(|id| outputs.iter().find(|o| o.id == id));
        let mut toolbar_action = None;
        ui.vertical(|ui| {
            let focus = if std::mem::take(&mut self.focus) {
                objects
                    .iter()
                    .find(|o| o.visible && Some(o.id.as_str()) == selected)
            } else {
                None
            };
            let size = ui.available_size().max(vec2(1., 1.));
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            let (floating, toolbar_rect) = self.floating_toolbar(
                ui,
                rect,
                document,
                outputs,
                selected_output,
                selected_cue,
                editable,
            );
            toolbar_action = floating;
            let over_toolbar = toolbar_rect.is_some_and(|rect| {
                ui.ctx()
                    .pointer_interact_pos()
                    .is_some_and(|pos| rect.contains(pos))
            });

            if self.tool != Tool::Select && !matches!(self.tool, Tool::PlaceProjector(_)) {
                let edit = self
                    .edit(
                        ui,
                        &response,
                        document,
                        output,
                        selected_cue,
                        editable,
                        preview,
                    )
                    .or(action.take());
                action = toolbar_action.take().or(edit);
                return;
            }
            let nav = if self.survey.is_some() && rect.width() < 350. {
                None
            } else {
                navigation::Navigation::new(ui, rect)
            };
            if let Some(o) = focus {
                self.camera
                    .fit(std::slice::from_ref(o), &self.models, size.x / size.y);
            } else if self.viewport.is_none() || self.fit {
                self.camera.fit(objects, &self.models, size.x / size.y);
                if !self.hide_projectors && self.survey.is_none() {
                    for p in outputs
                        .iter()
                        .filter_map(|o| o.projector.as_ref())
                        .filter(|p| p.enabled)
                    {
                        let v = self.camera.orientation().conjugate()
                            * (p.position - self.camera.target);
                        self.camera.distance = self
                            .camera
                            .distance
                            .max(v.z.max(0.) + 3. * v.y.abs().max(v.x.abs() * size.y / size.x));
                    }
                }
                self.fit = false;
            }
            if self.drag.is_none() && self.projector_drag.is_none() && !over_toolbar {
                if let Some(nav) = &nav {
                    nav.navigate(&mut self.camera);
                }
                if !nav.as_ref().is_some_and(|n| n.active()) {
                    self.camera.navigate(ui, &response);
                }
            }
            let mut scene = std::borrow::Cow::Borrowed(objects.as_slice());
            let mut devices = std::borrow::Cow::Borrowed(outputs.as_slice());
            if !editable
                || self.survey.is_some()
                || self
                    .drag
                    .as_ref()
                    .is_some_and(|d| !d.matches(selected, selected_output))
            {
                self.drag = None;
                self.projector_drag = None;
            }
            if let Some(drag) = &self.drag {
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.drag = None;
                } else if let Some(pos) =
                    drag_position(&response).or_else(|| ui.input(|i| i.pointer.latest_pos()))
                {
                    let delta = pos - drag.origin;
                    let edit = drag.edit(delta);
                    if response.drag_stopped_by(egui::PointerButton::Primary) {
                        action = Some(edit);
                        self.drag = None;
                    } else if response.dragged_by(egui::PointerButton::Primary) {
                        transform::Transform::preview(edit, &mut scene, &mut devices);
                    } else {
                        self.drag = None;
                    }
                }
            }
            if let Some(drag) = self.projector_drag.take() {
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    // Dropped below.
                } else if let Some(pos) =
                    drag_position(&response).or_else(|| ui.input(|i| i.pointer.latest_pos()))
                {
                    if response.drag_stopped_by(egui::PointerButton::Primary) {
                        if let Some(edit) = drag.edit(pos) {
                            action = Some(edit);
                        }
                    } else if response.dragged_by(egui::PointerButton::Primary) {
                        drag.preview(pos, &mut scene, &mut devices);
                        self.projector_drag = Some(drag);
                    }
                }
            }
            let objects = scene.as_ref();
            let outputs = devices.as_ref();
            let index = objects.iter().position(|o| Some(o.id.as_str()) == selected);
            self.paint(ui, rect, objects, index);
            if !self.hide_content
                && !self.checker
                && (!preview.1.is_empty()
                    || outputs.iter().any(|output| {
                        output.visible
                            && output.projector.as_ref().is_some_and(|p| p.enabled)
                            && output.test_pattern.is_some()
                    }))
                && self.gpu_error.is_none()
                && let Some(viewport) = &self.viewport
            {
                let stage = &document.project().stage;
                preview.0.prepare_outputs(ui.ctx(), document, None);
                preview.0.draw_scene(
                    &ui.painter_at(rect),
                    rect,
                    &preview.1,
                    [stage.width.get() as usize, stage.height.get() as usize],
                    viewport.surface.uv.clone(),
                    viewport.surface.world.clone(),
                    outputs,
                );
            }
            self.projector_labels.clear();
            self.aim_handle = None;
            self.zoom_handle = None;
            if !self.hide_projectors || self.survey.is_some() {
                self.draw_projectors(ui, rect, objects, outputs, selected_output);
            }
            if let Some(drag) = &self.coverage {
                coverage::draw_overlay(ui, rect, objects, outputs, drag, self.camera);
            }
            let aligning = if let (Some(s), Some(o)) = (&mut self.survey, current) {
                s.overlay(ui, &response, self.camera, o)
            } else {
                false
            };
            if !aligning
                && action.is_none()
                && !nav.as_ref().is_some_and(|n| n.active())
                && !over_toolbar
            {
                action = self.interact(
                    ui,
                    &response,
                    objects,
                    outputs,
                    selected,
                    selected_output,
                    editable,
                );
            }
            if let Some(nav) = nav {
                nav.paint(ui, self.camera);
            }
        });
        if matches!(
            action,
            Some(
                StageAction::Projector(_)
                    | StageAction::SelectScene(Some(_))
                    | StageAction::Scene(SceneEdit::Add(_))
                    | StageAction::Screen(_)
            )
        ) {
            self.keyboard = true;
        }
        if matches!(action, Some(StageAction::Scene(SceneEdit::Add(_)))) {
            self.fit = true;
        }
        toolbar_action.or(action)
    }

    fn paint(&mut self, ui: &Ui, rect: Rect, objects: &[SceneObject], selected: Option<usize>) {
        self.paint_from(
            ui,
            rect,
            objects,
            selected,
            self.camera.matrix(rect.aspect_ratio()),
            rect,
        );
    }
    fn paint_from(
        &mut self,
        ui: &Ui,
        rect: Rect,
        objects: &[SceneObject],
        selected: Option<usize>,
        matrix: glam::Mat4,
        clip: Rect,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3, Color32::from_rgb(15, 21, 30));

        let unfold = matches!(self.tool, Tool::Placement | Tool::Surfaces);
        if matches!(self.tool, Tool::Select | Tool::PlaceProjector(_)) {
            let project = |p: Vec3| {
                let q = matrix * p.extend(1.);
                (q.z >= 0. && q.w > 0.).then(|| {
                    rect.center() + vec2(q.x * rect.width(), -q.y * rect.height()) * (0.5 / q.w)
                })
            };
            let step = 10_f32.powf((self.camera.distance / 6.).log10().floor());
            let center = (self.camera.target / step).round() * step * vec3(1., 0., 1.);
            for i in -30..=30 {
                let offset = i as f32 * step;
                for (axis, other) in [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X)] {
                    let from = center + other * offset;
                    let end = axis * step * 30.;
                    let color = if i % 5 == 0 {
                        Color32::from_rgb(46, 63, 79)
                    } else {
                        Color32::from_rgb(29, 41, 54)
                    };
                    for j in -30..30 {
                        if let (Some(a), Some(b)) = (
                            project(from + end * (j as f32 / 30.)),
                            project(from + end * ((j + 1) as f32 / 30.)),
                        ) {
                            painter.line_segment([a, b], Stroke::new(1., color));
                        }
                    }
                }
            }
            // Reserve at most 256 MiB for the editor's six attachments, including
            // the world-position target used to reproject projector light.
        }
        let physical = rect.size() * ui.ctx().pixels_per_point();
        let scale = (256.0 * 1024. * 1024. / (44. * physical.x * physical.y))
            .sqrt()
            .min(1.);
        let scale = scale.min(8192. / physical.x.max(physical.y));
        let size = [physical.x, physical.y].map(|n| (n * scale).floor().max(1.) as u32);
        if self
            .viewport
            .as_ref()
            .is_none_or(|v| v.surface.size != size)
        {
            let Some((g, state)) = gpu_scene::state(ui.ctx()) else {
                return;
            };
            self.viewport = Some(viewport::Viewport::new(g, state, size));
            self.last = None;
        }
        let view = self.viewport.as_mut().unwrap();
        let changed = self
            .last
            .as_ref()
            .is_none_or(|(_, old, _, _)| old != objects);
        if changed {
            self.gpu_error = self
                .gpu_scene
                .update(&view.gpu, objects, |_| None, true)
                .err();
        }
        if changed
            || self
                .last
                .as_ref()
                .is_none_or(|(camera, _, id, s)| *camera != matrix || *id != selected || *s != size)
        {
            self.pending_pick = None;
            self.bounds = None;
            if self.gpu_error.is_none() {
                view.draw(&self.gpu_scene, matrix, selected, self.checker, unfold);
            }
            if !changed && let Some((camera, _, id, s)) = &mut self.last {
                *camera = matrix;
                *id = selected;
                *s = size;
            } else {
                self.last = Some((matrix, objects.to_vec(), selected, size));
            }
        }
        if let Some(error) = &self.gpu_error {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                error,
                egui::FontId::proportional(14.),
                theme::WARNING,
            );
            return;
        }
        view.update_bounds(ui.ctx(), &mut self.bounds);
        painter.with_clip_rect(clip).image(
            view.id,
            rect,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
    }
}
