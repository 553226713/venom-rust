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
use crate::dialog::BaseDialog;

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
    pub(super) selected_surface: Option<String>,
    pub(super) selected_stage: bool,
    pub(super) preview_open: bool,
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
    pub fn edit_masks(&mut self, output: String, mask: Option<String>) {
        self.scene_view.edit_masks(output, mask);
    }
    pub fn draw_mask(&mut self, output: String, mask: Option<String>) {
        self.scene_view.draw_mask(output, mask);
    }
    pub fn open_surfaces(&mut self) {
        self.scene_view.open_surfaces();
    }
    pub fn take_selection(&mut self) -> Option<SelectionTarget> {
        let event = self.scene_view.shapes.take_selection_event();
        if let Some(output) = self.scene_view.shapes.selected_output() {
            return event.map(|id| SelectionTarget::Mask {
                output: output.to_owned(),
                id,
            });
        }
        event.map(SelectionTarget::Surface)
    }
    pub fn editing_output_mask(&self) -> bool {
        self.scene_view.shapes.editing_output()
    }

    pub fn wants_inspector(&self) -> bool {
        self.scene_view.wants_inspector()
    }

    pub fn select_point(
        &mut self,
        output: &str,
        handle: crate::calibration_handle::CalibrationHandle,
    ) {
        self.scene_view.select_point(output, handle);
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

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        position: PlaybackSnapshot,
        draft: Option<(Vec<CueDraft<'_>>, u64)>,
        (solo, selected): (Option<&str>, Option<&str>),
        (x11, editable): (bool, bool),
    ) -> Option<StageAction> {
        let frame = draft.as_ref().map_or(position.frame, |(_, frame)| *frame);
        let project = document.project();
        self.routing.update(project, x11);
        if x11 {
            ui.ctx().request_repaint_after(Duration::from_secs(2));
        }
        let can_edit = editable
            && draft.is_none()
            && position.state != venom::playback::PlaybackState::Playing;
        let drafts: &[CueDraft<'_>] = draft.as_ref().map_or(&[], |(cues, _)| cues.as_slice());
        let frames = self.preview_renderer.frames(document, frame, drafts, solo);
        self.scene_view.set_dialog_open(self.preview_open);
        let action = self.scene_view.draw(
            ui,
            document,
            self.scene_selection.as_deref(),
            self.selected_projector.as_deref(),
            self.selected_surface.as_deref(),
            self.selected_stage,
            can_edit,
            (&mut self.preview_renderer, frames),
            &self.routing,
            selected,
            self.expanded,
        );
        if self.preview_open {
            self.show_projector_preview(ui.ctx(), document, frame, drafts, solo);
        }
        action
    }

    fn show_projector_preview(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        frame: u64,
        drafts: &[CueDraft<'_>],
        solo: Option<&str>,
    ) {
        let Some(id) = self.selected_projector.as_deref() else {
            self.preview_open = false;
            return;
        };
        let Some(output) = document
            .project()
            .stage
            .outputs
            .iter()
            .find(|output| output.id == id)
        else {
            self.preview_open = false;
            return;
        };
        self.preview_renderer.prepare_outputs(ctx, document, None);
        let frames = self.preview_renderer.frames(document, frame, drafts, solo);
        let pixels = [output.width.get() as usize, output.height.get() as usize];
        let aspect = pixels[0] as f32 / pixels[1] as f32;
        let dialog_width = (ctx.content_rect().width() - 140.0).clamp(360.0, 980.0);
        let response = BaseDialog::new(("projector-preview", &output.id), tr("Projector preview"))
            .width(dialog_width)
            .show(ctx, |ui| {
                let max_height = (ctx.content_rect().height() - 220.0).max(120.0);
                let mut width = ui.available_width();
                let mut height = width / aspect;
                if height > max_height {
                    height = max_height;
                    width = height * aspect;
                }
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
                let scale = rect.width() / pixels[0] as f32;
                self.preview_renderer.draw(
                    &ui.painter_at(rect),
                    rect,
                    scale,
                    &frames,
                    Some(output),
                    pixels,
                    false,
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(theme::muted(format!(
                        "{} × {} px",
                        output.width, output.height
                    )));
                    ui.label(theme::muted(tr("Follows the current playback frame")));
                });
            });
        if response.closed {
            self.preview_open = false;
        }
    }
}
