use eframe::egui::{self, vec2};
use venom::{localization::tr, model::StageOutput, producer::Document};

use crate::{stage_action::StageAction, theme};

use super::StageView;

impl StageView {
    pub(super) fn draw_mask_dialog(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        time: (u64, Option<&str>),
        output: &StageOutput,
        editable: bool,
    ) -> Option<StageAction> {
        let area = ctx.content_rect().size();
        let width = (area.x - 48.0).clamp(360.0, 1080.0);
        let height = (area.y - 130.0).clamp(220.0, 650.0);
        let modal = egui::Modal::new(egui::Id::unique("layout-output-masks")).show(ctx, |ui| {
            ui.set_width(width);
            let mut close = false;
            ui.horizontal(|ui| {
                ui.label(theme::title(tr("Output masks")));
                ui.label(theme::muted(output.display_name()));
                ui.separator();
                self.shape_viewport.toolbar(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui.button(tr("Close")).clicked();
                });
            });
            ui.separator();
            let action = ui
                .allocate_ui_with_layout(
                    vec2(width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_size(vec2(width, height));
                        self.draw_shapes(ui, document, time, (Some(output), None), editable)
                    },
                )
                .inner;
            (action, close)
        });
        if modal.inner.1 || modal.should_close() {
            self.mask_screen = None;
            self.shape_editor.suspend();
            self.mask_preview = Default::default();
        }
        modal.inner.0
    }
}
