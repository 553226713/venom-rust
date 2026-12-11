use eframe::egui;

use venom::playback::PlaybackCommand;

use super::ProducerApp;

impl ProducerApp {
    pub(super) fn show_playback_panels(&mut self, ctx: &egui::Context) {
        if self.job.is_none()
            && self.sections.open
            && let Some(document) = &mut self.document
        {
            let (edit, command) = self.sections.show(
                ctx,
                document.project(),
                self.position.frame,
                &mut self.section_error,
            );
            if let Some(edit) = edit {
                self.preview_command(PlaybackCommand::Pause);
                if let Some(document) = &mut self.document
                    && let Err(error) = document.edit_section(edit)
                {
                    self.section_error = Some(error.to_string());
                }
            }
            if let Some(command) = command {
                self.stage.show_preview();
                self.preview_command(command);
            }
        }
        let document = self.document.as_ref().filter(|_| self.job.is_none());
        let unsaved_routing = document.is_some_and(|doc| self.stage.unsaved_routing(doc.project()));
        self.live.draw(ctx, document, unsaved_routing);
    }
}
