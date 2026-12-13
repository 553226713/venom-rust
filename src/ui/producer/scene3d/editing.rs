use super::{PreviewFrame, SceneView, StagePreviewRenderer, Tool};
use crate::{
    media_library::MediaDrag,
    scene_geometry::output_rect,
    shape_editor::{Coordinates, hit_shape},
    stage_action::StageAction,
    stage_placement::StagePlacement,
};
use eframe::egui::{self, vec2};
use glam::{Mat4, vec3};
use venom::{
    localization::tr,
    model::{ProjectionShape, StageOutput},
    producer::Document,
};
impl SceneView {
    pub(super) fn shape_tools(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        output: Option<&StageOutput>,
        selected: Option<&str>,
        editable: bool,
    ) -> Option<StageAction> {
        let stage = &document.project().stage;
        self.shapes.set_output(output.map(|o| o.id.clone()));
        let shapes: Vec<ProjectionShape> = output.map_or_else(
            || {
                stage
                    .surfaces
                    .iter()
                    .filter(|shape| shape.visible)
                    .cloned()
                    .collect()
            },
            |o| {
                o.masks
                    .iter()
                    .filter(|shape| shape.visible)
                    .cloned()
                    .collect()
            },
        );
        let edit = self.shapes.toolbar(ui, &shapes, editable);
        edit.map(StageAction::Shape).or_else(|| {
            if output.is_none() {
                self.surface_binding(ui, document, selected, editable)
            } else {
                None
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn edit(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        document: &Document,
        output: Option<&StageOutput>,
        selected: Option<&str>,
        editable: bool,
        (renderer, mut frames): (&mut StagePreviewRenderer, Vec<PreviewFrame<'_>>),
    ) -> Option<StageAction> {
        let project = document.project();
        let stage = &project.stage;
        let engine_pixels = [stage.width.get() as usize, stage.height.get() as usize];
        let geometry = matches!(self.tool, Tool::Geometry(_));
        let mask_editing = matches!(self.tool, Tool::Masks(_) | Tool::Surfaces);
        let (painter, canvas, scale) = self.framing.draw(
            ui,
            stage,
            output,
            (
                geometry,
                matches!(self.tool, Tool::Lens(_)) || !editable,
                self.placement.dragging() || self.shapes.dragging() || response.dragged(),
            ),
            response,
        )?;
        let rect = response.rect;
        let view = output.map_or(canvas, |o| output_rect(canvas, scale, o));
        let offset = (view.center() - rect.center()) / rect.size();
        let fit = Mat4::from_translation(vec3(2. * offset.x, -2. * offset.y, 0.))
            * Mat4::from_scale(vec3(
                view.width() / rect.width(),
                view.height() / rect.height(),
                1.,
            ));
        let objects = &project.scene_objects;
        let lens = output
            .and_then(|o| o.projector.as_ref())
            .filter(|p| p.enabled)
            .map(|p| p.matrix(view.aspect_ratio()));
        let matrix = if output.is_none() {
            fit
        } else {
            lens.map_or_else(|| self.camera.matrix(rect.aspect_ratio()), |m| fit * m)
        };
        // A composed output already covers the lens. Only draw the mesh for
        // UV editing or when the operator has no active signal to align.
        if output.is_some() || !frames.is_empty() {
            ui.painter_at(rect)
                .rect_filled(rect, 3, egui::Color32::from_rgb(15, 21, 30));
        } else {
            self.paint_from(ui, rect, objects, None, matrix, view);
        }
        let chart = output.is_none()
            && objects.iter().any(|o| o.visible)
            && self.gpu_error.is_none()
            && !self.models.pending();
        let draw = |renderer: &mut StagePreviewRenderer,
                    frames: &[PreviewFrame<'_>],
                    out: Option<&StageOutput>,
                    mask_draft: bool| {
            if chart && let Some(viewport) = &self.viewport {
                renderer.prepare_outputs(ui.ctx(), document, None);
                renderer.draw_scene(
                    &painter,
                    rect,
                    frames,
                    engine_pixels,
                    viewport.surface.uv.clone(),
                    viewport.surface.world.clone(),
                    &stage.outputs,
                );
            } else {
                renderer.draw(
                    &painter,
                    canvas,
                    scale,
                    frames,
                    out,
                    engine_pixels,
                    mask_draft,
                );
            }
        };
        let editable = editable && !self.framing.panning();
        if geometry && let Some(o) = output {
            return self
                .geometry
                .draw(
                    ui,
                    document,
                    response,
                    painter,
                    canvas,
                    scale,
                    o,
                    editable,
                    renderer,
                    &frames,
                    engine_pixels,
                )
                .map(Box::new)
                .map(StageAction::Screen);
        }
        if output.is_some() {
            renderer.prepare_outputs(ui.ctx(), document, None);
        }
        if matches!(self.tool, Tool::Placement | Tool::Lens(_)) {
            let placing = editable && self.tool == Tool::Placement;
            let action = if placing {
                self.placement.interact(
                    response,
                    (canvas, scale),
                    project,
                    &mut frames,
                    selected,
                    true,
                )
            } else {
                None
            };
            draw(renderer, &frames, output, false);
            if placing {
                let id = if let Some(StageAction::Select(id)) = &action {
                    id.as_deref()
                } else {
                    selected
                };
                self.placement
                    .paint(&ui.painter_at(rect), (canvas, scale), project, &frames, id);
                if let Some(drop) = StagePlacement::media_drop(&painter, canvas, scale, project) {
                    return Some(drop);
                }
            }
            return action;
        }
        let pixels = output.map_or(engine_pixels, |o| {
            [o.width.get() as usize, o.height.get() as usize]
        });
        let shapes: Vec<ProjectionShape> = output.map_or_else(
            || {
                stage
                    .surfaces
                    .iter()
                    .filter(|shape| shape.visible)
                    .cloned()
                    .collect()
            },
            |o| {
                o.masks
                    .iter()
                    .filter(|shape| shape.visible)
                    .cloned()
                    .collect()
            },
        );
        let coords = if output.is_some() {
            Coordinates::output(view)
        } else {
            Coordinates::stage(canvas, engine_pixels)
        };
        let shape_action = if editable && mask_editing {
            self.shapes.interact(response, &coords, &shapes, pixels)
        } else {
            None
        };
        // Preview the in-progress outline as-is. Full validation flattens and
        // intersects every contour, which is too expensive per drag frame and
        // made the mask fill flicker between the draft and committed shape.
        // The outline is validated once on release by `ShapeEditor::save`.
        let draft = if mask_editing {
            self.shapes.draft().cloned()
        } else {
            None
        };
        let mut frames = frames;
        let mut composed = None;
        if let Some(draft) = &draft {
            if let Some(out) = output {
                let mut copy = out.clone();
                if let Some(mask) = copy.masks.iter_mut().find(|s| s.id == draft.id) {
                    *mask = draft.clone();
                }
                composed = Some(copy);
            } else {
                for item in &mut frames {
                    if item.surface.is_some_and(|s| s.id == draft.id) {
                        item.surface = Some(draft);
                    }
                }
            }
        }
        draw(
            renderer,
            &frames,
            composed.as_ref().or(output),
            composed.is_some(),
        );
        if mask_editing {
            self.shapes.paint(&ui.painter_at(rect), &coords, &shapes);
        }
        if let Some(edit) = shape_action {
            return Some(StageAction::Shape(edit));
        }
        if output.is_none()
            && editable
            && let Some(media) = egui::DragAndDrop::payload::<MediaDrag>(ui.ctx())
            && let Some(pointer) = ui
                .ctx()
                .pointer_interact_pos()
                .filter(|point| painter.clip_rect().contains(*point))
            && let Some(shape) = hit_shape(&coords, &shapes, pointer)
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
    }
    fn surface_binding(
        &self,
        ui: &mut egui::Ui,
        document: &Document,
        selected: Option<&str>,
        editable: bool,
    ) -> Option<StageAction> {
        let project = document.project();
        let Some(surface) = self.shapes.selected(&project.stage.surfaces) else {
            return None;
        };
        let links = project
            .layers
            .iter()
            .flat_map(|layer| &layer.cues)
            .filter(|cue| cue.surface_id.as_deref() == Some(&surface.id))
            .count();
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
            .on_hover_text(if cue.is_none() && links == 0 {
                tr("Select a cue in the timeline or drop media onto this surface.").to_owned()
            } else {
                venom::localization::message("Used by {count} cues", &[("count", &links)])
            })
            .clicked();
        cue.filter(|_| clicked)
            .map(|cue| StageAction::AssignSurface {
                cue: cue.id.clone(),
                surface: surface.id.clone(),
            })
    }
}
