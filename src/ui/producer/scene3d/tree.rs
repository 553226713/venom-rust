use super::{PreviewFrame, SceneView, StageAction, Tool};
use eframe::egui::{self, Ui};
use venom::{localization::tr, model::Project};

impl SceneView {
    pub(super) fn tree(
        &mut self,
        ui: &mut Ui,
        project: &Project,
        frames: &[PreviewFrame<'_>],
        selection: (Option<&str>, Option<&str>, Option<&str>),
    ) -> Option<StageAction> {
        let (object, output, cue) = selection;
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("scene-tree")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                egui::CollapsingHeader::new(tr("Projectors"))
                    .default_open(true)
                    .show(ui, |ui| {
                        for o in &project.stage.outputs {
                            let name = o.display_name();
                            if ui
                                .push_id(&o.id, |ui| {
                                    ui.selectable_label(output == Some(&o.id), name)
                                        .on_hover_text(name)
                                })
                                .inner
                                .clicked()
                            {
                                self.finish_tool();
                                if self.hide_projectors {
                                    self.hide_projectors = false;
                                    self.fit = true;
                                }
                                action = Some(StageAction::Projector(o.id.clone()));
                            }
                        }
                    });
                egui::CollapsingHeader::new(tr("Scene objects"))
                    .default_open(true)
                    .show(ui, |ui| {
                        for o in &project.scene_objects {
                            let mut label = egui::RichText::new(&o.name);
                            if !o.visible {
                                label = label.weak();
                            }
                            if ui
                                .push_id(&o.id, |ui| {
                                    ui.selectable_label(object == Some(&o.id), label)
                                        .on_hover_text(&o.name)
                                })
                                .inner
                                .clicked()
                            {
                                self.finish_tool();
                                action = Some(StageAction::SelectScene(Some(o.id.clone())));
                            }
                        }
                    });
                if !frames.is_empty() {
                    egui::CollapsingHeader::new(tr("Active cues"))
                        .default_open(true)
                        .show(ui, |ui| {
                            for f in frames.iter().rev() {
                                if ui
                                    .push_id(f.cue_id, |ui| {
                                        ui.selectable_label(cue == Some(f.cue_id), f.name)
                                            .on_hover_text(f.name)
                                    })
                                    .inner
                                    .clicked()
                                {
                                    self.finish_tool();
                                    self.tool = Tool::Placement;
                                    action = Some(StageAction::Select(Some(f.cue_id.to_owned())));
                                }
                            }
                        });
                }
            });
        action
    }
}
