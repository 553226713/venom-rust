use eframe::egui;
use venom::localization::tr;
use venom::model::ProjectLayer;

use super::timeline_command::TimelineCommand;

pub struct TrackRename {
    id: String,
    name: String,
    focus: bool,
}

impl TrackRename {
    pub fn new(track: &ProjectLayer) -> Self {
        Self {
            id: track.id.clone(),
            name: track.name.clone(),
            focus: true,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> (bool, Option<TimelineCommand>) {
        let mut action = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("rename_timeline_track")).show(ctx, |ui| {
            ui.heading(tr("Rename track"));
            let field = ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(250.0));
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            let valid = !self.name.trim().is_empty();
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if (ui
                    .add_enabled(valid, egui::Button::new(tr("Rename")))
                    .clicked()
                    || enter)
                    && valid
                {
                    action = Some(TimelineCommand::RenameTrack {
                        id: self.id.clone(),
                        name: self.name.trim().to_owned(),
                    });
                }
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        (cancel || action.is_some() || modal.should_close(), action)
    }
}
