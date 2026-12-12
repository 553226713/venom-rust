mod cut_tools;
mod painting;
mod track_menu;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2,
};
use venom::localization::tr;
use venom::model::Project;
use venom::producer::{CueBatch, CueDraft, CueDragBounds, TrackEdit};

use super::{
    batch_drag::BatchDrag, clipboard_target::ClipboardTarget, cue_drag::CueDrag,
    cue_marquee::CueMarquee, cut_drag::CutDrag, media_drop_zone::media_drop,
    selection::SelectionTarget, theme, timeline_annotations::TimelineAnnotations,
    timeline_command::TimelineCommand, timeline_interaction::TimelineInteraction, timeline_menus,
    timeline_navigation::TimelineNavigation, timeline_selection::TimelineSelection,
    timeline_snap::TimelineSnap, timeline_tool::TimelineTool, timeline_window::TimelineWindow,
    track_header::TrackHeader, track_rename::TrackRename, track_rows::TrackRows,
};

use painting::{cue_bounds, cue_name, draw_cue, draw_cue_effects, draw_grid, ruler_steps};

const PLAYHEAD: Color32 = theme::ACCENT;
const LAYER_WIDTH: f32 = 166.0;
const RULER_HEIGHT: f32 = 31.0;

#[derive(Default)]
pub struct TimelineView {
    selection: TimelineSelection,
    batch_drag: Option<BatchDrag>,
    marquee: Option<CueMarquee>,
    drag: Option<CueDrag>,
    cut_drag: Option<CutDrag>,
    menu_target: Option<(Option<String>, u64)>,
    ruler_menu_frame: Option<u64>,
    active_track: Option<String>,
    track_rename: Option<TrackRename>,
    navigation: TimelineNavigation,
    solo_track: Option<String>,
    reorder: Option<String>,
    annotations: TimelineAnnotations,
    tool: TimelineTool,
    snap_disabled: bool,
    grid: bool,
}

impl TimelineView {
    pub fn solo(&self) -> Option<&str> {
        self.solo_track.as_deref()
    }

    pub fn toggle_solo(&mut self, id: String) -> bool {
        self.solo_track = (self.solo() != Some(&id)).then_some(id);
        self.solo_track.is_some()
    }

    pub fn selected(&self) -> Option<&str> {
        self.selection.primary()
    }

    pub fn selected_ids(&self) -> &[String] {
        self.selection.ids()
    }

    pub fn active_track(&self, project: &Project) -> Option<String> {
        self.selected()
            .and_then(|id| {
                project
                    .layers
                    .iter()
                    .find(|track| track.cues.iter().any(|cue| cue.id == id))
            })
            .or_else(|| {
                project
                    .layers
                    .iter()
                    .find(|track| self.active_track.as_ref() == Some(&track.id))
            })
            .map(|track| track.id.clone())
    }

    pub fn is_renaming_track(&self) -> bool {
        self.track_rename.is_some()
    }

    pub fn select(&mut self, id: Option<String>) {
        self.selection.select_one(id);
        self.drag = None;
        self.batch_drag = None;
        self.cut_drag = None;
    }

    pub fn reconcile(&mut self, project: &Project) {
        self.selection.reconcile(project);
        self.drag = None;
        self.batch_drag = None;
        self.cut_drag = None;
    }

    pub fn focus_track(&mut self, id: Option<String>) {
        self.active_track = id;
    }

    pub fn draft<'a>(&'a self, project: &'a Project) -> Option<(Vec<CueDraft<'a>>, u64)> {
        if let Some(drag) = &self.cut_drag {
            return drag.preview();
        }
        if let Some(batch) = &self.batch_drag {
            return batch.preview(project);
        }
        self.drag
            .as_ref()?
            .preview()
            .map(|(draft, frame)| (vec![draft], frame))
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        frame: u64,
    ) -> TimelineInteraction {
        self.selection.reconcile(project);
        let names: std::collections::HashMap<_, _> = project
            .assets
            .iter()
            .map(|asset| (asset.id.as_str(), asset.display_name()))
            .collect();
        if self.solo().is_some_and(|id| {
            !project
                .layers
                .iter()
                .any(|track| track.id == id && !track.settings.hidden)
        }) {
            self.solo_track = None;
        }
        let rows = TrackRows::new(&project.layers);
        let duration = project.duration_frames();
        let extent = TimelineNavigation::extent(duration);
        let mut new_frame = frame;
        let mut interaction = TimelineInteraction::default();
        self.handle_nudge(ui, &mut interaction);
        self.annotations.dialog(ui.ctx(), &mut interaction);
        if let Some(rename) = &mut self.track_rename {
            let (close, command) = rename.show(ui.ctx());
            if close {
                self.track_rename = None;
            }
            interaction.command = command;
        }
        let header = ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            ui.label(theme::title(tr("Timeline")));
            ui.add_space(10.0);
            if ui
                .add_enabled(
                    duration > 0,
                    egui::DragValue::new(&mut new_frame)
                        .range(0..=duration.saturating_sub(1))
                        .prefix(tr("Frame ")),
                )
                .changed()
            {
                interaction.seek = Some(new_frame);
            }
            self.navigation.controls(
                ui,
                extent,
                new_frame,
                self.drag.is_none()
                    && self.batch_drag.is_none()
                    && self.cut_drag.is_none()
                    && duration != 0,
            );
            self.annotations
                .controls(ui, project, new_frame, &mut interaction);
            TimelineAnnotations::section_controls(ui, project, new_frame, &mut interaction);
            let mut snap_on = !self.snap_disabled;
            ui.toggle_value(&mut snap_on, tr("Snap"))
                .on_hover_text(tr(
                    "Snap to markers, playhead and cue edges. Hold Alt to move freely.",
                ))
                .context_menu(|ui| {
                    ui.checkbox(&mut self.grid, tr("Snap to ruler grid"));
                });
            self.snap_disabled = !snap_on;
            self.tool.controls(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::mono(venom::localization::message(
                    "{duration} frames",
                    &[("duration", &duration)],
                )));
                if self.selection.ids().len() > 1 {
                    ui.label(theme::mono(format!(
                        "{} selected",
                        self.selection.ids().len()
                    )));
                }
            });
        });
        let drag_error = self
            .drag
            .as_ref()
            .and_then(|drag| drag.proposal.as_ref())
            .and_then(|result| result.as_ref().err())
            .or_else(|| self.batch_drag.as_ref()?.proposal.as_ref()?.as_ref().err());
        if let Some(message) = drag_error {
            // Paint inside the header without moving the lanes beneath an active drag.
            let rect = header.response.rect;
            let region = Rect::from_min_max(
                pos2(rect.left() + 830.0, rect.top()),
                pos2(rect.right() - 120.0, rect.bottom()),
            );
            ui.painter().with_clip_rect(region).text(
                region.left_center(),
                Align2::LEFT_CENTER,
                message,
                FontId::proportional(12.0),
                theme::ERROR,
            );
        }
        let scroll_height = if self.navigation.window(extent).span < extent {
            22.0
        } else {
            0.0
        };
        let window = self
            .drag
            .as_ref()
            .map(|drag| drag.window)
            .or_else(|| self.batch_drag.as_ref().map(|drag| drag.window))
            .or_else(|| self.cut_drag.as_ref().map(|drag| drag.window))
            .unwrap_or_else(|| self.navigation.window(extent));
        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - scroll_height).max(0.0))
            .id_salt("timeline_layers")
            .show(ui, |ui| {
                let size = vec2(
                    ui.available_width(),
                    RULER_HEIGHT + rows.height().max(2.0 * TrackRows::HEIGHT),
                );
                let (rect, surface) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let tracks = Rect::from_min_max(rect.min + vec2(LAYER_WIDTH, 0.0), rect.max);
                if tracks.width() <= 0.0 {
                    return;
                }

                let time_x = |at: u64| tracks.left() + window.fraction(at) as f32 * tracks.width();
                let placement_at = |x: f32| {
                    let fraction = f64::from((x - tracks.left()) / tracks.width()).clamp(0.0, 1.0);
                    window
                        .start
                        .saturating_add((window.span as f64 * fraction).round() as u64)
                };
                let time_at = |x: f32| placement_at(x).min(duration.saturating_sub(1));
                let lane_top = rect.top() + RULER_HEIGHT;
                let snapping = !self.snap_disabled && !ui.input(|input| input.modifiers.alt);
                let grid_steps = self.grid.then(|| {
                    ruler_steps(
                        tracks.width(),
                        self.navigation
                            .label(window.start, project.frame_rate)
                            .len(),
                    )
                });
                let snap =
                    TimelineSnap::new(project, frame, window, tracks.width(), snapping, grid_steps);
                self.update_cut(ui, project, &snap, &mut interaction);
                let lane_index = |y: f32| rows.index(y - lane_top);
                if surface.secondary_clicked() {
                    self.ruler_menu_frame = surface
                        .interact_pointer_pos()
                        .filter(|pos| pos.x >= tracks.left() && pos.y < lane_top)
                        .map(|pos| time_at(pos.x));
                    self.menu_target = surface
                        .interact_pointer_pos()
                        .filter(|pos| pos.x >= tracks.left())
                        .and_then(|pos| {
                            let index = lane_index(pos.y)?;
                            (index < project.layers.len().max(1)).then(|| {
                                (
                                    project.layers.get(index).map(|track| track.id.clone()),
                                    placement_at(pos.x),
                                )
                            })
                        });
                }
                surface.context_menu(|ui| {
                    if let Some(frame) = self.ruler_menu_frame {
                        if timeline_menus::item(ui, tr("Add marker here"), duration > 0) {
                            interaction.command = Some(TimelineCommand::Annotate(
                                venom::producer::TimelineAnnotation::AddMarker(frame),
                            ));
                        }
                        TimelineAnnotations::range_menu(ui, project, frame, &mut interaction);
                        return;
                    }
                    timeline_menus::title(ui, tr("Timeline"));
                    if let Some((track, frame)) = &self.menu_target {
                        if timeline_menus::item(ui, tr("Move playhead here"), duration > 0) {
                            interaction.seek = Some((*frame).min(duration.saturating_sub(1)));
                        }
                        let writable = track.as_ref().is_none_or(|id| {
                            project
                                .layers
                                .iter()
                                .any(|track| &track.id == id && !track.settings.locked)
                        });
                        if timeline_menus::item(ui, tr("Paste cue here"), writable) {
                            interaction.command =
                                Some(TimelineCommand::Paste(ClipboardTarget::Timeline {
                                    track: track.clone(),
                                    frame: *frame,
                                }));
                        }
                    }
                    if timeline_menus::item(ui, tr("Add track"), true) {
                        interaction.command = Some(TimelineCommand::AddTrack);
                    }
                });
                let painter = ui.painter_at(rect);
                let ruler = draw_grid(&painter, rect, tracks, window, time_x, |at| {
                    self.navigation.label(at, project.frame_rate)
                });
                let clips = painter.with_clip_rect(tracks);
                if self.drag.is_none()
                    && self.batch_drag.is_none()
                    && self.cut_drag.is_none()
                    && self.marquee.is_none()
                    && ui.is_enabled()
                {
                    let viewport = Rect::from_min_max(
                        tracks.min,
                        pos2(tracks.right(), ui.clip_rect().bottom()),
                    );
                    self.navigation.pointer(ui, viewport, extent);
                }
                if project.layers.is_empty() {
                    let track = Rect::from_min_size(
                        pos2(tracks.left(), ruler.bottom()),
                        vec2(tracks.width(), TrackRows::HEIGHT),
                    );
                    painter.hline(
                        rect.x_range(),
                        track.bottom(),
                        Stroke::new(1.0, theme::BORDER),
                    );
                    painter.text(
                        rect.left_top() + vec2(10.0, RULER_HEIGHT + TrackRows::HEIGHT * 0.5),
                        Align2::LEFT_CENTER,
                        tr("Picture"),
                        theme::semibold(13.0),
                        theme::TEXT,
                    );
                    painter.text(
                        track.left_center() + vec2(12.0, 0.0),
                        Align2::LEFT_CENTER,
                        tr("Drop media to create the first cue"),
                        FontId::proportional(12.0),
                        theme::MUTED,
                    );
                }
                if surface.drag_started()
                    && let Some(origin) = ui.input(|input| input.pointer.press_origin())
                    && origin.y >= lane_top
                    && tracks.contains(origin)
                {
                    let baseline = if ui.input(|input| input.modifiers.shift) {
                        self.selection.ids().to_vec()
                    } else {
                        Vec::new()
                    };
                    self.marquee = Some(CueMarquee { origin, baseline });
                }
                let marquee_rect = self.marquee.as_ref().and_then(|marquee| {
                    surface.interact_pointer_pos().map(|pos| {
                        Rect::from_two_pos(marquee.origin, pos)
                            .intersect(tracks)
                            .intersect(ui.clip_rect())
                    })
                });
                let mut hits = Vec::new();
                let mut clicked_cue = false;
                let active_track = self.active_track(project);
                for (index, layer) in project.layers.iter().enumerate() {
                    let (offset, height) = rows.row(index);
                    let y = lane_top + offset;
                    painter.hline(rect.x_range(), y + height, Stroke::new(1.0, theme::BORDER));
                    if let Some(color) = layer.settings.color {
                        painter.rect_filled(
                            Rect::from_min_size(
                                pos2(tracks.left(), y),
                                vec2(tracks.width(), height),
                            ),
                            0,
                            TrackHeader::color(color).linear_multiply(0.06),
                        );
                    }
                    let label_box =
                        Rect::from_min_size(pos2(rect.left(), y), vec2(LAYER_WIDTH - 4.0, height));
                    let (track_response, command) = TrackHeader::draw(
                        ui,
                        label_box,
                        layer,
                        active_track.as_deref() == Some(&layer.id),
                        self.solo() == Some(&layer.id),
                    );
                    if command.is_some() {
                        interaction.command = command;
                    }
                    if track_response.clicked() && !track_response.dragged() {
                        interaction.selection = Some(SelectionTarget::Track(layer.id.clone()));
                    }
                    if track_response.drag_started() {
                        self.reorder = Some(layer.id.clone());
                    }
                    if self.reorder.as_deref() == Some(&layer.id)
                        && let Some(pos) = track_response.interact_pointer_pos()
                    {
                        if let Some(target) = lane_index(pos.y).filter(|target| *target != index) {
                            let (top, height) = rows.row(target);
                            let line = lane_top + top + if target < index { 0.0 } else { height };
                            painter.hline(rect.x_range(), line, Stroke::new(2.0, theme::ACCENT));
                            if track_response.drag_stopped() {
                                interaction.command = Some(TimelineCommand::EditTrack {
                                    id: layer.id.clone(),
                                    action: TrackEdit::Reorder {
                                        target: project.layers[target].id.clone(),
                                    },
                                });
                            }
                        }
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    }
                    if track_response.clicked() {
                        self.select(None);
                        self.active_track = Some(layer.id.clone());
                    }
                    self.track_menu(&track_response, project, index, frame, &mut interaction);

                    for (cue_index, cue) in layer.cues.iter().enumerate() {
                        let bounds = cue_bounds(cue, y, height, time_x);
                        if !bounds.intersects(tracks)
                            && self.drag.as_ref().is_none_or(|drag| drag.cue_id != cue.id)
                            && self
                                .batch_drag
                                .as_ref()
                                .is_none_or(|drag| drag.anchor != cue.id)
                        {
                            continue;
                        }
                        if marquee_rect
                            .is_some_and(|rect| rect.is_positive() && bounds.intersects(rect))
                        {
                            hits.push(cue.id.clone());
                        }
                        let response = ui.interact(
                            bounds.intersect(tracks),
                            ui.scope_id().with(("timeline_cue", &cue.id)),
                            Sense::click_and_drag(),
                        );
                        let name = cue_name(cue, &names);
                        if response.secondary_clicked() && !self.selection.contains(&cue.id) {
                            self.selection.click(project, &cue.id, false);
                        }
                        timeline_menus::cue_menu(
                            &response,
                            project,
                            cue,
                            name,
                            frame,
                            self.selection.ids(),
                            &mut interaction,
                        );
                        if !response.context_menu_opened() && self.drag.is_none() {
                            response.clone().on_hover_text(format!(
                                "{name}\nStart: {}  •  Duration: {} frames",
                                cue.start_frame, cue.duration_frames,
                            ));
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                ui.is_enabled(),
                                self.selection.contains(&cue.id),
                                cue_name(cue, &names),
                            )
                        });
                        if response.hovered()
                            && let Some(pos) = response.hover_pos()
                        {
                            ui.ctx().set_cursor_icon(if layer.settings.locked {
                                CursorIcon::NotAllowed
                            } else if self.tool == TimelineTool::Razor {
                                CursorIcon::Crosshair
                            } else if CutDrag::target(self.tool, layer, cue_index, bounds, pos.x)
                                .is_some()
                                || self.tool == TimelineTool::Slip
                                || (self.tool == TimelineTool::Select
                                    && self.selection.ids().len() < 2
                                    && cue.group_id.is_none()
                                    && CueDrag::has_edge(bounds, pos.x))
                            {
                                CursorIcon::ResizeHorizontal
                            } else {
                                CursorIcon::Grab
                            });
                        }

                        self.press_cut_tool(
                            project,
                            layer,
                            (cue_index, bounds),
                            &response,
                            (window, tracks.width()),
                            &mut interaction,
                        );
                        if !layer.settings.locked
                            && matches!(self.tool, TimelineTool::Select | TimelineTool::Slip)
                            && response.drag_started()
                            && let Some(press) = ui.input(|input| input.pointer.press_origin())
                        {
                            if self.tool == TimelineTool::Slip {
                                self.selection.click(project, &cue.id, false);
                                if cue.group_id.is_some() {
                                    interaction.error =
                                        Some(tr("Ungroup the cue before slipping it").into());
                                } else {
                                    self.drag = CueDrag::new(
                                        cue,
                                        bounds,
                                        press.x,
                                        tracks.width(),
                                        window,
                                        CueDragBounds::new(project, layer, cue_index),
                                        &layer.id,
                                    )
                                    .slipping();
                                    if self.drag.is_none() {
                                        interaction.error =
                                            Some(tr("Slip requires a video cue").into());
                                    }
                                }
                            } else {
                                if !self.selection.contains(&cue.id) {
                                    self.selection.click(project, &cue.id, false);
                                }
                                if self.selection.ids().len() > 1 {
                                    self.batch_drag = Some(BatchDrag::new(
                                        self.selection.ids().to_vec(),
                                        cue.id.clone(),
                                        press,
                                        index,
                                        window,
                                        tracks.width(),
                                    ));
                                } else {
                                    self.drag = Some(CueDrag::new(
                                        cue,
                                        bounds,
                                        press.x,
                                        tracks.width(),
                                        window,
                                        CueDragBounds::new(project, layer, cue_index),
                                        &layer.id,
                                    ));
                                }
                            }
                            interaction.started_drag = true;
                        } else if response.clicked() {
                            let toggle =
                                ui.input(|input| input.modifiers.shift || input.modifiers.command);
                            let at = response
                                .interact_pointer_pos()
                                .map_or(cue.start_frame, |pos| time_at(pos.x))
                                .clamp(cue.start_frame, cue.end_frame() - 1);
                            match self.tool {
                                TimelineTool::Razor => {
                                    let edit = venom::producer::CueEdit::split(&cue.id, at);
                                    match edit.propose(project) {
                                        Ok(_) => interaction.edit = Some((edit, at)),
                                        Err(error) => interaction.error = Some(error.to_string()),
                                    }
                                }
                                TimelineTool::SelectForward => {
                                    let track = ui
                                        .input(|input| input.modifiers.shift)
                                        .then_some(layer.id.as_str());
                                    self.selection.forward(project, at, track);
                                    interaction.seek = Some(at);
                                }
                                TimelineTool::Select
                                | TimelineTool::Slip
                                | TimelineTool::Ripple
                                | TimelineTool::Roll => {
                                    self.selection.click(project, &cue.id, toggle);
                                    if !toggle {
                                        interaction.seek = Some(at);
                                    }
                                }
                            }
                            clicked_cue = true;
                        }

                        if let Some(drag) = &mut self.drag
                            && drag.cue_id == cue.id
                        {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let track =
                                    lane_index(pos.y).and_then(|index| project.layers.get(index));
                                drag.update(
                                    project,
                                    pos.x,
                                    track.map(|track| track.id.as_str()),
                                    &snap,
                                );
                            }
                            if response.drag_stopped() {
                                if let Some(Err(error)) = &drag.proposal {
                                    interaction.error = Some(error.clone());
                                } else if let Some((_, target)) = drag.preview() {
                                    interaction.edit = drag.edit.take().map(|edit| (edit, target));
                                }
                                self.drag = None;
                            }
                        }

                        if let Some(batch) = &mut self.batch_drag
                            && batch.anchor == cue.id
                        {
                            if let Some(pos) = response.interact_pointer_pos() {
                                batch.update(
                                    project,
                                    pos,
                                    lane_index(pos.y).filter(|index| *index < project.layers.len()),
                                    &snap,
                                );
                            }
                            if response.drag_stopped() {
                                let batch = self.batch_drag.take().unwrap();
                                if let Some(Err(error)) = batch.proposal {
                                    interaction.error = Some(error);
                                } else if let Some((_, target)) = batch.preview(project) {
                                    interaction.command = Some(TimelineCommand::Batch {
                                        edit: CueBatch::Move(batch.movement),
                                        seek: Some(target),
                                    });
                                }
                            }
                        }
                        let selected = self.selection.contains(&cue.id);
                        let proposed = self
                            .drag
                            .as_ref()
                            .filter(|drag| drag.cue_id == cue.id)
                            .and_then(|drag| drag.proposal.as_ref());
                        let batch_proposal = self
                            .batch_drag
                            .as_ref()
                            .filter(|drag| drag.movement.ids.contains(&cue.id))
                            .and_then(|drag| drag.proposal.as_ref());
                        if self
                            .cut_drag
                            .as_ref()
                            .is_some_and(|drag| drag.affects(&layer.id, cue_index))
                            || proposed.is_some_and(Result::is_ok)
                            || batch_proposal.is_some_and(Result::is_ok)
                        {
                            draw_cue(&clips, bounds, "", false, false, true, false);
                        } else {
                            draw_cue(
                                &clips,
                                bounds,
                                cue_name(cue, &names),
                                selected,
                                proposed.is_some() || batch_proposal.is_some_and(Result::is_err),
                                false,
                                cue.group_id.is_some(),
                            );
                            draw_cue_effects(
                                &clips,
                                bounds,
                                cue,
                                [
                                    cue_index
                                        .checked_sub(1)
                                        .and_then(|index| layer.cues.get(index)),
                                    layer.cues.get(cue_index + 1),
                                ],
                                time_x,
                            );
                        }
                    }
                }
                if let Some((drafts, _)) = self.draft(project) {
                    for draft in drafts {
                        if let Some(lane) = project
                            .layers
                            .iter()
                            .position(|track| track.id == draft.track_id)
                        {
                            let (top, height) = rows.row(lane);
                            draw_cue(
                                &clips,
                                cue_bounds(draft.cue, lane_top + top, height, time_x),
                                cue_name(draft.cue, &names),
                                true,
                                false,
                                false,
                                draft.cue.group_id.is_some(),
                            );
                        }
                    }
                }
                if let (Some(rect), Some(marquee)) = (marquee_rect, &self.marquee) {
                    self.selection.marquee(project, &marquee.baseline, hits);
                    clips.rect_filled(rect, 0.0, theme::ACCENT.linear_multiply(0.15));
                    clips.rect_stroke(
                        rect,
                        0.0,
                        Stroke::new(1.0, theme::ACCENT),
                        StrokeKind::Inside,
                    );
                    ui.ctx().request_repaint();
                }

                if !clicked_cue
                    && self.reorder.is_none()
                    && self.drag.is_none()
                    && self.batch_drag.is_none()
                    && self.cut_drag.is_none()
                    && self.marquee.is_none()
                    && interaction.edit.is_none()
                    && (surface.clicked() || surface.dragged())
                    && let Some(pos) = surface.interact_pointer_pos()
                    && pos.x >= tracks.left()
                {
                    if surface.clicked() && pos.y >= ruler.bottom() {
                        self.active_track = lane_index(pos.y)
                            .and_then(|index| project.layers.get(index))
                            .map(|track| track.id.clone());
                        if self.tool == TimelineTool::SelectForward {
                            let track = if ui.input(|input| input.modifiers.shift) {
                                self.active_track.as_deref()
                            } else {
                                None
                            };
                            self.selection.forward(project, time_at(pos.x), track);
                        } else {
                            self.selection.select_one(None);
                        }
                    }
                    interaction.seek = Some(time_at(pos.x));
                }
                interaction.media_drop =
                    media_drop(ui, project, &rows, tracks, ruler.bottom(), window, &snap);
                self.annotations.draw(
                    ui,
                    project,
                    ruler.intersect(tracks),
                    tracks,
                    window,
                    &mut interaction,
                );
                if let Some(guide) = self
                    .drag
                    .as_ref()
                    .and_then(|drag| drag.snap_guide)
                    .or_else(|| self.cut_drag.as_ref()?.guide)
                    .or_else(|| self.batch_drag.as_ref()?.snap_guide)
                {
                    clips.vline(
                        time_x(guide),
                        rect.y_range(),
                        Stroke::new(1.0, theme::WARNING),
                    );
                }
                let marker = self
                    .draft(project)
                    .map_or(interaction.seek.unwrap_or(frame), |(_, at)| at);
                let x = time_x(marker);
                if x >= tracks.left() && x <= tracks.right() {
                    clips.vline(x, rect.y_range(), Stroke::new(1.25, PLAYHEAD));
                    clips.add(egui::Shape::convex_polygon(
                        vec![
                            pos2(x - 5.0, ruler.bottom() - 9.0),
                            pos2(x + 5.0, ruler.bottom() - 9.0),
                            pos2(x, ruler.bottom()),
                        ],
                        PLAYHEAD,
                        Stroke::NONE,
                    ));
                }
            });
        self.navigation.scrollbar(ui, extent, LAYER_WIDTH);
        if ui.input(|input| !input.pointer.primary_down()) {
            self.drag = None;
            self.reorder = None;
            self.marquee = None;
            self.batch_drag = None;
            self.cut_drag = None;
        }
        interaction
    }
}
