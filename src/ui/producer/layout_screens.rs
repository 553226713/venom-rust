use std::io;
use venom::localization::tr;

use eframe::egui;
use venom::{
    model::{Project, Stage, StageOutput},
    producer::ScreenEdit,
};

use super::{
    layout_routing::LayoutRouting, screen_properties::ScreenProperties, stage_view::output_color,
    theme,
};

#[derive(Default)]
pub struct LayoutScreens {
    pub selected: Option<String>,
    pub preview: Option<String>,
    pub edit_masks: Option<String>,
    properties: Option<ScreenProperties>,
    confirm_delete: Option<String>,
    listed_selection: Option<String>,
    error: Option<String>,
    selection_event: Option<Option<String>>,
}

impl LayoutScreens {
    pub fn edited(&mut self, result: io::Result<Option<String>>, routing: &mut LayoutRouting) {
        match result {
            Ok(selected) => {
                if let Some(id) = selected {
                    if let Some(properties) = self.properties.take()
                        && properties.screen.id == id
                    {
                        routing.set_binding(id.clone(), properties.target);
                    }
                    self.select(Some(id));
                }
                self.close_dialog();
            }
            Err(error) => self.error = Some(tr(&error.to_string()).to_owned()),
        }
    }

    pub fn modal_open(&self) -> bool {
        self.properties.is_some() || self.confirm_delete.is_some()
    }

    pub fn select(&mut self, id: Option<String>) {
        self.selected = id.clone();
        self.listed_selection = id.clone();
        self.selection_event = Some(id);
    }

    pub fn set_selected(&mut self, id: Option<String>) {
        self.selected = id.clone();
        self.listed_selection = id;
    }

    pub fn take_selection_event(&mut self) -> Option<Option<String>> {
        self.selection_event.take()
    }

    fn close_dialog(&mut self) {
        self.properties = None;
        self.confirm_delete = None;
        self.error = None;
    }

    pub fn add(&mut self, stage: &Stage) {
        self.close_dialog();
        self.properties = Some(ScreenProperties {
            screen: ScreenEdit::new_screen(stage),
            target: None,
            creating: true,
        });
    }

    pub fn open_properties(&mut self, screen: &StageOutput, routing: &LayoutRouting) {
        self.close_dialog();
        let _ = routing;
        self.select(Some(screen.id.clone()));
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        routing: &mut LayoutRouting,
    ) -> Option<ScreenEdit> {
        let stage = &project.stage;
        if self
            .selected
            .as_ref()
            .is_some_and(|id| !stage.outputs.iter().any(|screen| &screen.id == id))
        {
            self.selected = None;
        }
        let reveal = self.listed_selection != self.selected;
        self.listed_selection = self.selected.clone();
        ui.horizontal(|ui| {
            ui.label(theme::title(tr("Screens")));
            ui.weak(stage.outputs.len().to_string());
            if ui.button(tr("+ Add screen")).clicked() {
                self.add(stage);
            }
        });
        ui.horizontal(|ui| {
            let selected = stage
                .outputs
                .iter()
                .find(|screen| Some(&screen.id) == self.selected.as_ref());
            if ui
                .add_enabled(selected.is_some(), egui::Button::new(tr("Inspect")))
                .clicked()
                && let Some(screen) = selected
            {
                self.open_properties(screen, routing);
            }
        });
        ui.separator();
        routing.show_errors(ui);
        if !self.modal_open()
            && let Some(error) = &self.error
        {
            ui.colored_label(theme::ERROR, error);
        }
        let mut edit = None;
        egui::ScrollArea::vertical()
            .id_salt("screen-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if stage.outputs.is_empty() {
                    ui.weak(tr("No screens yet"));
                }
                for (index, screen) in stage.outputs.iter().enumerate() {
                    let selected = self.selected.as_ref() == Some(&screen.id);
                    ui.push_id(&screen.id, |ui| {
                        ui.horizontal(|ui| {
                            let name = egui::RichText::new(screen.display_name())
                                .color(output_color(index));
                            let button = egui::Button::selectable(selected, name).truncate();
                            let row = ui.add_sized([ui.available_width() * 0.58, 28.0], button);
                            if row.clicked() {
                                self.select(Some(screen.id.clone()));
                            }
                            if row.double_clicked() {
                                self.open_properties(screen, routing);
                            }
                            if selected && reveal {
                                row.scroll_to_me(None);
                            }
                            row.context_menu(|ui| {
                                edit = self.menu(ui, screen, index, stage.outputs.len(), routing);
                            });
                            ui.add(
                                egui::Label::new(theme::muted(routing.label(screen))).truncate(),
                            )
                            .on_hover_text(routing.label(screen));
                        });
                    });
                }
            });
        edit
    }

    pub fn dialogs(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        routing: &LayoutRouting,
    ) -> Option<ScreenEdit> {
        let error = self.error.as_deref();
        let (edit, close) = if let Some(properties) = &mut self.properties {
            properties.draw(ctx, &project.stage, routing, error)
        } else if let Some(id) = &self.confirm_delete {
            let screen = project
                .stage
                .outputs
                .iter()
                .find(|screen| &screen.id == id)?;
            let references = project
                .layers
                .iter()
                .flat_map(|layer| &layer.cues)
                .filter(|cue| cue.output_id.as_ref() == Some(id))
                .count();
            let modal =
                egui::Modal::new(egui::Id::unique("layout-delete-screen")).show(ctx, |ui| {
                    ui.label(theme::title(&venom::localization::message(
                        "Delete {name}?",
                        &[("name", &screen.display_name())],
                    )));
                    if references > 0 {
                        ui.label(venom::localization::message(
                            "{count} assigned cue(s) will move to the full stage.",
                            &[("count", &references)],
                        ));
                    }
                    if let Some(error) = error {
                        ui.colored_label(theme::ERROR, error);
                    }
                    ui.horizontal(|ui| {
                        let cancel = ui.button(tr("Cancel")).clicked();
                        let delete = ui.button(tr("Delete")).clicked();
                        (delete, cancel)
                    })
                    .inner
                });
            let (delete, cancel) = modal.inner;
            (
                delete.then(|| ScreenEdit::Delete {
                    id: id.clone(),
                    move_cues_to_stage: references > 0,
                }),
                cancel || modal.should_close(),
            )
        } else {
            return None;
        };
        if close {
            self.close_dialog();
        }
        edit
    }

    pub fn menu(
        &mut self,
        ui: &mut egui::Ui,
        screen: &StageOutput,
        index: usize,
        count: usize,
        routing: &LayoutRouting,
    ) -> Option<ScreenEdit> {
        let mut edit = None;
        if ui.button(tr("Inspect")).clicked() {
            self.open_properties(screen, routing);
            ui.close();
        }
        if ui.button(tr("Preview screen")).clicked() {
            self.preview = Some(screen.id.clone());
            ui.close();
        }
        if ui.button(tr("Edit output masks…")).clicked() {
            self.select(Some(screen.id.clone()));
            self.edit_masks = Some(screen.id.clone());
            ui.close();
        }
        if ui.button(tr("Duplicate")).clicked() {
            edit = Some(ScreenEdit::Duplicate(screen.id.clone()));
            ui.close();
        }
        for (up, label, enabled) in [
            (true, tr("Move up"), index > 0),
            (false, tr("Move down"), index + 1 < count),
        ] {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                edit = Some(ScreenEdit::Move {
                    id: screen.id.clone(),
                    up,
                });
                ui.close();
            }
        }
        if ui.button(tr("Delete screen…")).clicked() {
            self.close_dialog();
            self.confirm_delete = Some(screen.id.clone());
            ui.close();
        }
        edit
    }
}
