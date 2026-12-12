use eframe::egui;
use venom::{
    localization::{message, tr},
    model::Project,
};

use super::MediaAction;
use crate::dialog::{ConfirmAction, ConfirmDialog, PromptDialog, PromptOutcome};

#[derive(Default)]
pub(super) struct FolderEditor {
    mode: Option<FolderEdit>,
    prompt: Option<PromptDialog>,
    confirm_delete: Option<(String, String)>,
}

enum FolderEdit {
    Create,
    Rename(String),
}

impl FolderEditor {
    pub fn begin_create(&mut self) {
        self.mode = Some(FolderEdit::Create);
        self.prompt = Some(
            PromptDialog::new(
                ("media-folder", "create"),
                tr("New folder"),
                tr("Folder name"),
                "",
            )
            .placeholder(tr("Folder name"))
            .confirm(tr("Create"))
            .cancel(tr("Cancel")),
        );
    }

    pub fn begin_rename(&mut self, id: String, name: String) {
        self.mode = Some(FolderEdit::Rename(id));
        self.prompt = Some(
            PromptDialog::new(
                ("media-folder", "rename"),
                tr("Rename folder"),
                tr("Folder name"),
                name.clone(),
            )
            .placeholder(tr("Folder name"))
            .confirm(tr("Rename"))
            .cancel(tr("Cancel")),
        );
    }

    pub fn begin_delete(&mut self, id: String, name: String) {
        self.confirm_delete = Some((id, name));
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        enabled: bool,
        actions: &mut Vec<MediaAction>,
    ) {
        let current = match &self.mode {
            Some(FolderEdit::Create) => None,
            Some(FolderEdit::Rename(id)) => Some(id.clone()),
            None => None,
        };
        let outcome = self.prompt.as_mut().and_then(|prompt| {
            prompt.show(ui.ctx(), |name| {
                validate_folder_name(project, current.as_deref(), name)
            })
        });
        match outcome {
            Some(PromptOutcome::Submitted(name)) => {
                if enabled {
                    match self.mode.take() {
                        Some(FolderEdit::Create) => actions.push(MediaAction::CreateFolder(name)),
                        Some(FolderEdit::Rename(id)) => {
                            actions.push(MediaAction::RenameFolder { id, name })
                        }
                        None => {}
                    }
                }
                self.prompt = None;
            }
            Some(PromptOutcome::Cancelled | PromptOutcome::Dismissed) => {
                self.mode = None;
                self.prompt = None;
            }
            None => {}
        }

        let Some((id, name)) = self.confirm_delete.clone() else {
            return;
        };
        let choice = ConfirmDialog::new(
            ("media-folder-delete", id.clone()),
            tr("Delete folder"),
            message(
                "Delete “{name}”? Assets in this folder move to Uncategorized.",
                &[("name", &name)],
            ),
        )
        .primary(tr("Delete"))
        .cancel(tr("Cancel"))
        .danger()
        .show(ui.ctx());
        match choice {
            Some(ConfirmAction::Primary) => {
                if enabled {
                    actions.push(MediaAction::DeleteFolder(id));
                }
                self.confirm_delete = None;
            }
            Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {
                self.confirm_delete = None;
            }
            Some(ConfirmAction::Secondary) | None => {}
        }
    }
}

fn validate_folder_name(project: &Project, current: Option<&str>, name: &str) -> Option<String> {
    if name.is_empty() {
        return Some(tr("Enter a folder name").into());
    }
    if name.chars().any(char::is_control) {
        return Some(tr("Folder names cannot contain control characters.").into());
    }
    let duplicate = project.asset_folders.iter().any(|folder| {
        current != Some(folder.id.as_str()) && folder.name.eq_ignore_ascii_case(name)
    });
    duplicate.then(|| tr("A folder with this name already exists.").into())
}
