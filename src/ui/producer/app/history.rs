use eframe::egui;
use venom::{
    localization::{message, tr},
    playback::PlaybackCommand,
    producer::{HistoryDirection, HistoryOutcome},
};

use super::ProducerApp;

impl ProducerApp {
    pub(super) fn history_step(&mut self, direction: HistoryDirection) {
        self.preview_command(PlaybackCommand::Pause);
        let outcome = match direction {
            HistoryDirection::Undo => self.document.as_mut().and_then(|document| document.undo()),
            HistoryDirection::Redo => self.document.as_mut().and_then(|document| document.redo()),
        };
        let Some(outcome) = outcome else {
            self.status = Some(Ok(tr(match direction {
                HistoryDirection::Undo => "Nothing to undo",
                HistoryDirection::Redo => "Nothing to redo",
            })
            .into()));
            return;
        };
        self.finish_history_change(outcome);
    }

    pub(super) fn show_history(&mut self, ctx: &egui::Context) {
        if !self.history_open {
            return;
        }
        let Some((items, current, base)) = self.document.as_ref().map(|document| {
            (
                document.history_items(),
                document.history_current_index(),
                document.history_base_index(),
            )
        }) else {
            self.history_open = false;
            return;
        };

        let mut open = self.history_open;
        let mut jump = None;
        egui::Window::new(tr("Edit history"))
            .open(&mut open)
            .default_width(340.0)
            .default_height(420.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(tr("Click a step to move the document to that revision."));
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let base_label = if base == 0 {
                            tr("Initial state")
                        } else {
                            tr("Oldest retained state")
                        };
                        if ui.selectable_label(current == base, base_label).clicked() {
                            jump = Some(base);
                        }
                        for item in &items {
                            let label = message(
                                "{index}. {action}",
                                &[("index", &item.index), ("action", &item.label.render())],
                            );
                            if ui.selectable_label(current == item.index, label).clicked() {
                                jump = Some(item.index);
                            }
                        }
                    });
            });
        self.history_open = open;

        if let Some(index) = jump
            && let Some(outcome) = self
                .document
                .as_mut()
                .and_then(|document| document.goto_history(index))
        {
            self.finish_history_change(outcome);
        }
    }

    fn finish_history_change(&mut self, outcome: HistoryOutcome) {
        if let Some(document) = &self.document {
            self.position = self.transport.snapshot(document.project());
            self.selection.reconcile(document.project());
            self.timeline_view.reconcile(document.project());
        }
        let frame = self.position.frame;
        let last = self
            .document
            .as_ref()
            .map_or(0, |document| document.project().duration_frames())
            .saturating_sub(1);
        if frame > last {
            self.preview_command(PlaybackCommand::Seek(last));
        }
        let template = match outcome.direction {
            HistoryDirection::Undo => "Undo {action}",
            HistoryDirection::Redo => "Redo {action}",
        };
        self.status = Some(Ok(message(
            template,
            &[("action", &outcome.label.render())],
        )));
    }
}
