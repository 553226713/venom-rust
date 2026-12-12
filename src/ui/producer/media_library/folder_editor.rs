use eframe::egui;
use venom::localization::tr;

use super::MediaAction;

#[derive(Default)]
pub(super) struct FolderEditor {
    mode: Option<FolderEdit>,
    name: String,
    focus: bool,
}

enum FolderEdit {
    Create,
    Rename(String),
}

impl FolderEditor {
    pub fn begin_create(&mut self) {
        self.mode = Some(FolderEdit::Create);
        self.name.clear();
        self.focus = true;
    }

    pub fn begin_rename(&mut self, id: String, name: String) {
        self.mode = Some(FolderEdit::Rename(id));
        self.name = name;
        self.focus = true;
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        _selected: Option<&str>,
        enabled: bool,
        actions: &mut Vec<MediaAction>,
    ) {
        let Some(mode) = self.mode.as_ref() else {
            return;
        };
        let target = match mode {
            FolderEdit::Create => None,
            FolderEdit::Rename(id) => Some(id.clone()),
        };
        ui.horizontal(|ui| {
            let text = ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text(tr("Folder name"))
                    .desired_width((ui.available_width() - 96.0).clamp(60.0, 180.0)),
            );
            if std::mem::take(&mut self.focus) {
                text.request_focus();
            }
            let enter = text.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let valid = !self.name.trim().is_empty();
            if ui
                .add_enabled(enabled && valid, egui::Button::new(tr("Save")))
                .clicked()
                || (enter && enabled && valid)
            {
                let name = self.name.trim().to_owned();
                actions.push(match &target {
                    None => MediaAction::CreateFolder(name),
                    Some(id) => MediaAction::RenameFolder {
                        id: id.clone(),
                        name,
                    },
                });
                self.mode = None;
                self.name.clear();
            }
            if ui.button(tr("Cancel")).clicked() {
                self.mode = None;
                self.name.clear();
            }
        });
    }
}
