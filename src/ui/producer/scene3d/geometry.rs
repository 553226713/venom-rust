use eframe::egui::{self, Color32, FontId, Key, PointerButton, Pos2, Rect, Stroke, pos2, vec2};
use venom::localization::tr;
use venom::{
    model::{CalibrationError, ScreenWarpMode, StageOutput},
    producer::{PreviewFrame, ScreenEdit},
};

use crate::{
    calibration_drag::CalibrationDrag, calibration_handle::CalibrationHandle,
    calibration_nudge::nudge_point, layout_calibration, scene_geometry::output_rect,
    stage_preview::StagePreviewRenderer, theme,
};

#[derive(Default)]
pub struct Geometry {
    corner_drag: Option<(Pos2, CalibrationDrag)>,
    selected_handle: Option<CalibrationHandle>,
    selected_screen: Option<String>,
    error: Option<CalibrationError>,
}

impl Geometry {
    pub fn select(&mut self, screen: &str, handle: Option<CalibrationHandle>) {
        self.selected_screen = Some(screen.to_owned());
        self.selected_handle = handle;
        self.corner_drag = None;
        self.error = None;
    }

    pub fn selected_point(&self, id: &str) -> Option<CalibrationHandle> {
        self.selected_handle
            .filter(|_| self.selected_screen.as_deref() == Some(id))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        document: &venom::producer::Document,
        response: &egui::Response,
        painter: egui::Painter,
        canvas: Rect,
        scale: f32,
        screen: &StageOutput,
        editable: bool,
        renderer: &mut StagePreviewRenderer,
        frames: &[PreviewFrame<'_>],
        stage_pixels: [usize; 2],
    ) -> Option<ScreenEdit> {
        let stage = &document.project().stage;
        if self.selected_screen.as_ref() != Some(&screen.id) {
            self.selected_handle = None;
            self.corner_drag = None;
            self.selected_screen = Some(screen.id.clone());
        }
        let mut edit = None;
        let mut proposed = None;
        let mut guides = Vec::new();
        if !editable || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.corner_drag = None;
            self.selected_handle = None;
            self.error = None;
        }
        if editable {
            let tangent = self.selected_handle.map(|handle| {
                let view = output_rect(canvas, scale, screen);
                (handle, screen, handle.tangents(view, screen))
            });
            let end_at = |pos: Pos2| {
                tangent.as_ref().and_then(|(handle, screen, ends)| {
                    ends.iter()
                        .find(|(_, _, p)| {
                            p.distance(pos) <= 6.0
                                && handle
                                    .position_for(output_rect(canvas, scale, screen), screen)
                                    .distance(pos)
                                    > 5.0
                        })
                        .map(|end| (*screen, *handle, *end))
                })
            };
            let hit = |pos| {
                end_at(pos)
                    .map(|(_, h, _)| h)
                    .or_else(|| target_at(screen, output_rect(canvas, scale, screen), pos))
            };
            if response.drag_started_by(PointerButton::Primary)
                && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                && let Some(handle) = hit(origin)
            {
                response.request_focus();
                self.selected_handle = Some(handle);
                self.selected_screen = Some(screen.id.clone());
                let view = output_rect(canvas, scale, screen);
                self.corner_drag = Some((origin, {
                    let drag = CalibrationDrag::new(screen.clone(), handle, view, origin);
                    if let Some((_, _, (axis, sign, end))) = end_at(origin) {
                        drag.tangent(axis, sign, end, origin)
                    } else {
                        drag
                    }
                }));
                self.error = None;
                ui.ctx().request_repaint();
            } else if response.clicked() {
                response.request_focus();
                self.selected_handle = response.interact_pointer_pos().and_then(hit);
            } else if let Some(handle) = response.hover_pos().and_then(hit) {
                ui.ctx().set_cursor_icon(handle.cursor());
            }
            if let Some((_origin, drag)) = &self.corner_drag {
                let pos = super::drag_position(response);
                let down = ui.input(|i| i.pointer.primary_down());
                if let Some(pos) = pos {
                    let pos = if ui.input(|i| i.modifiers.alt) {
                        pos
                    } else {
                        let (pos, lines) = drag.snap(pos, canvas, scale, stage);
                        guides = lines;
                        pos
                    };
                    let draft = drag.update(pos);
                    let validation = draft
                        .calibration
                        .as_ref()
                        .map_or(Err(CalibrationError::Degenerate), |calibration| {
                            calibration.validate_geometry()
                        });
                    if response.drag_stopped_by(PointerButton::Primary) {
                        let commit = draft
                            .calibration
                            .as_ref()
                            .map_or(Err(CalibrationError::Degenerate), |calibration| {
                                calibration.validate()
                            });
                        if commit.is_ok() {
                            edit = Some(ScreenEdit::Calibrate {
                                id: draft.id.clone(),
                                calibration: draft.calibration.clone(),
                            });
                            self.error = None;
                        } else {
                            self.error = commit.err();
                        }
                    } else {
                        ui.ctx().set_cursor_icon(drag.handle().cursor());
                        self.error = validation.err();
                    }
                    proposed = Some(draft);
                }
                if !down {
                    self.corner_drag = None;
                }
            } else if response.has_focus() && !response.dragged() {
                let active = screen.calibration.as_ref();
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        response.id,
                        egui::EventFilter {
                            tab: active.is_some(),
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    );
                });
                let nudge = ui.input_mut(|i| {
                    let mut nudge = egui::Vec2::ZERO;
                    i.events.retain(|event| {
                        let egui::Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } = event
                        else {
                            return true;
                        };
                        if modifiers.command || modifiers.alt || modifiers.ctrl {
                            return true;
                        }
                        if *key == Key::Tab
                            && let Some(cal) = active
                        {
                            self.selected_handle = CalibrationHandle::cycle(
                                self.selected_handle,
                                cal,
                                modifiers.shift,
                            );
                            self.error = None;
                            return false;
                        }
                        let direction = match key {
                            Key::ArrowRight => vec2(1.0, 0.0),
                            Key::ArrowLeft => vec2(-1.0, 0.0),
                            Key::ArrowDown => vec2(0.0, 1.0),
                            Key::ArrowUp => vec2(0.0, -1.0),
                            _ => return true,
                        };
                        nudge += direction * if modifiers.shift { 10.0 } else { 1.0 };
                        false
                    });
                    nudge
                });
                if nudge != egui::Vec2::ZERO
                    && let Some(handle) = self.selected_handle
                {
                    match nudge_point(screen, handle, output_rect(canvas, scale, screen), nudge) {
                        Ok(draft) => {
                            edit = draft;
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
            }
        }
        let output = proposed.as_ref().unwrap_or(screen);
        let rect = output_rect(canvas, scale, output);
        renderer.prepare_outputs(
            ui.ctx(),
            document,
            proposed.as_ref().filter(|_| self.error.is_none()),
        );
        renderer.draw(
            &painter.with_clip_rect(rect),
            canvas,
            scale,
            frames,
            Some(output),
            stage_pixels,
            false,
        );
        layout_calibration::draw(&painter, rect, output, theme::ACCENT);
        for line in guides {
            painter.line_segment(line, Stroke::new(1., theme::WARNING));
        }
        let active = Some(output);
        self.selected_handle = self.selected_handle.filter(|h| {
            active
                .and_then(|o| o.calibration.as_ref())
                .is_some_and(|cal| h.valid_for(cal))
        });
        if let Some(handle) = self.selected_handle
            && let Some(output) = active
            && let Some(cal) = &output.calibration
            && let Some(point) = handle.position(output_rect(canvas, scale, output), cal)
        {
            for (_, _, end) in handle.tangents(output_rect(canvas, scale, output), output) {
                painter.line_segment([point, end], Stroke::new(1.5, theme::WARNING));
                painter.circle_filled(end, 4.5, theme::WARNING);
            }
            painter.circle_stroke(point, 10.0, Stroke::new(2.0, theme::WARNING));
        }
        if let Some(error) = self.error {
            let message = tr(error.message());
            let galley = painter.layout_no_wrap(
                message.to_owned(),
                FontId::proportional(13.0),
                theme::ERROR,
            );
            let rect = Rect::from_center_size(
                pos2(canvas.center().x, canvas.bottom() - 18.0),
                galley.size() + vec2(16.0, 8.0),
            );
            painter.rect_filled(rect, 4, Color32::from_rgb(43, 29, 29));
            painter.galley(rect.min + vec2(8.0, 4.0), galley, theme::ERROR);
        }
        edit
    }
}
fn target_at(screen: &StageOutput, rect: Rect, point: Pos2) -> Option<CalibrationHandle> {
    let calibration = screen.calibration.as_ref()?;
    let handles: Vec<_> = match calibration.mode {
        ScreenWarpMode::Corners => CalibrationHandle::CORNERS.to_vec(),
        ScreenWarpMode::Mesh => calibration.mesh.as_ref().map_or_else(Vec::new, |mesh| {
            (0..usize::from(mesh.rows))
                .flat_map(|row| {
                    (0..usize::from(mesh.cols)).map(move |col| CalibrationHandle::Mesh { row, col })
                })
                .collect()
        }),
    };
    handles
        .into_iter()
        .filter(|handle| handle.position_for(rect, screen).distance_sq(point) <= 100.0)
        .min_by(|a, b| {
            a.position_for(rect, screen)
                .distance_sq(point)
                .total_cmp(&b.position_for(rect, screen).distance_sq(point))
        })
}
