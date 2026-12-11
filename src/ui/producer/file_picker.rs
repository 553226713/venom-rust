use std::path::{Path, PathBuf};
use venom::localization::tr;

use super::picker_kind::PickerKind;

pub fn pick_file(kind: &PickerKind, directory: &Path, frame: &eframe::Frame) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new()
        .set_parent(frame)
        .set_directory(directory)
        .set_title(kind.title());

    match kind {
        PickerKind::NewProject => {
            let path = dialog
                .add_filter(tr("Venom projects"), &["json"])
                .set_file_name("Untitled.venom.json")
                .save_file()?;
            Some(project_filename(path))
        }
        PickerKind::OpenProject => dialog
            .add_filter(tr("Venom projects"), &["json"])
            .pick_file(),
        PickerKind::Import | PickerKind::Relink(_) => dialog
            .add_filter(tr("Supported media"), &["mp4", "mov", "png", "jpg", "jpeg"])
            .pick_file(),
    }
}

fn project_filename(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .is_some_and(|extension| extension == "json")
    {
        path
    } else {
        let mut filename = path.into_os_string();
        filename.push(".venom.json");
        filename.into()
    }
}
