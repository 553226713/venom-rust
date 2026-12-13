use eframe::egui::{self, Color32, Key, PointerButton, Rect, Stroke, StrokeKind, vec2};
use venom::{
    model::{Project, VisualPlacement},
    producer::{PreviewContent, PreviewFrame},
};

use super::{
    crop_handle::CropHandle,
    media_library::MediaDrag,
    placement_drag::{PlacementDrag, geometry_in_pixels},
    stage_action::StageAction,
    theme,
};
use crate::{layer_geometry::LayerGeometry, scene_geometry::fitted_rect};

#[derive(Default)]
pub struct StagePlacement {
    drag: Option<PlacementDrag>,
}

impl StagePlacement {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn interact(
        &mut self,
        response: &egui::Response,
        view: (Rect, f32),
        project: &Project,
        frames: &mut [PreviewFrame<'_>],
        selected: Option<&str>,
        enabled: bool,
    ) -> Option<StageAction> {
        let ctx = &response.ctx;
        let (canvas, scale) = view;
        if !enabled || ctx.input(|input| input.key_pressed(Key::Escape)) {
            self.drag = None;
            return None;
        }
        let hit = |point, prefer_selected| {
            let entries = frames.iter().rev().filter(|frame| {
                !matches!(frame.content, PreviewContent::Transparent)
                    && project
                        .cue_track(frame.cue_id)
                        .is_some_and(|track| !track.settings.locked)
            });
            if let Some(frame) = entries.clone().find(|frame| Some(frame.cue_id) == selected) {
                let (rect, _) = bounds(frame, canvas, scale);
                if let Some(handle) = CropHandle::EDGES
                    .into_iter()
                    .filter(|handle| handle.position(rect).distance_sq(point) < 70.0)
                    .min_by(|a, b| {
                        a.position(rect)
                            .distance_sq(point)
                            .total_cmp(&b.position(rect).distance_sq(point))
                    })
                {
                    return Some((frame, handle));
                }
                if prefer_selected && bounds(frame, canvas, scale).1.contains(point) {
                    return Some((frame, CropHandle::MOVE));
                }
            }
            entries
                .filter(|frame| frame.gain > 0.0)
                .find(|frame| bounds(frame, canvas, scale).1.contains(point))
                .map(|frame| (frame, CropHandle::MOVE))
        };
        let mut action = None;
        if self.drag.is_none() {
            if response.drag_started_by(PointerButton::Primary)
                && let Some(point) = ctx.input(|input| input.pointer.press_origin())
                && let Some((frame, handle)) = hit(point, true)
            {
                let original = frame.placement.unwrap_or_else(|| {
                    let rect = bounds(frame, canvas, scale).0;
                    let (x, y, width, height) =
                        geometry_in_pixels(rect.min, rect.size(), canvas.min, scale);
                    VisualPlacement {
                        x,
                        y,
                        width,
                        height,
                        ..VisualPlacement::in_output(
                            &project.stage,
                            frame.output.map(|output| output.id.as_str()),
                        )
                    }
                });
                self.drag = Some(PlacementDrag {
                    id: frame.cue_id.into(),
                    origin: point,
                    original,
                    handle,
                    scale,
                    draft: original,
                });
                action = Some(StageAction::Select(Some(frame.cue_id.into())));
            } else if response.clicked() {
                action = Some(StageAction::Select(
                    response
                        .interact_pointer_pos()
                        .and_then(|point| hit(point, false))
                        .map(|(frame, _)| frame.cue_id.into()),
                ));
            } else if let Some((_, handle)) =
                response.hover_pos().and_then(|point| hit(point, false))
            {
                ctx.set_cursor_icon(handle.cursor());
            }
        }
        if let Some(drag) = self.drag.as_mut() {
            let (pointer, snap) = (
                crate::scene3d::drag_position(response),
                ctx.input(|input| !input.modifiers.alt),
            );
            if let Some(pointer) = pointer {
                drag.update(pointer, &project.stage, snap);
                ctx.set_cursor_icon(drag.handle.cursor());
            }
            if let Some(frame) = frames.iter_mut().find(|frame| frame.cue_id == drag.id) {
                frame.placement = Some(drag.draft);
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                let drag = self.drag.take().unwrap();
                if drag.draft != drag.original {
                    action = Some(StageAction::Place(drag.id, drag.draft));
                }
            } else if !ctx.input(|input| input.pointer.primary_down()) {
                self.drag = None;
            }
        }
        action
    }

    pub fn media_drop(
        painter: &egui::Painter,
        canvas: Rect,
        scale: f32,
        project: &Project,
    ) -> Option<StageAction> {
        let ctx = painter.ctx();
        let payload = egui::DragAndDrop::payload::<MediaDrag>(ctx)?;
        let pointer = ctx.input(|input| input.pointer.interact_pos())?;
        if !painter.clip_rect().contains(pointer) {
            return None;
        }
        let rect = Rect::from_center_size(pointer, canvas.size() * 0.5);
        painter.rect_stroke(rect, 0, Stroke::new(2.0, theme::ACCENT), StrokeKind::Inside);
        ctx.set_cursor_icon(egui::CursorIcon::Copy);
        if !ctx.input(|input| input.pointer.primary_released()) {
            return None;
        }
        egui::DragAndDrop::take_payload::<MediaDrag>(ctx)?;
        let (x, y, width, height) = geometry_in_pixels(rect.min, rect.size(), canvas.min, scale);
        Some(StageAction::DropMedia(
            payload.id.clone(),
            VisualPlacement {
                x,
                y,
                width,
                height,
                ..VisualPlacement::in_output(&project.stage, None)
            },
            None,
        ))
    }

    pub fn paint(
        &self,
        painter: &egui::Painter,
        view: (Rect, f32),
        project: &Project,
        frames: &[PreviewFrame<'_>],
        selected: Option<&str>,
    ) {
        let selected = self.drag.as_ref().map(|drag| drag.id.as_str()).or(selected);
        let Some(frame) = frames
            .iter()
            .rev()
            .find(|frame| Some(frame.cue_id) == selected)
        else {
            return;
        };
        let (rect, _) = bounds(frame, view.0, view.1);
        painter.rect_stroke(rect, 0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
        if project
            .cue_track(frame.cue_id)
            .is_some_and(|track| !track.settings.locked)
        {
            for handle in CropHandle::EDGES {
                let marker = Rect::from_center_size(handle.position(rect), vec2(8.0, 8.0));
                painter.rect_filled(marker, 1, theme::ACCENT);
                painter.rect_stroke(
                    marker,
                    1,
                    Stroke::new(1.0, Color32::BLACK),
                    StrokeKind::Inside,
                );
            }
        }
    }
}

fn bounds(frame: &PreviewFrame<'_>, canvas: Rect, scale: f32) -> (Rect, Rect) {
    let geometry = LayerGeometry::new(canvas, scale, frame.output, frame.placement);
    let mut shape = geometry.area;
    if let PreviewContent::Media(media) = &frame.content {
        let [width, height] = media.size();
        shape = fitted_rect(
            geometry.area,
            vec2(width as f32, height as f32),
            geometry.fit,
        );
    }
    let handles = if frame.placement.is_some() {
        geometry.area
    } else {
        shape
    };
    (handles, shape.intersect(geometry.bounds()))
}
