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
        let Some(mut document) = self.document.clone() else {
            return;
        };
        let bindings = match self.stage.prepare_binding_save(document.project()) {
            Ok(bindings) => bindings,
            Err(error) => {
                self.after_save = None;
                self.status = Some(Err(error));
                return;
            }
        };
        let pending = bindings.clone();
        self.start(ctx, move || {
            let result = (|| {
                if document.dirty() {
                    document.save()?;
                }
                if let Some(bindings) = bindings {
                    bindings.persist()?;
                }
                Ok(tr("Project saved").into())
            })();
            (Some(document), result)
        });
        if self.job.is_some() {
            self.pending_binding_save = pending;
        }
    }
}
