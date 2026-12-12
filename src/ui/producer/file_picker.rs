use std::path::{Path, PathBuf};
use venom::localization::tr;

use super::picker_kind::PickerKind;

pub fn pick_files(kind: &PickerKind, directory: &Path, frame: &eframe::Frame) -> Vec<PathBuf> {
    let dialog = rfd::FileDialog::new()
        .set_parent(frame)
        .set_directory(directory)
        .set_title(kind.title());

    match kind {
        PickerKind::NewProject => dialog
            .pick_folder()
            .and_then(project_in_folder)
            .into_iter()
            .collect(),
        PickerKind::OpenProject => dialog
            .add_filter(tr("Venom projects"), &["json"])
            .pick_file()
            .into_iter()
            .collect(),
        PickerKind::Import => dialog
            .add_filter(tr("Supported media"), &["mp4", "mov", "png", "jpg", "jpeg"])
            .pick_files()
            .unwrap_or_default(),
        PickerKind::Relink(_) | PickerKind::Replace(_) => dialog
            .add_filter(tr("Supported media"), &["mp4", "mov", "png", "jpg", "jpeg"])
            .pick_file()
            .into_iter()
            .collect(),
    }
}

fn project_in_folder(folder: PathBuf) -> Option<PathBuf> {
    let name = folder.file_name()?.to_str()?.trim();
    if name.is_empty() {
        return None;
    }
    Some(folder.join(format!("{name}.venom.json")))
}
