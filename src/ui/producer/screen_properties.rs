use eframe::egui;
use venom::localization::tr;
use venom::{
    model::{Stage, StageOutput},
    producer::ScreenEdit,
};

use super::{layout_routing::LayoutRouting, theme};
use crate::output_routing::Target;

pub struct ScreenProperties {
    pub screen: StageOutput,
    pub target: Option<Target>,
    pub creating: bool,
}

impl ScreenProperties {
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        stage: &Stage,
        routing: &LayoutRouting,
        error: Option<&str>,
    ) -> (Option<ScreenEdit>, bool) {
        let id = egui::Id::unique("layout-screen-properties");
        let modal = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).order(egui::Order::Middle))
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(theme::title(if self.creating {
                    tr("Add screen")
                } else {
                    tr("Screen properties")
                }));
                ui.weak(venom::localization::message(
                    "Stage canvas · {width} × {height} px",
                    &[("width", &stage.width), ("height", &stage.height)],
                ));
                ui.separator();
                let name = self
                    .screen
                    .name
                    .get_or_insert_with(|| self.screen.id.clone());
                egui::Grid::new("screen-name-and-crop")
                    .spacing([14.0, 9.0])
                    .show(ui, |ui| {
                        ui.label(tr("Name"));
                        ui.add(egui::TextEdit::singleline(name).desired_width(224.0));
                        ui.end_row();
                        ui.label(tr("Position"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut self.screen.x).prefix("X "));
                            ui.add(egui::DragValue::new(&mut self.screen.y).prefix("Y "));
                        });
                        ui.end_row();
                        ui.label(tr("Crop size"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut self.screen.width).prefix(tr("W ")));
                            ui.add(egui::DragValue::new(&mut self.screen.height).prefix(tr("H ")));
                        });
                        ui.end_row();
                    });
                if ui.button(tr("Use full canvas")).clicked() {
                    (self.screen.x, self.screen.y) = (0, 0);
                    (self.screen.width, self.screen.height) = (stage.width, stage.height);
                }
                ui.separator();
                routing.choose_target(ui, &self.screen.id, &mut self.target);
                if let Some(error) = error {
                    ui.colored_label(theme::ERROR, error);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let cancelled = ui.button(tr("Cancel")).clicked();
                    let apply = ui
                        .button(if self.creating {
                            tr("Add screen")
                        } else {
                            tr("Apply")
                        })
                        .clicked();
                    (apply, cancelled)
                })
                .inner
            });
        let (apply, cancel) = modal.inner;
        let edit = apply.then(|| {
            if self.creating {
                ScreenEdit::Add(self.screen.clone())
            } else {
                ScreenEdit::Update(self.screen.clone())
            }
        });
        // Display choices can extend beyond the dialog.
        (
            edit,
            cancel || (!modal.any_popup_open && modal.should_close()),
        )
    }
}
