use eframe::egui;

use super::ProducerApp;

impl ProducerApp {
    pub(super) fn show_playback_panels(&mut self, ctx: &egui::Context) {
        let document = self.document.as_ref().filter(|_| self.job.is_none());
        let unsaved_routing = document.is_some_and(|doc| self.stage.unsaved_routing(doc.project()));
        self.live.draw(ctx, document, unsaved_routing);
    }
}
