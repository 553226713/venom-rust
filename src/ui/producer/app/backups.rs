use super::*;
use sha2::{Digest, Sha256};
use venom::{local_settings, producer::EditLabel, project_file};

fn directory(path: &Path) -> io::Result<PathBuf> {
    let id = Sha256::digest(path.as_os_str().as_encoded_bytes());
    local_settings::file(&format!("backups/{id:x}"))
}
pub(super) fn preserve(path: &Path) -> io::Result<()> {
    if !path.is_file() {
        return Ok(());
    }
    let saved = project_file::load(path)?;
    let dir = directory(path)?;
    let digest = Sha256::digest(serde_json::to_vec(&saved)?);
    let target = dir.join(format!("{digest:x}.json"));
    if !target.exists() {
        local_settings::write(&target, &saved)?
    }
    Ok(())
}
impl ProducerApp {
    pub(super) fn backups(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.document.as_mut() else {
            return;
        };
        let Ok(dir) = directory(doc.path()) else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut versions: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()?.to_str()? != "json" {
                    return None;
                }
                let saved = entry.metadata().ok()?.modified().ok()?;
                Some((chrono::DateTime::<chrono::Local>::from(saved), path))
            })
            .collect();
        versions.sort_unstable();
        ui.label(tr(
            "Restoring a backup creates an undo step. Media stays in the project folder.",
        ));
        for (time, path) in versions.iter().rev() {
            if ui
                .button(time.format("%Y-%m-%d %H:%M:%S").to_string())
                .clicked()
            {
                let result = doc.transact(EditLabel::new("Restore backup"), None, |project, _| {
                    let saved = project_file::load(path)?;
                    if saved.id != project.id {
                        return Err(io::Error::other(tr("Backup belongs to another project")));
                    }
                    *project = saved;
                    Ok(())
                });
                if result.is_ok() {
                    doc.refresh_assets(false);
                    self.inspector = InspectorPanel::default();
                    self.stage.reset_media();
                    self.selection.reconcile(doc.project());
                    self.timeline_view.reconcile(doc.project());
                    self.history_open = false;
                }
                self.status = Some(result.map(|_| tr("Backup restored").to_owned()));
                break;
            }
        }
    }
}
