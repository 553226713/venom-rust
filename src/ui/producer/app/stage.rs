use eframe::egui;
use venom::{
    localization::tr,
    model::VisualPlacement,
    playback::PlaybackCommand,
    producer::{CueAction, CueEdit, ShapeEdit},
};

use super::{ProducerApp, theme};
use crate::{
    output_routing::display,
    selection::{SelectionOrigin, SelectionTarget},
    stage_action::StageAction,
};

impl ProducerApp {
    pub(super) fn stage_side_panels(&mut self, ui: &mut egui::Ui) {
        if self.document.is_none() {
            return;
        }
        // Tools that edit a selected object keep the global inspector open,
        // even in the expanded stage layout where the other docks are hidden.
        let inspector_required = self.stage.wants_inspector();
        if inspector_required {
            self.ribbon.show_inspector = true;
        }
        if self.ribbon.show_media && !self.stage.expanded {
            egui::Panel::left("media")
                .default_size(300.0)
                .min_size(250.0)
                .max_size(340.0)
                .frame(theme::panel(theme::PANEL, 12, 12))
                .resizable(true)
                .show(ui, |ui| self.assets(ui));
        }
        if self.ribbon.show_inspector && (!self.stage.expanded || inspector_required) {
            egui::Panel::right("inspector")
                .default_size(320.0)
                .min_size(280.0)
                .max_size(480.0)
                .frame(theme::panel(theme::PANEL, 13, 12))
                .resizable(true)
                .show(ui, |ui| self.inspector(ui));
        }
    }

    pub(super) fn draw_stage(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let stage_enabled = self.job.is_none() && !self.dialog_open(ui.ctx());
        if stage_enabled && self.media_import.is_none() {
            self.delete_selected_shape(ui.ctx());
        }
        let Some(document) = &mut self.document else {
            self.welcome(ui);
            return;
        };
        let selected = (self.timeline_view.selected_ids().len() == 1)
            .then(|| self.timeline_view.selected())
            .flatten();
        self.stage.selected_projector = match self.selection.primary() {
            Some(SelectionTarget::Output(id)) => Some(id.clone()),
            Some(SelectionTarget::Mask { output, .. }) => Some(output.clone()),
            _ => None,
        };
        self.stage.scene_selection = match self.selection.primary() {
            Some(SelectionTarget::SceneObject(id)) => Some(id.clone()),
            _ => None,
        };
        self.stage.selected_surface = match self.selection.primary() {
            Some(SelectionTarget::Surface(id)) => Some(id.clone()),
            _ => None,
        };
        self.stage.selected_stage =
            matches!(self.selection.primary(), Some(SelectionTarget::Stage));
        let action = self.stage.draw(
            ui,
            document,
            self.position,
            self.timeline_view.draft(document.project()),
            (self.timeline_view.solo(), selected),
            (display::is_x11(frame), stage_enabled),
        );
        let selection_target = self.stage.take_selection();
        match action {
            Some(StageAction::Projector(id)) => {
                self.select(SelectionTarget::Output(id), SelectionOrigin::Stage);
            }
            Some(StageAction::ImportModel) => {
                self.choose(crate::picker_kind::PickerKind::ImportModel)
            }
            Some(StageAction::DeleteProjector(id)) => {
                self.ribbon.show_inspector = true;
                ui.data_mut(|d| {
                    d.insert_temp(egui::Id::unique(("request-delete-projector", id)), true)
                });
            }
            Some(StageAction::Scene(edit)) => self.edit_scene(edit),
            Some(StageAction::SelectScene(id)) => self.select_scene(id),
            Some(StageAction::Screen(edit)) => {
                self.apply_screen_edit(*edit);
            }
            Some(StageAction::Shape(edit)) => {
                let new_surface = match &edit {
                    venom::producer::ShapeEdit::Save {
                        output: None,
                        shape,
                    } => Some(shape.id.clone()),
                    _ => None,
                };
                let new_mask = match &edit {
                    venom::producer::ShapeEdit::Save {
                        output: Some(output),
                        shape,
                    } => {
                        let exists = document
                            .project()
                            .stage
                            .outputs
                            .iter()
                            .find(|screen| &screen.id == output)
                            .is_some_and(|screen| {
                                screen.masks.iter().any(|mask| mask.id == shape.id)
                            });
                        (!exists).then(|| (output.clone(), shape.id.clone()))
                    }
                    _ => None,
                };
                let result = document.edit_shape(edit);
                let created = result.is_ok();
                self.status = Some(result.map(|()| tr("Shape updated").into()));
                self.selection.reconcile(document.project());
                if let Some(id) = new_surface {
                    self.stage.open_surfaces();
                    self.select(SelectionTarget::Surface(id), SelectionOrigin::Stage);
                } else if created && let Some((output, id)) = new_mask {
                    self.select(
                        SelectionTarget::Mask {
                            output: output.clone(),
                            id: id.clone(),
                        },
                        SelectionOrigin::Stage,
                    );
                    self.stage.edit_masks(output, Some(id));
                }
            }
            Some(StageAction::Surface(id)) => {
                let hidden = document
                    .project()
                    .stage
                    .surfaces
                    .iter()
                    .find(|shape| shape.id == id)
                    .is_some_and(|shape| !shape.visible);
                if hidden {
                    let _ = document.execute(venom::producer::VisibilityEdit {
                        target: venom::producer::VisibilityTarget::Surface(id.clone()),
                        visible: true,
                    });
                }
                self.select(SelectionTarget::Surface(id), SelectionOrigin::Stage)
            }
            Some(StageAction::ToggleExpanded) => self.stage.expanded = !self.stage.expanded,
            Some(StageAction::ToggleProjectorPreview(id)) => {
                self.stage.preview_open = !self.stage.preview_open;
                if self.stage.preview_open {
                    self.select(SelectionTarget::Output(id), SelectionOrigin::Stage);
                }
            }
            Some(StageAction::Masks { output, mask }) => {
                if let (Some(mask_id), Some(document)) = (&mask, self.document.as_mut())
                    && let Some(mut shape) = document
                        .project()
                        .stage
                        .outputs
                        .iter()
                        .find(|screen| screen.id == output)
                        .and_then(|screen| screen.masks.iter().find(|shape| &shape.id == mask_id))
                        .filter(|shape| !shape.visible)
                        .cloned()
                {
                    shape.visible = true;
                    let _ = document.edit_shape(ShapeEdit::Save {
                        output: Some(output.clone()),
                        shape,
                    });
                }
                let target = mask.as_ref().map_or_else(
                    || SelectionTarget::Output(output.clone()),
                    |mask| SelectionTarget::Mask {
                        output: output.clone(),
                        id: mask.clone(),
                    },
                );
                self.select(target, SelectionOrigin::Stage);
                self.stage.edit_masks(output, mask);
            }
            Some(StageAction::DrawMask { output, mask }) => {
                let target = mask.as_ref().map_or_else(
                    || SelectionTarget::Output(output.clone()),
                    |mask| SelectionTarget::Mask {
                        output: output.clone(),
                        id: mask.clone(),
                    },
                );
                self.select(target, SelectionOrigin::Stage);
                self.stage.draw_mask(output, mask);
            }
            Some(StageAction::Visibility(edit)) => {
                self.status = Some(
                    document
                        .execute(edit)
                        .map(|()| tr("Visibility updated").into()),
                );
            }
            Some(StageAction::AssignSurface { cue, surface }) => {
                let seek = document
                    .project()
                    .cue(&cue)
                    .filter(|cue| {
                        self.position.frame < cue.start_frame
                            || self.position.frame >= cue.end_frame()
                    })
                    .map(|cue| cue.start_frame);
                let result = document.edit_cue(&CueEdit {
                    cue_id: cue,
                    action: CueAction::SetSurface(Some(surface)),
                });
                let assigned = result.is_ok();
                self.status = Some(result.map(|_| tr("Projection surface assigned").into()));
                if assigned && let Some(frame) = seek {
                    self.preview_command(PlaybackCommand::Seek(frame));
                }
            }
            Some(StageAction::Select(id)) => {
                if let Some(id) = id {
                    self.select(SelectionTarget::Cue(id), SelectionOrigin::Stage);
                } else {
                    self.timeline_view.select(None);
                    self.selection.select_project(SelectionOrigin::Stage);
                }
            }
            Some(StageAction::Place(id, placement)) => {
                let edit = CueEdit {
                    cue_id: id,
                    action: CueAction::SetPlacement(Some(placement)),
                };
                self.status = Some(
                    document
                        .edit_cue(&edit)
                        .map(|_| tr("Placement updated").into()),
                );
            }
            Some(StageAction::DropMedia(asset, placement, surface)) => {
                self.place_on_stage(ui.ctx(), asset, placement, surface)
            }
            None => {}
        }
        if let Some(target) = selection_target {
            self.select(target, SelectionOrigin::Surfaces);
        }
        if !self.stage.editing_output_mask()
            && !matches!(self.selection.primary(), Some(SelectionTarget::Surface(_)))
            && !self.stage.selected_surface_nodes().is_empty()
            && let Some(id) = self.stage.selected_surface_id().map(str::to_owned)
        {
            self.select(SelectionTarget::Surface(id), SelectionOrigin::Surfaces);
        }
        if let Some(SelectionTarget::Output(id)) = self.selection.primary() {
            self.selection.set_point(self.stage.selected_point(id));
        }
        if let Some(SelectionTarget::Surface(id)) = self.selection.primary()
            && self.stage.selected_surface_id() == Some(id.as_str())
        {
            let nodes = self.stage.selected_surface_nodes();
            self.selection.set_nodes(nodes);
        }
        ui.ctx().request_repaint();
    }

    /// Deletes the selected mask or projection surface with Delete. Objects
    /// that own their own keyboard handling (scene objects, projectors, cues)
    /// are left untouched so their existing shortcuts keep working.
    fn delete_selected_shape(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
            return;
        }
        if ctx.input(|input| input.pointer.any_down()) {
            return;
        }
        if let Some(document) = self.document.as_ref() {
            self.selection.reconcile(document.project());
        }
        let (edit, fallback, deleted) = match self.selection.primary().cloned() {
            Some(SelectionTarget::Mask { output, id }) => (
                ShapeEdit::Delete {
                    output: Some(output.clone()),
                    id,
                },
                SelectionTarget::Output(output),
                tr("Mask deleted"),
            ),
            Some(SelectionTarget::Surface(id)) => (
                ShapeEdit::Delete { output: None, id },
                SelectionTarget::Stage,
                tr("Projection surface deleted"),
            ),
            _ => return,
        };
        if !ctx.input_mut(|input| {
            input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
        }) {
            return;
        }
        let result = {
            let Some(document) = self.document.as_mut() else {
                return;
            };
            document.edit_shape(edit)
        };
        let deleted_ok = result.is_ok();
        self.status = Some(result.map(|()| deleted.into()));
        if deleted_ok {
            self.select(fallback, SelectionOrigin::Stage);
        }
    }

    fn place_on_stage(
        &mut self,
        ctx: &egui::Context,
        asset: String,
        placement: VisualPlacement,
        surface: Option<String>,
    ) {
        self.preview_command(PlaybackCommand::Pause);
        let frame = self.position.frame;
        let cue_id = uuid::Uuid::new_v4().to_string();
        let selection = cue_id.clone();
        self.edit_media(ctx, move |document| {
            document.place_stage_media(&asset, frame, cue_id, placement, surface)?;
            Ok(tr("Cue added").into())
        });
        if self.job.is_some() {
            self.ribbon.show_timeline = true;
            self.after_cue_edit = Some((selection, frame));
        }
    }
}
