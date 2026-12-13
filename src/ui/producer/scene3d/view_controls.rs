use super::{SceneView, Tool};
use eframe::egui::Ui;
use venom::localization::tr;

impl SceneView {
    pub(crate) fn view_controls(&mut self, ui: &mut Ui, selected: bool) {
        if self.tool != Tool::Select {
            return;
        }
        let compact = ui.available_width() < 230.;
        ui.menu_button(tr("View"), |ui| {
            if compact {
                self.frame_buttons(ui, selected);
            }
            let mut show = !self.hide_projectors;
            if ui.checkbox(&mut show, tr("Show projectors")).changed() {
                self.hide_projectors = !show;
                self.fit = true;
            }
            let mut content = !self.hide_content;
            if ui.checkbox(&mut content, tr("Show content")).changed() {
                self.hide_content = !content;
            }
            if self.has_mesh && ui.checkbox(&mut self.checker, tr("UV grid")).changed() {
                self.last = None;
            }
        });
        if !compact {
            self.frame_buttons(ui, selected);
        }
    }
    fn frame_buttons(&mut self, ui: &mut Ui, selected: bool) {
        if ui.button(tr("Fit")).clicked() {
            self.fit = true;
        }
        if selected && ui.button(tr("Frame selected")).clicked() {
            self.focus = true;
        }
    }
}
