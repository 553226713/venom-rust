use eframe::egui::{self, Color32};
use std::time::Duration;
use venom::localization::tr;

use venom::{
    model::Project,
    playback::PlaybackSnapshot,
    producer::{CueDraft, Document},
};

use super::{
    selection::{NodeRef, SelectionTarget},
    stage_action::StageAction,
    stage_preview::StagePreviewRenderer,
    theme,
};

const OUTPUT_COLORS: [Color32; 4] = [
    Color32::from_rgb(113, 202, 185),
    theme::ACCENT,
    Color32::from_rgb(194, 162, 230),
    Color32::from_rgb(248, 167, 145),
];

pub fn output_color(index: usize) -> Color32 {
    OUTPUT_COLORS[index % OUTPUT_COLORS.len()]
}

#[derive(Default)]
pub struct StageView {
    pub(super) expanded: bool,
    preview_renderer: StagePreviewRenderer,
    routing: super::layout_routing::LayoutRouting,
    scene_view: super::scene3d::SceneView,

    pub(super) scene_selection: Option<String>,
    pub(super) selected_projector: Option<String>,
}

impl StageView {
    pub fn reset_media(&mut self) {
        self.expanded = false;
        self.preview_renderer.reset_media();
        self.scene_view = Default::default();
    }
    pub fn unsaved_routing(&self, project: &Project) -> bool {
        self.routing.unsaved(project)
    }

    pub fn prepare_binding_save(
        &mut self,
        project: &Project,
    ) -> std::io::Result<Option<super::binding_save::BindingSave>> {
        self.routing.prepare_save(project)
    }

    pub fn binding_saved(&mut self, save: super::binding_save::BindingSave) {
        self.routing.saved(save);
    }

    pub fn discard_routing(&mut self) {
        self.routing = Default::default();
    }

    pub fn routing(&self) -> &super::layout_routing::LayoutRouting {
        &self.routing
    }

    pub fn set_output_target(&mut self, id: String, target: Option<crate::output_routing::Target>) {
        self.routing.set_binding(id, target);
    }

    pub fn set_preview_output(&mut self, id: String) {
        self.scene_view.projector(id);
    }
    pub fn open_masks(&mut self, id: String) {
        self.scene_view.masks(id);
    }
    pub fn take_selection(&mut self) -> Option<SelectionTarget> {
        self.scene_view
            .shapes
            .take_selection_event()
            .map(SelectionTarget::Surface)
    }

    pub fn selected_point(&self, id: &str) -> Option<crate::calibration_handle::CalibrationHandle> {
        self.scene_view.selected_point(id)
    }
    pub fn selected_surface_nodes(&self) -> Vec<NodeRef> {
        self.scene_view.shapes.selected_nodes()
    }

    pub fn selected_surface_id(&self) -> Option<&str> {
        self.scene_view.shapes.selected_id()
    }

    pub fn clear_surface_nodes(&mut self) {
        self.scene_view.shapes.clear_nodes();
    }

    pub fn show_scene(&mut self) {
        self.scene_view.finish_tool();
    }
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        position: PlaybackSnapshot,
        draft: Option<(Vec<CueDraft<'_>>, u64)>,
        (solo, selected): (Option<&str>, Option<&str>),
        device_ui: (&mut super::preview_sound::PreviewSound, bool, bool),
    ) -> Option<StageAction> {
        let (audio, x11, editable) = device_ui;
        let frame = draft.as_ref().map_or(position.frame, |(_, frame)| *frame);
        let project = document.project();
        let stage = &project.stage;
        self.routing.update(project, x11);
        if x11 {
            ui.ctx().request_repaint_after(Duration::from_secs(2));
        }
        let mut settings = false;
        ui.horizontal_wrapped(|ui| {
            let compact = ui.available_width() < 565.;
            let mut options = |ui: &mut egui::Ui| {
                audio.button(ui);
                settings = ui
                    .add_enabled(
                        editable,
                        egui::Button::new(theme::mono(format!(
                            "{} × {} px",
                            stage.width, stage.height
                        ))),
                    )
                    .on_hover_text(tr("Stage setup"))
                    .clicked();
            };
            if compact {
                ui.menu_button(tr("Stage"), &mut options);
            } else {
                ui.label(theme::title(tr("Stage")));
                options(ui);
            }
            let label = if self.expanded {
                tr("Restore layout")
            } else {
                tr("Expand stage")
            };
            if ui
                .selectable_label(self.expanded, label)
                .on_hover_text(format!("{label}  F11"))
                .clicked()
            {
                self.expanded = !self.expanded;
            }
            self.scene_view
                .view_controls(ui, self.scene_selection.is_some());
            if ui.available_width() > 100. {
                ui.label(theme::mono(venom::localization::message(
                    "Frame {frame}",
                    &[("frame", &frame)],
                )));
            }
        });
        if settings {
            return Some(StageAction::OpenCanvasSettings);
        }
        let can_edit = editable
            && draft.is_none()
            && position.state != venom::playback::PlaybackState::Playing;
        let frames = self.preview_renderer.frames(
            document,
            frame,
            draft.as_ref().map_or(&[], |(cues, _)| cues.as_slice()),
            solo,
        );
        self.scene_view.draw(
            ui,
            document,
            self.scene_selection.as_deref(),
            self.selected_projector.as_deref(),
            can_edit,
            (&mut self.preview_renderer, frames),
            &self.routing,
            selected,
        )
    }
}
