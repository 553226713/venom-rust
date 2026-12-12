mod mask_dialog;
mod shape_workspace;

use eframe::egui::{self, Align2, Color32, FontId, Rect, vec2};
use std::time::Duration;
use venom::localization::tr;

use venom::{
    model::{Project, StageOutput},
    playback::PlaybackSnapshot,
    producer::{CueDraft, Document, Preview, PreviewContent, PreviewFrame},
};

use super::{
    frame_texture::FrameTexture,
    layer_geometry::LayerGeometry,
    layout_canvas::LayoutCanvas,
    scene_blend::{BlendImage, SceneBlend},
    scene_geometry::draw_pattern,
    selection::{NodeRef, SelectionTarget},
    stage_action::StageAction,
    stage_placement::StagePlacement,
    stage_viewport::StageViewport,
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
    preview: Preview,
    blend: SceneBlend,
    textures: Vec<FrameTexture>,
    masks: crate::shape_mask::OutputMask,
    mask_preview: crate::shape_mask::OutputMask,
    layout: bool,
    next_layout: Option<bool>,
    routing: super::layout_routing::LayoutRouting,
    screens: super::layout_screens::LayoutScreens,
    preview_screen: Option<String>,
    preview_viewport: StageViewport,
    layout_canvas: LayoutCanvas,
    placement: StagePlacement,
    shape_editor: super::shape_editor::ShapeEditor,
    shape_viewport: StageViewport,
    stage_setup: Option<super::stage_setup::StageSetup>,
    editing_surfaces: bool,
    mask_screen: Option<String>,
}

impl StageView {
    pub fn reset_media(&mut self) {
        self.preview = Preview::default();
        self.textures.clear();
        self.blend = SceneBlend::default();
        self.screens = Default::default();
        self.preview_screen = None;
        self.preview_viewport = StageViewport::default();
        self.layout_canvas = LayoutCanvas::default();
        self.placement = StagePlacement::default();
        self.shape_editor = Default::default();
        self.shape_viewport = Default::default();
        self.stage_setup = None;
        self.editing_surfaces = false;
        self.mask_screen = None;
        self.mask_preview = Default::default();
    }

    pub fn unsaved_routing(&self, project: &Project) -> bool {
        self.routing.unsaved(project)
    }

    pub fn modal_open(&self) -> bool {
        self.layout && (self.screens.modal_open() || self.mask_screen.is_some())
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

    pub fn set_preview_output(&mut self, id: Option<String>) {
        if self.preview_screen != id {
            self.preview_screen = id;
            self.preview_viewport = StageViewport::default();
        }
    }

    pub fn set_selected_output(&mut self, id: Option<String>) {
        self.screens.set_selected(id);
    }

    pub fn open_masks(&mut self, id: String) {
        self.layout = true;
        self.next_layout = None;
        self.editing_surfaces = false;
        self.mask_screen = Some(id);
        self.shape_editor.suspend();
        self.shape_viewport = StageViewport::default();
        self.mask_preview = Default::default();
    }

    pub fn take_selection(&mut self) -> Option<SelectionTarget> {
        if let Some(id) = self.screens.take_selection_event() {
            return Some(id.map_or(SelectionTarget::Stage, SelectionTarget::Output));
        }
        self.shape_editor
            .take_selection_event()
            .map(SelectionTarget::Surface)
    }

    pub fn selected_surface_nodes(&self) -> Vec<NodeRef> {
        self.shape_editor.selected_nodes()
    }

    pub fn selected_surface_id(&self) -> Option<&str> {
        self.shape_editor.selected_id()
    }

    pub fn clear_surface_nodes(&mut self) {
        self.shape_editor.clear_nodes();
    }

    pub fn begin_frame(&mut self) {
        if let Some(layout) = self.next_layout.take() {
            self.layout = layout;
            self.shape_editor.suspend();
            self.mask_screen = None;
            self.editing_surfaces = false;
        }
    }

    pub fn show_preview(&mut self) {
        self.next_layout = None;
        self.layout = false;
        self.mask_screen = None;
    }

    pub fn show_surfaces(&mut self) {
        self.show_preview();
        if !self.editing_surfaces {
            self.shape_viewport = Default::default();
        }
        self.editing_surfaces = true;
    }

    pub fn screen_edited(&mut self, result: std::io::Result<Option<String>>) {
        self.screens.edited(result, &mut self.routing);
    }

    pub fn stage_edited(&mut self, result: std::io::Result<Option<String>>) {
        if let Some(setup) = &mut self.stage_setup {
            setup.edited(result);
        }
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
        let preview_screen_missing = self.preview_screen.as_ref().is_some_and(|id| {
            !document
                .project()
                .stage
                .outputs
                .iter()
                .any(|output| &output.id == id)
        });
        let mask_screen_missing = self.mask_screen.as_ref().is_some_and(|id| {
            !document
                .project()
                .stage
                .outputs
                .iter()
                .any(|out| &out.id == id)
        });
        if preview_screen_missing {
            self.preview_screen = None;
        }
        if mask_screen_missing {
            self.mask_screen = None;
        }
        let stage = &document.project().stage;
        let stage_size = (stage.width, stage.height);
        let mut stage_edit = None;
        ui.horizontal(|ui| {
            ui.set_min_height(27.0);
            ui.label(theme::title(tr("Stage")));
            let preview = !self.layout && !self.editing_surfaces;
            if ui.selectable_label(preview, tr("Preview")).clicked() {
                self.next_layout = None;
                self.layout = false;
                self.editing_surfaces = false;
                self.shape_editor.suspend();
                self.mask_screen = None;
                ui.ctx().request_repaint();
            }
            if ui.selectable_label(self.layout, tr("Layout")).clicked() {
                self.next_layout = None;
                self.layout = true;
                self.editing_surfaces = false;
                self.shape_editor.suspend();
                self.mask_screen = None;
                ui.ctx().request_repaint();
            }
            if ui
                .selectable_label(
                    !self.layout && self.editing_surfaces,
                    tr("Projection surfaces"),
                )
                .clicked()
            {
                self.next_layout = None;
                self.layout = false;
                if !self.editing_surfaces {
                    self.shape_viewport = Default::default();
                }
                self.editing_surfaces = true;
                self.shape_editor.suspend();
                self.mask_screen = None;
                ui.ctx().request_repaint();
            }
            if !self.layout && self.editing_surfaces {
                self.shape_viewport.toolbar(ui);
            } else if self.layout {
                self.layout_canvas.viewport.toolbar(ui);
            } else {
                self.preview_viewport.toolbar(ui);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let stage_setup = &mut self.stage_setup;
                let response = ui.button(theme::mono(format!(
                    "{} ▾",
                    venom::localization::message(
                        "Stage canvas · {width} × {height} px",
                        &[("width", &stage_size.0), ("height", &stage_size.1)],
                    )
                )));
                egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_min_width(300.0);
                        stage_edit = stage_setup
                            .get_or_insert_with(|| super::stage_setup::StageSetup::new(stage))
                            .draw_editor(ui, stage);
                    });
                if !self.layout {
                    ui.label(theme::mono(format!(
                        "{} · {}",
                        if position.go_armed {
                            tr("GO armed").to_owned()
                        } else if position.state == venom::playback::PlaybackState::WaitingForGo {
                            tr("Waiting for GO").to_owned()
                        } else {
                            tr(&format!("{:?}", position.state)).to_owned()
                        },
                        venom::localization::message("Frame {frame}", &[("frame", &frame)])
                    )));
                }
            });
        });
        if let Some(edit) = stage_edit {
            return Some(StageAction::ResizeStage(edit));
        }
        let project = document.project();
        let stage = &project.stage;
        let shapes_editable = editable
            && draft.is_none()
            && position.state != venom::playback::PlaybackState::Playing;
        if !self.layout && self.editing_surfaces {
            return self.draw_shapes(
                ui,
                document,
                (frame, solo),
                (None, selected),
                shapes_editable,
            );
        }
        if self.layout {
            self.routing.update(project, x11);
            if x11 {
                ui.ctx().request_repaint_after(Duration::from_secs(2));
            }
            let layout_editable = editable && !self.modal_open();
            let edit = ui
                .horizontal_top(|ui| {
                    let sidebar = (ui.available_width() * 0.22).clamp(180.0, 245.0);
                    let height = ui.available_height();
                    let edit = ui
                        .allocate_ui_with_layout(
                            vec2(sidebar, height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(sidebar);
                                ui.add_enabled_ui(layout_editable, |ui| {
                                    self.screens.draw(ui, project, &mut self.routing)
                                })
                                .inner
                            },
                        )
                        .inner;
                    ui.separator();
                    let canvas_enabled = layout_editable && !self.modal_open();
                    let canvas_edit = self.layout_canvas.draw(
                        ui,
                        stage,
                        &mut self.screens,
                        &self.routing,
                        canvas_enabled,
                    );
                    if let Some(id) = self.screens.preview.take() {
                        self.preview_screen = Some(id);
                        self.preview_viewport = StageViewport::default();
                        self.next_layout = Some(false);
                        ui.ctx().request_repaint();
                    }
                    edit.or(canvas_edit)
                })
                .inner;
            if let Some(id) = self.screens.edit_masks.take() {
                self.mask_screen = Some(id);
                self.shape_editor.suspend();
                self.shape_viewport = Default::default();
                self.mask_preview = Default::default();
                ui.ctx().request_repaint();
            }
            if let Some(output) = self
                .mask_screen
                .as_ref()
                .and_then(|id| stage.outputs.iter().find(|screen| &screen.id == id))
            {
                return self.draw_mask_dialog(ui.ctx(), document, (frame, solo), output, editable);
            }
            edit.or_else(|| self.screens.dialogs(ui.ctx(), project, &self.routing))
                .map(StageAction::Screen)
        } else {
            ui.horizontal(|ui| {
                if !stage.outputs.is_empty() {
                    let previous = self.preview_screen.clone();
                    let name = self
                        .preview_screen
                        .as_ref()
                        .and_then(|id| stage.outputs.iter().find(|screen| &screen.id == id))
                        .map_or(tr("Full stage"), StageOutput::display_name);
                    ui.label(tr("View"));
                    egui::ComboBox::from_id_salt("stage-preview-screen")
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.preview_screen, None, tr("Full stage"));
                            for screen in &stage.outputs {
                                ui.selectable_value(
                                    &mut self.preview_screen,
                                    Some(screen.id.clone()),
                                    screen.display_name(),
                                );
                            }
                        });
                    if self.preview_screen != previous {
                        self.preview_viewport = StageViewport::default();
                    }
                }
                audio.button(ui);
            });
            let output = self
                .preview_screen
                .as_ref()
                .and_then(|id| stage.outputs.iter().find(|screen| &screen.id == id));
            let editable = editable
                && draft.is_none()
                && position.state != venom::playback::PlaybackState::Playing;
            if let Some((painter, canvas, scale, response)) = self.preview_viewport.draw(
                ui,
                stage,
                output,
                (false, !editable, self.placement.dragging()),
            ) && painter.clip_rect().is_positive()
            {
                let mut frames = self.preview.frames(
                    document,
                    frame,
                    draft.as_ref().map_or(&[], |(cues, _)| cues.as_slice()),
                    solo,
                );
                let action = self.placement.interact(
                    &response,
                    (canvas, scale),
                    project,
                    &mut frames,
                    selected,
                    editable && !self.preview_viewport.panning(),
                );
                let painted_selected = if let Some(StageAction::Select(id)) = &action {
                    id.as_deref()
                } else {
                    selected
                };
                let pixels = [stage.width.get() as usize, stage.height.get() as usize];
                self.draw_media(ui.ctx(), &painter, canvas, scale, &frames, pixels);
                if let Some(output) = output {
                    self.masks.draw(
                        &painter,
                        crate::scene_geometry::output_rect(canvas, scale, output),
                        &output.masks,
                        [output.width.get() as usize, output.height.get() as usize],
                    );
                }
                if editable {
                    self.placement.paint(
                        &painter,
                        (canvas, scale),
                        project,
                        &frames,
                        painted_selected,
                    );
                }
                if editable
                    && let Some(drop) = StagePlacement::media_drop(&painter, canvas, scale, project)
                {
                    return Some(drop);
                }
                action
            } else {
                None
            }
        }
    }

    fn draw_media(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        canvas: Rect,
        scale: f32,
        frames: &[PreviewFrame<'_>],
        pixels: [usize; 2],
    ) {
        painter.rect_filled(canvas, 0, Color32::BLACK);
        self.textures
            .resize_with(frames.len(), FrameTexture::default);
        self.blend.trim(frames.len());
        let mut notification = None;
        for frame in frames {
            match &frame.content {
                PreviewContent::Loading => {
                    ctx.request_repaint_after(Duration::from_millis(20));
                    notification.get_or_insert_with(|| {
                        (
                            venom::localization::message(
                                "Decoding {name}",
                                &[("name", &frame.name)],
                            ),
                            theme::MUTED,
                        )
                    });
                }
                PreviewContent::Unavailable(error) => {
                    notification = Some((format!("{} · {error}", frame.name), theme::ERROR));
                }
                _ => {}
            }
        }
        let mut active = frames.iter().enumerate();
        while let Some((index, frame)) = active.next() {
            let geometry = LayerGeometry::new(canvas, scale, frame.output, frame.placement);
            if frame.blend_outgoing
                && let Some((_, incoming)) = active.next()
            {
                self.blend.draw(
                    painter,
                    [
                        geometry,
                        LayerGeometry::new(canvas, scale, incoming.output, incoming.placement),
                    ],
                    index,
                    [blend_image(&frame.content), blend_image(&incoming.content)],
                    [frame.gain, incoming.gain],
                    ([frame.surface, incoming.surface], canvas, pixels),
                );
                continue;
            }
            if let Some(shape) = frame.surface {
                self.blend.draw(
                    painter,
                    [geometry; 2],
                    index,
                    [blend_image(&frame.content), BlendImage::Transparent],
                    [frame.gain, 0.0],
                    ([Some(shape), None], canvas, pixels),
                );
                continue;
            }
            let painter = painter.with_clip_rect(geometry.bounds());
            let gain = frame.gain * geometry.opacity;
            match &frame.content {
                PreviewContent::Pattern => draw_pattern(&painter, geometry.area, gain),
                PreviewContent::Media(media) => self.textures[index].draw_fitted(
                    &painter,
                    geometry.area,
                    media,
                    gain,
                    geometry.fit,
                ),
                _ => {}
            }
        }
        let view = painter.clip_rect();
        if frames.is_empty() {
            painter.text(
                view.center(),
                Align2::CENTER_CENTER,
                tr("No cue at this frame"),
                theme::semibold(14.0),
                theme::MUTED,
            );
        } else if let Some((message, color)) = notification {
            let text = painter.layout(
                message,
                FontId::proportional(12.0),
                color,
                (view.width() - 28.0).max(1.0),
            );
            let rect =
                Align2::LEFT_BOTTOM.anchor_size(view.left_bottom() + vec2(9.0, -9.0), text.size());
            painter.rect_filled(rect.expand(5.0), 3, theme::PANEL);
            painter.galley(rect.min, text, color);
        }
    }
}

fn blend_image(content: &PreviewContent) -> BlendImage {
    match content {
        PreviewContent::Pattern => BlendImage::Pattern,
        PreviewContent::Media(frame) => BlendImage::Media(frame.clone()),
        _ => BlendImage::Transparent,
    }
}
