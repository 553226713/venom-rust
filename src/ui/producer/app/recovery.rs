use super::*;
use crate::dialog::BaseDialog;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use venom::{local_settings, localization::message, producer::EditLabel, project_file};

#[derive(Default)]
pub(super) struct Recovery {
    path: Option<PathBuf>,
    candidate: Option<(u64, Project)>,
    next: Option<Instant>,
    last: Option<Project>,
}
impl Recovery {
    fn file(document: &Document) -> io::Result<PathBuf> {
        let key = Sha256::digest(document.path().as_os_str().as_encoded_bytes());
        local_settings::file(&format!("drafts/{key:x}.json"))
    }
    pub(super) fn discard(&mut self) {
        if let Some(path) = &self.path {
            let _ = std::fs::remove_file(path);
        }
        self.last = None;
        self.candidate = None;
    }
    fn update(&mut self, ctx: &egui::Context, doc: &mut Document) -> io::Result<()> {
        if self.path.is_none() {
            let path = Self::file(doc)?;
            self.path = Some(path.clone());
            if let Some(candidate) = local_settings::read::<(u64, Project)>(&path)?
                && candidate.1.id == doc.project().id
                && candidate.1 != *doc.project()
            {
                project_file::validate(&candidate.1)?;
                self.candidate = Some(candidate);
            }
        }
        if let Some((time, draft)) = &self.candidate {
            let age = now().saturating_sub(*time);
            let action = BaseDialog::new("draft-recovery", tr("Recover draft"))
                .closable(false)
                .show(ctx, |ui| {
                    ui.label(message(
                        "{project} · saved {seconds} seconds ago",
                        &[("project", &draft.name), ("seconds", &age)],
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Recover draft")).clicked() {
                            return 1;
                        }
                        if ui.button(tr("Save draft copy")).clicked() {
                            return 2;
                        }
                        if ui.button(tr("Discard draft")).clicked() {
                            return 3;
                        }
                        0
                    })
                    .inner
                })
                .inner;
            match action {
                1 => {
                    doc.transact(EditLabel::new("Recover draft"), None, |project, _| {
                        *project = draft.clone();
                        Ok(())
                    })?;
                    doc.refresh_assets(false);
                    self.candidate = None;
                }
                2 => {
                    let copy = doc
                        .path()
                        .with_file_name(format!("recovered-{time}.venom.json"));
                    project_file::create(&copy, draft)?;
                    self.discard();
                }
                3 => self.discard(),
                _ => {}
            }
            return Ok(());
        }
        if !doc.dirty() {
            if self.last.is_some() {
                self.discard()
            }
            return Ok(());
        }
        let delay = Duration::from_secs(5);
        ctx.request_repaint_after(delay);
        if self.next.is_some_and(|t| Instant::now() < t) {
            return Ok(());
        }
        self.next = Some(Instant::now() + delay);
        if self.last.as_ref() != Some(doc.project()) {
            local_settings::write(&Self::file(doc)?, &(now(), doc.project()))?;
            self.last = Some(doc.project().clone());
        }
        Ok(())
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl ProducerApp {
    pub(super) fn protect_draft(&mut self, ctx: &egui::Context) {
        if self.allow_close || self.opening_project {
            return;
        }
        if let Some(doc) = &mut self.document {
            let restoring = self.recovery.candidate.is_some();
            if let Err(e) = self.recovery.update(ctx, doc) {
                self.status = Some(Err(e));
            }
            if restoring && self.recovery.candidate.is_none() {
                self.inspector = InspectorPanel::default();
                self.stage.reset_media();
            }
        }
    }
}
