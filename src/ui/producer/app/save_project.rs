use std::{sync::mpsc, thread};

use eframe::egui;
use venom::localization::tr;

use super::ProducerApp;

impl ProducerApp {
    pub(super) fn project_dirty(&self) -> bool {
        self.document.as_ref().is_some_and(|document| {
            document.dirty() || self.stage.unsaved_routing(document.project())
        })
    }

    pub(super) fn save(&mut self, ctx: &egui::Context) {
        if self.job.is_some() || self.save_job.is_some() {
            return;
        }
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let project = document.project().clone();
        let path = document.path().to_path_buf();
        let bindings = match self.stage.prepare_binding_save(&project) {
            Ok(bindings) => bindings,
            Err(error) => {
                self.after_save = None;
                self.status = Some(Err(error));
                return;
            }
        };
        let pending = bindings.clone();
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        match thread::Builder::new()
            .name("producer-save".into())
            .spawn(move || {
                let result = (|| {
                    let backup_error = super::backups::preserve(&path).err();
                    venom::project_file::save(&path, &project)?;
                    if let Some(bindings) = bindings {
                        bindings.persist()?;
                    }
                    Ok(if let Some(e) = backup_error {
                        venom::localization::message(
                            "Project saved · backup failed: {error}",
                            &[("error", &e)],
                        )
                    } else {
                        tr("Project saved").into()
                    })
                })();
                let _ = sender.send((Some(project), result));
                ctx.request_repaint();
            }) {
            Ok(_) => {
                self.save_job = Some(receiver);
                self.pending_binding_save = pending;
                self.status = None;
            }
            Err(error) => {
                self.after_save = None;
                self.status = Some(Err(error));
            }
        }
    }
}
