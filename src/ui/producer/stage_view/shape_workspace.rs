use eframe::egui::{self, vec2};
use venom::{
    localization::tr,
    model::{ProjectionShape, StageOutput},
    producer::Document,
};

use crate::{
    media_library::MediaDrag,
    scene_geometry::output_rect,
    shape_editor::{Coordinates, hit_shape},
    stage_action::StageAction,
};

use super::StageView;

impl StageView {
    pub(super) fn draw_shapes(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        (frame, solo): (u64, Option<&str>),
        (output, selected): (Option<&StageOutput>, Option<&str>),
        editable: bool,
    ) -> Option<StageAction> {
        let stage = &document.project().stage;
        let engine_pixels = [stage.width.get() as usize, stage.height.get() as usize];
        let pixels = output.map_or(engine_pixels, |out| {
            [out.width.get() as usize, out.height.get() as usize]
        });
        let extent = if output.is_some() {
            [ProjectionShape::OUTPUT_UNITS as i32; 2]
        } else {
            Coordinates::stage(egui::Rect::NOTHING, pixels).extent
        };
        self.shape_editor
            .set_output(output.map(|out| out.id.clone()));
        let shapes = output.map_or(stage.surfaces.as_slice(), |out| &out.masks);
        ui.horizontal_top(|ui| {
            let height = ui.available_height();
            let mut assign = None;
            let sidebar = ui
                .allocate_ui_with_layout(
                    vec2(205.0, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(205.0);
                        if output.is_none() {
                            assign = self.surface_binding(ui, document, selected, editable);
                            ui.separator();
                        }
                        self.shape_editor.sidebar(
                            ui,
                            shapes,
                            extent,
                            |id| {
                                document
                                    .project()
                                    .layers
                                    .iter()
                                    .flat_map(|layer| &layer.cues)
                                    .filter(|cue| cue.surface_id.as_deref() == Some(id))
                                    .count()
                            },
                            editable,
                        )
                    },
                )
                .inner;
            ui.separator();
            let (painter, canvas, scale, response) = self.shape_viewport.draw(
                ui,
                stage,
                output,
                (false, !editable, self.shape_editor.dragging()),
            )?;
            if !painter.clip_rect().is_positive() {
                return None;
            }
            let coords = output.map_or_else(
                || Coordinates::stage(canvas, engine_pixels),
                |out| Coordinates::output(output_rect(canvas, scale, out)),
            );
            let shape_action = if editable && !self.shape_viewport.panning() && sidebar.is_none() {
                self.shape_editor
                    .interact(&response, &coords, shapes, pixels)
            } else {
                None
            };
            let mut frames = self.preview_renderer.frames(document, frame, &[], solo);
            let draft_shape = self
                .shape_editor
                .draft()
                .filter(|shape| shape.outline.validate())
                .cloned();
            let valid = draft_shape.as_ref();
            if let Some(draft) = valid.filter(|_| output.is_none()) {
                for item in &mut frames {
                    if item.surface.is_some_and(|shape| shape.id == draft.id) {
                        item.surface = Some(draft);
                    }
                }
            }
            // Keep the draft owned locally while draw_media updates the texture caches.
            self.preview_renderer.draw(
                &painter,
                canvas,
                scale,
                &frames,
                None,
                engine_pixels,
                true,
                true,
                false,
            );
            if output.is_some() {
                let composed;
                let visible = if let Some(draft) = valid {
                    composed = shapes
                        .iter()
                        .map(|shape| if shape.id == draft.id { draft } else { shape })
                        .cloned()
                        .collect::<Vec<_>>();
                    &composed
                } else {
                    shapes
                };
                let longest_edge = if self.shape_editor.draft().is_some() {
                    512
                } else {
                    1024
                };
                let size = crate::shape_mask::resolution(pixels, longest_edge);
                self.mask_preview
                    .draw_at(&painter, coords.rect, visible, pixels, size);
            }
            self.shape_editor.paint(&painter, &coords, shapes);
            if let Some(edit) = sidebar.or(shape_action) {
                return Some(StageAction::Shape(edit));
            }
            if assign.is_some() {
                return assign;
            }
            if output.is_none()
                && editable
                && let Some(media) = egui::DragAndDrop::payload::<MediaDrag>(ui.ctx())
                && let Some(pointer) = ui
                    .ctx()
                    .pointer_interact_pos()
                    .filter(|point| painter.clip_rect().contains(*point))
                && let Some(shape) = hit_shape(&coords, shapes, pointer)
                && let Some(placement) = coords.placement(&shape.outline)
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                let position = pointer + vec2(10.0, 15.0);
                let label = painter.layout_no_wrap(
                    tr("Drop onto projection surface").into(),
                    crate::theme::semibold(12.0),
                    crate::theme::TEXT,
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(position, label.size()).expand(5.0),
                    3,
                    crate::theme::PANEL,
                );
                painter.galley(position, label, crate::theme::TEXT);
                if ui.input(|i| i.pointer.primary_released()) {
                    egui::DragAndDrop::take_payload::<MediaDrag>(ui.ctx());
                    return Some(StageAction::DropMedia(
                        media.id.clone(),
                        placement,
                        Some(shape.id.clone()),
                    ));
                }
            }
            None
        })
        .inner
    }
    fn surface_binding(
        &self,
        ui: &mut egui::Ui,
        document: &Document,
        selected: Option<&str>,
        editable: bool,
    ) -> Option<StageAction> {
        let project = document.project();
        let Some(surface) = self.shape_editor.selected(&project.stage.surfaces) else {
            ui.weak(tr("Select a projection surface to assign it to a cue."));
            return None;
        };
        let links = project
            .layers
            .iter()
            .flat_map(|layer| &layer.cues)
            .filter(|cue| cue.surface_id.as_deref() == Some(&surface.id))
            .count();
        if links == 0 {
            ui.weak(tr("No cue uses this surface yet."));
        } else {
            ui.weak(venom::localization::message(
                "Used by {count} cues",
                &[("count", &links)],
            ));
        }
        let cue = selected.and_then(|id| project.cue(id));
        let already = cue.is_some_and(|cue| cue.surface_id.as_deref() == Some(&surface.id));
        let unlocked = cue
            .and_then(|cue| project.cue_track(&cue.id))
            .is_some_and(|track| !track.settings.locked);
        let clicked = ui
            .add_enabled(
                editable && unlocked && !already,
                egui::Button::new(tr("Apply to selected cue")),
            )
            .clicked();
        if cue.is_none() && links == 0 {
            ui.weak(tr(
                "Select a cue in the timeline or drop media onto this surface.",
            ));
        }
        cue.filter(|_| clicked)
            .map(|cue| StageAction::AssignSurface {
                cue: cue.id.clone(),
                surface: surface.id.clone(),
            })
    }
}
