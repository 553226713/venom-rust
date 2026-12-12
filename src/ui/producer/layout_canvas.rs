use eframe::egui::{
    self, Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, Stroke, StrokeKind, pos2, vec2,
};
use venom::localization::tr;
use venom::{
    model::{CalibrationError, ScreenWarpMode, Stage, StageOutput},
    producer::{PreviewFrame, ScreenEdit},
};

use super::{
    calibration_drag::CalibrationDrag, calibration_handle::CalibrationHandle,
    calibration_nudge::nudge_point, crop_handle::CropHandle, layout_calibration,
    layout_routing::LayoutRouting, layout_screens::LayoutScreens, scene_geometry::output_rect,
    screen_drag::ScreenDrag, stage_preview::StagePreviewRenderer, stage_view::output_color,
    stage_viewport::StageViewport, theme,
};

const OVERLAP: Color32 = theme::WARNING;

#[derive(Default)]
pub struct LayoutCanvas {
    pub viewport: StageViewport,
    drag: Option<(Pos2, ScreenDrag)>,
    corner_drag: Option<(Pos2, CalibrationDrag)>,
    selected_handle: Option<CalibrationHandle>,
    selected_screen: Option<String>,
    error: Option<CalibrationError>,
    menu_at: Option<Pos2>,
}

impl LayoutCanvas {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        stage: &Stage,
        screens: &mut LayoutScreens,
        routing: &LayoutRouting,
        editable: bool,
        renderer: &mut StagePreviewRenderer,
        frames: &[PreviewFrame<'_>],
        stage_pixels: [usize; 2],
    ) -> Option<ScreenEdit> {
        let (painter, canvas, scale, response) = self.viewport.draw(
            ui,
            stage,
            None,
            (
                true,
                false,
                self.drag.is_some() || self.corner_drag.is_some(),
            ),
        )?;
        if self.selected_screen != screens.selected {
            self.selected_handle = None;
            self.selected_screen = screens.selected.clone();
        }
        let mut edit = None;
        let mut proposed = None;
        if !editable || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.drag = None;
            self.corner_drag = None;
            self.selected_handle = None;
            self.error = None;
        }
        if editable && !self.viewport.panning() {
            let selected = screens.selected.clone();
            let hit = |pos| target_at(stage, canvas, scale, selected.as_deref(), pos);
            if response.drag_started_by(PointerButton::Primary)
                && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                && let Some(target) = hit(origin)
            {
                response.request_focus();
                match target {
                    LayoutHit::Crop(screen, handle) => {
                        screens.select(Some(screen.id.clone()));
                        self.corner_drag = None;
                        self.drag = Some((
                            origin,
                            ScreenDrag {
                                original: screen.clone(),
                                handle,
                                scale,
                            },
                        ));
                    }
                    LayoutHit::Calibration(screen, handle) => {
                        screens.select(Some(screen.id.clone()));
                        self.selected_handle = Some(handle);
                        self.selected_screen = Some(screen.id.clone());
                        self.drag = None;
                        let view = output_rect(canvas, scale, screen);
                        self.corner_drag = Some((
                            origin,
                            CalibrationDrag::new(screen.clone(), handle, view, origin),
                        ));
                    }
                }
                self.error = None;
                ui.ctx().request_repaint();
            } else if response.double_clicked()
                && let Some(target) = response.interact_pointer_pos().and_then(hit)
            {
                screens.open_properties(target.screen(), routing);
            } else if response.clicked() && !ui.input(|i| i.key_down(Key::Space)) {
                response.request_focus();
                if let Some(target) = response.interact_pointer_pos().and_then(hit) {
                    self.selected_handle = match target {
                        LayoutHit::Calibration(_, handle) => Some(handle),
                        LayoutHit::Crop(..) => None,
                    };
                    self.selected_screen = Some(target.screen().id.clone());
                    screens.select(Some(target.screen().id.clone()));
                } else {
                    self.selected_handle = None;
                    self.selected_screen = None;
                    screens.select(None);
                }
                ui.ctx().request_repaint();
            } else if response.secondary_clicked() {
                self.menu_at = response.interact_pointer_pos();
                if let Some(target) = self.menu_at.and_then(hit) {
                    self.selected_handle = match target {
                        LayoutHit::Calibration(_, handle) => Some(handle),
                        LayoutHit::Crop(..) => None,
                    };
                    self.selected_screen = Some(target.screen().id.clone());
                    screens.select(Some(target.screen().id.clone()));
                } else {
                    self.selected_handle = None;
                    self.selected_screen = None;
                    screens.select(None);
                }
            } else if !ui.input(|i| i.key_down(Key::Space))
                && let Some(target) = response.hover_pos().and_then(hit)
            {
                ui.ctx().set_cursor_icon(target.cursor());
            }

            if let Some((origin, drag)) = &self.drag {
                let (pos, alt, down) = ui.input(|i| {
                    (
                        i.pointer.interact_pos(),
                        i.modifiers.alt,
                        i.pointer.button_down(PointerButton::Primary),
                    )
                });
                if let Some(pos) = pos {
                    let draft = drag.crop(stage, pos - *origin, !alt);
                    if response.drag_stopped_by(PointerButton::Primary) && draft != drag.original {
                        // Present the final crop during the release frame as well as after the commit.
                        edit = Some(ScreenEdit::Update(draft.clone()));
                    } else {
                        ui.ctx().set_cursor_icon(drag.handle.cursor());
                    }
                    proposed = Some(draft);
                }
                if !down {
                    self.drag = None;
                }
            } else if let Some((_origin, drag)) = &self.corner_drag {
                let (pos, down) = ui.input(|i| {
                    (
                        i.pointer.interact_pos(),
                        i.pointer.button_down(PointerButton::Primary),
                    )
                });
                if let Some(pos) = pos {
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
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        response.id,
                        egui::EventFilter {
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
                    && let Some(screen) = stage
                        .outputs
                        .iter()
                        .find(|screen| Some(&screen.id) == screens.selected.as_ref())
                {
                    let mut handled = false;
                    if let Some(handle) = self.selected_handle {
                        match nudge_point(screen, handle, output_rect(canvas, scale, screen), nudge)
                        {
                            Ok(Some(draft)) => {
                                edit = Some(draft);
                                self.error = None;
                                handled = true;
                            }
                            Ok(None) => handled = true,
                            Err(error) => {
                                self.error = Some(error);
                                handled = true;
                            }
                        }
                    }
                    if !handled {
                        let movement = ScreenDrag {
                            original: screen.clone(),
                            handle: CropHandle::MOVE,
                            scale: 1.0,
                        };
                        let draft = movement.crop(stage, nudge, false);
                        if draft != *screen {
                            edit = Some(ScreenEdit::Update(draft));
                        }
                    }
                }
            }
            response.context_menu(|ui| {
                let Some(point) = self.menu_at else { return };
                let under_pointer: Vec<_> = stage
                    .outputs
                    .iter()
                    .rev()
                    .filter(|screen| output_rect(canvas, scale, screen).contains(point))
                    .collect();
                if under_pointer.len() > 1 {
                    ui.menu_button(tr("Select overlapping screen"), |ui| {
                        for screen in &under_pointer {
                            if ui
                                .selectable_label(
                                    screens.selected.as_ref() == Some(&screen.id),
                                    screen.display_name(),
                                )
                                .clicked()
                            {
                                screens.select(Some(screen.id.clone()));
                                ui.close();
                            }
                        }
                    });
                }
                if let Some((index, screen)) = stage
                    .outputs
                    .iter()
                    .enumerate()
                    .find(|(_, screen)| Some(&screen.id) == screens.selected.as_ref())
                {
                    if let Some(action) =
                        screens.menu(ui, screen, index, stage.outputs.len(), routing)
                    {
                        edit = Some(action);
                    }
                    ui.separator();
                }
                if ui.button(tr("Add screen")).clicked() {
                    screens.add(stage);
                    ui.close();
                }
            });
        }
        draw_layout_background(
            &painter,
            canvas,
            scale,
            stage,
            screens.selected.as_deref(),
            proposed.as_ref(),
        );
        draw_layout_content(
            &painter,
            canvas,
            scale,
            stage,
            screens.selected.as_deref(),
            proposed.as_ref(),
            renderer,
            frames,
            stage_pixels,
        );
        draw_layout_overlays(
            &painter,
            canvas,
            scale,
            stage,
            screens.selected.as_deref(),
            proposed.as_ref(),
        );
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

#[derive(Clone, Copy)]
enum LayoutHit<'a> {
    Crop(&'a StageOutput, CropHandle),
    Calibration(&'a StageOutput, CalibrationHandle),
}

impl<'a> LayoutHit<'a> {
    fn screen(self) -> &'a StageOutput {
        match self {
            Self::Crop(screen, _) | Self::Calibration(screen, _) => screen,
        }
    }

    fn cursor(self) -> egui::CursorIcon {
        match self {
            Self::Crop(_, handle) => handle.cursor(),
            Self::Calibration(_, handle) => handle.cursor(),
        }
    }
}

fn target_at<'a>(
    stage: &'a Stage,
    canvas: Rect,
    scale: f32,
    selected: Option<&str>,
    point: Pos2,
) -> Option<LayoutHit<'a>> {
    if let Some(screen) = stage
        .outputs
        .iter()
        .find(|screen| Some(screen.id.as_str()) == selected)
    {
        let rect = output_rect(canvas, scale, screen);
        if let Some(calibration) = &screen.calibration {
            let handles: Vec<_> = match calibration.mode {
                ScreenWarpMode::Corners => CalibrationHandle::CORNERS.to_vec(),
                ScreenWarpMode::Mesh => calibration.mesh.as_ref().map_or_else(Vec::new, |mesh| {
                    (0..usize::from(mesh.rows))
                        .flat_map(|row| {
                            (0..usize::from(mesh.cols))
                                .map(move |col| CalibrationHandle::Mesh { row, col })
                        })
                        .collect()
                }),
            };
            if let Some(handle) = handles
                .into_iter()
                .filter(|handle| handle.position_for(rect, screen).distance_sq(point) <= 100.0)
                .min_by(|a, b| {
                    a.position_for(rect, screen)
                        .distance_sq(point)
                        .total_cmp(&b.position_for(rect, screen).distance_sq(point))
                })
            {
                return Some(LayoutHit::Calibration(screen, handle));
            }
            return Some(LayoutHit::Crop(screen, CropHandle::MOVE));
        }
        if let Some(handle) = CropHandle::EDGES
            .into_iter()
            .filter(|handle| handle.position(rect).distance_sq(point) <= 81.0)
            .min_by(|a, b| {
                a.position(rect)
                    .distance_sq(point)
                    .total_cmp(&b.position(rect).distance_sq(point))
            })
        {
            return Some(LayoutHit::Crop(screen, handle));
        }
    }
    stage
        .outputs
        .iter()
        .rev()
        .find(|screen| output_rect(canvas, scale, screen).contains(point))
        .map(|screen| LayoutHit::Crop(screen, CropHandle::MOVE))
}

fn layout_screens<'a>(stage: &'a Stage, proposed: Option<&'a StageOutput>) -> Vec<&'a StageOutput> {
    stage
        .outputs
        .iter()
        .map(|screen| {
            proposed
                .filter(|draft| draft.id == screen.id)
                .unwrap_or(screen)
        })
        .collect()
}

fn draw_layout_background(
    painter: &egui::Painter,
    canvas: Rect,
    scale: f32,
    stage: &Stage,
    selected: Option<&str>,
    proposed: Option<&StageOutput>,
) {
    painter.rect_filled(canvas, 0, Color32::from_rgb(25, 31, 40));

    let grid = Stroke::new(1.0, Color32::from_rgb(43, 51, 63));
    for column in 1..12 {
        let x = canvas.left() + canvas.width() * column as f32 / 12.0;
        painter.vline(x, canvas.y_range(), grid);
    }
    for row in 1..6 {
        let y = canvas.top() + canvas.height() * row as f32 / 6.0;
        painter.hline(canvas.x_range(), y, grid);
    }

    let screens = layout_screens(stage, proposed);
    let outputs: Vec<_> = screens
        .iter()
        .map(|output| output_rect(canvas, scale, output))
        .collect();

    for (i, rect) in outputs.iter().enumerate() {
        let color = output_color(i);
        let active = selected == Some(stage.outputs[i].id.as_str());
        painter.rect_filled(
            *rect,
            0,
            color.linear_multiply(if active { 0.16 } else { 0.08 }),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_layout_content(
    painter: &egui::Painter,
    canvas: Rect,
    scale: f32,
    stage: &Stage,
    selected: Option<&str>,
    proposed: Option<&StageOutput>,
    renderer: &mut StagePreviewRenderer,
    frames: &[PreviewFrame<'_>],
    stage_pixels: [usize; 2],
) {
    let screens = layout_screens(stage, proposed);
    let selected = screens
        .iter()
        .position(|output| selected == Some(output.id.as_str()));
    let mut order: Vec<_> = (0..screens.len())
        .filter(|index| Some(*index) != selected)
        .collect();
    order.extend(selected);
    for index in order {
        renderer.draw(
            painter,
            canvas,
            scale,
            frames,
            Some(screens[index]),
            stage_pixels,
            false,
            false,
            true,
        );
    }
}

fn draw_layout_overlays(
    painter: &egui::Painter,
    canvas: Rect,
    scale: f32,
    stage: &Stage,
    selected: Option<&str>,
    proposed: Option<&StageOutput>,
) {
    let screens = layout_screens(stage, proposed);
    let outputs: Vec<_> = screens
        .iter()
        .map(|output| output_rect(canvas, scale, output))
        .collect();

    for (i, rect) in outputs.iter().enumerate() {
        let color = output_color(i);
        let active = selected == Some(stage.outputs[i].id.as_str());
        painter.rect_stroke(
            *rect,
            0,
            Stroke::new(if active { 3.0 } else { 1.5 }, color),
            StrokeKind::Inside,
        );
    }

    let mut overlaps = Vec::new();
    for (i, left) in outputs.iter().enumerate() {
        for right in outputs.iter().skip(i + 1) {
            let overlap = left.intersect(*right);
            if !overlap.is_positive() || overlaps.contains(&overlap) {
                continue;
            }
            overlaps.push(overlap);
            let label = format!(
                "{:.0} × {:.0}",
                overlap.width() / scale,
                overlap.height() / scale
            );
            draw_overlap(painter, overlap, &label);
        }
    }

    for (i, (rect, output)) in outputs.iter().zip(&screens).enumerate() {
        let topmost = !outputs[i + 1..].contains(rect);
        if selected != Some(output.id.as_str())
            && (!topmost
                || screens.iter().zip(&outputs).any(|(screen, other)| {
                    selected == Some(screen.id.as_str())
                        && rect.center_top().distance(other.center_top()) < 24.0
                }))
        {
            continue;
        }
        if rect.width() < 32.0 || rect.height() < 22.0 {
            continue;
        }
        let anchor = pos2(rect.center().x, rect.top() + 12.0);
        painter.with_clip_rect(*rect).text(
            anchor,
            Align2::CENTER_TOP,
            output.display_name(),
            theme::semibold(15.0),
            output_color(i),
        );
    }

    if let Some((index, _)) = screens
        .iter()
        .enumerate()
        .find(|(_, screen)| selected == Some(screen.id.as_str()))
    {
        let rect = outputs[index];
        let output = screens[index];
        let invalid = output
            .calibration
            .as_ref()
            .is_some_and(|calibration| calibration.validate_geometry().is_err());
        let color = if invalid {
            theme::ERROR
        } else {
            output_color(index)
        };
        painter.rect_stroke(rect, 0, Stroke::new(2.0, color), StrokeKind::Inside);
        if output.calibration.is_some() {
            layout_calibration::draw(painter, rect, output, color);
        } else {
            for handle in CropHandle::EDGES {
                let point = handle.position(rect);
                painter.rect_filled(Rect::from_center_size(point, vec2(8.0, 8.0)), 1, color);
            }
        }
    }
    if outputs.is_empty() {
        painter.text(
            canvas.center(),
            Align2::CENTER_CENTER,
            tr("Set the stage canvas size, then add a screen"),
            theme::semibold(14.0),
            theme::MUTED,
        );
    }
}

fn draw_overlap(painter: &egui::Painter, rect: Rect, size: &str) {
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0, OVERLAP.linear_multiply(0.20));
    let visible = rect.intersect(painter.clip_rect());
    if !visible.is_positive() {
        return;
    }
    let start = rect.left() - rect.height();
    let first = visible.left() - (rect.bottom() - visible.top());
    let last = visible.right() - (rect.bottom() - visible.bottom());
    let mut x = start + ((first - start) / 12.0).floor() * 12.0;
    while x < last {
        painter.line_segment(
            [pos2(x, rect.bottom()), pos2(x + rect.height(), rect.top())],
            Stroke::new(1.0, OVERLAP.linear_multiply(0.40)),
        );
        x += 12.0;
    }
    let size_label = painter.layout_no_wrap(size.to_owned(), FontId::monospace(11.0), OVERLAP);
    if rect.width() >= size_label.size().x + 8.0 && rect.height() > 44.0 {
        let badge = Rect::from_center_size(rect.center(), vec2(size_label.size().x + 8.0, 39.0));
        painter.rect_filled(badge, 4, Color32::from_rgb(43, 37, 29));
        painter.text(
            Pos2::new(rect.center().x, rect.center().y - 8.0),
            Align2::CENTER_CENTER,
            tr("Overlap"),
            FontId::proportional(13.0),
            OVERLAP,
        );
        painter.galley(
            Pos2::new(
                rect.center().x - size_label.size().x / 2.0,
                rect.center().y + 4.0,
            ),
            size_label,
            OVERLAP,
        );
    }
}
