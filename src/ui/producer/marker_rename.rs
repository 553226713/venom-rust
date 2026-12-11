use eframe::egui;
use venom::localization::tr;
use venom::{model::TimelineMarker, producer::TimelineAnnotation};

pub struct MarkerRename {
    id: String,
    name: String,
    focus: bool,
}

impl MarkerRename {
    pub fn new(marker: &TimelineMarker) -> Self {
        Self {
            id: marker.id.clone(),
            name: marker.name.clone(),
            focus: true,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> (bool, Option<TimelineAnnotation>) {
        let mut edit = None;
        let mut cancelled = false;
        let modal = egui::Modal::new(egui::Id::unique("rename_timeline_marker")).show(ctx, |ui| {
            ui.heading(tr("Rename marker"));
            let text = ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(250.0));
            if std::mem::take(&mut self.focus) {
                text.request_focus();
            }
            let valid = !self.name.trim().is_empty();
            let enter = text.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(valid, egui::Button::new(tr("Rename")))
                    .clicked()
                    || (enter && valid)
                {
                    edit = Some(TimelineAnnotation::RenameMarker {
                        id: self.id.clone(),
                        name: self.name.trim().into(),
                    });
                }
                cancelled = ui.button(tr("Cancel")).clicked();
            });
        });
        (cancelled || edit.is_some() || modal.should_close(), edit)
    }
}
