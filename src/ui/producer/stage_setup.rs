use std::num::NonZeroU32;

use eframe::egui;
use venom::{
    localization::{message, tr},
    model::Stage,
    producer::{Document, ScreenEdit},
};

use super::theme;

pub struct StageSetup {
    width: NonZeroU32,
    height: NonZeroU32,
    error: Option<String>,
}

impl StageSetup {
    pub fn new(stage: &Stage) -> Self {
        Self {
            width: stage.width,
            height: stage.height,
            error: None,
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, document: &mut Document) {
        let stage = &document.project().stage;
        ui.label(theme::title(tr("Master canvas")));
        ui.label(theme::muted(tr(
            "Preview uses this canvas for media placement. Layout screens each take a region from the same canvas.",
        )));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.width)
                    .prefix(tr("Width "))
                    .suffix(" px"),
            );
            ui.add(
                egui::DragValue::new(&mut self.height)
                    .prefix(tr("Height "))
                    .suffix(" px"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            for (width, height) in [(1920, 1080), (3840, 1080), (3840, 2160)] {
                if ui.button(format!("{width} × {height}")).clicked() {
                    self.width = NonZeroU32::new(width).unwrap();
                    self.height = NonZeroU32::new(height).unwrap();
                }
            }
        });
        ui.add_space(8.0);
        let changed = (self.width, self.height) != (stage.width, stage.height);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(changed, theme::primary(tr("Apply canvas size")))
                .clicked()
            {
                let edit = ScreenEdit::ResizeStage {
                    width: self.width,
                    height: self.height,
                };
                self.error = document.edit_screen(edit).err().map(|error| {
                    let detail = error.to_string();
                    detail
                        .strip_prefix("The new stage is too small for ")
                        .map_or(detail.clone(), |screen| {
                            message(
                                "The new stage is too small for {screen}",
                                &[("screen", &screen)],
                            )
                        })
                });
            }
            if ui
                .add_enabled(changed, egui::Button::new(tr("Reset")))
                .clicked()
            {
                *self = Self::new(&document.project().stage);
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(theme::ERROR, error);
        }
    }
}
