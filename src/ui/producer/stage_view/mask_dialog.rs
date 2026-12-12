use eframe::egui::{self, vec2};
use venom::{localization::tr, model::StageOutput, producer::Document};

use crate::{dialog::BaseDialog, stage_action::StageAction};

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
        let modal = BaseDialog::new(egui::Id::unique("layout-output-masks"), tr("Output masks"))
            .subtitle(output.display_name())
            .width(width)
            .show(ctx, |ui| {
                self.shape_viewport.toolbar(ui);
                ui.separator();
                let body_width = ui.available_width();
                ui.allocate_ui_with_layout(
                    vec2(body_width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_size(vec2(body_width, height));
                        self.draw_shapes(ui, document, time, (Some(output), None), editable)
                    },
                )
                .inner
            });
        if modal.closed {
            self.mask_screen = None;
            self.shape_editor.suspend();
            self.mask_preview = Default::default();
        }
        modal.inner
    }
}
