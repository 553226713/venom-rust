use eframe::egui::{self, Pos2, Rect, Response};
use venom::{
    model::{Project, ProjectLayer},
    producer::{BatchCueMove, CueBatch},
};

use crate::{
    cut_drag::CutDrag, timeline_command::TimelineCommand,
    timeline_interaction::TimelineInteraction, timeline_snap::TimelineSnap,
    timeline_tool::TimelineTool, timeline_window::TimelineWindow,
};

use super::TimelineView;

impl TimelineView {
    pub(super) fn handle_nudge(&self, ui: &egui::Ui, interaction: &mut TimelineInteraction) {
        if ui.is_enabled()
            && !self.selection.ids().is_empty()
            && !ui.ctx().text_edit_focused()
            && self.drag.is_none()
            && self.batch_drag.is_none()
            && self.cut_drag.is_none()
            && self.marquee.is_none()
        {
            let nudge = ui.input_mut(|input| {
                if input.modifiers.any() {
                    return 0;
                }
                i128::from(input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight))
                    - i128::from(input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft))
            });
            if nudge != 0 {
                interaction.command = Some(TimelineCommand::Batch {
                    edit: CueBatch::Move(BatchCueMove {
                        ids: self.selection.ids().to_vec(),
                        frame_delta: nudge,
                        track_delta: 0,
                    }),
                    seek: None,
                });
            }
        }
    }

    pub(super) fn start_cut(
        &mut self,
        project: &Project,
        layer: &ProjectLayer,
        cue: (usize, Rect),
        press: Pos2,
        view: (TimelineWindow, f32),
        interaction: &mut TimelineInteraction,
    ) {
        let (index, bounds) = cue;
        if let Some(target) = CutDrag::target(self.tool, layer, index, bounds, press.x) {
            match CutDrag::new(project, layer, target, press.x, view.0, view.1) {
                Ok(drag) => {
                    self.selection.select_one(Some(drag.anchor().to_owned()));
                    self.cut_drag = Some(drag);
                    interaction.started_drag = true;
                }
                Err(error) => interaction.error = Some(error.to_string()),
            }
        }
    }

    pub(super) fn update_cut(
        &mut self,
        ui: &egui::Ui,
        project: &Project,
        snap: &TimelineSnap<'_>,
        interaction: &mut TimelineInteraction,
    ) {
        if self.cut_drag.is_none() {
            return;
        }
        let (pointer, release, cancel) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_released(),
                input.key_pressed(egui::Key::Escape),
            )
        });
        if cancel {
            self.cut_drag = None;
            return;
        }
        if let Some(drag) = &mut self.cut_drag
            && let Some(pointer) = pointer
            && let Err(error) = drag.update(project, pointer.x, snap)
        {
            interaction.error = Some(error.to_string());
        }
        if release
            && let Some(drag) = self.cut_drag.take()
            && let Some((edit, frame)) = drag.commit()
        {
            interaction.command = Some(TimelineCommand::EditCut { edit, frame });
        }
    }

    pub(super) fn press_cut_tool(
        &mut self,
        project: &Project,
        layer: &ProjectLayer,
        cue: (usize, Rect),
        response: &Response,
        view: (TimelineWindow, f32),
        interaction: &mut TimelineInteraction,
    ) {
        if matches!(self.tool, TimelineTool::Ripple | TimelineTool::Roll)
            && response.drag_started()
            && let Some(press) = response.ctx.input(|input| input.pointer.press_origin())
        {
            self.start_cut(project, layer, cue, press, view, interaction);
        }
    }
}
