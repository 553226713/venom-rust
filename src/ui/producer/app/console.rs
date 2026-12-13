use std::{collections::VecDeque, time::Instant};

use eframe::egui;
use venom::localization::{message, tr};

use super::{ProducerApp, theme};

const LIMIT: usize = 500;

#[derive(Default)]
pub(super) struct Console {
    open: bool,
    errors_only: bool,
    started: Option<Instant>,
    entries: VecDeque<(bool, String)>,
    last_live: Option<String>,
    latest: Option<(bool, String)>,
}

impl Console {
    pub(super) fn reset_message(&mut self) {
        self.latest = None;
    }

    fn record(&mut self, error: bool, source: &str, text: &str) {
        let seconds = self
            .started
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs();
        let line = format!(
            "{:02}:{:02}:{:02}  [{}]  {}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60,
            source,
            text
        );
        if self.entries.len() == LIMIT {
            self.entries.pop_front();
        }
        self.entries.push_back((error, line));
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(theme::title(tr("Console")));
            ui.checkbox(&mut self.errors_only, tr("Errors only"));
            if ui.button(tr("Copy log")).clicked() {
                ui.ctx().copy_text(
                    self.entries
                        .iter()
                        .filter(|(error, _)| !self.errors_only || *error)
                        .map(|(_, line)| line.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            if ui.button(tr("Clear")).clicked() {
                self.entries.clear();
                self.latest = None;
            }
            ui.weak(tr("Time since launch"));
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (error, line) in &self.entries {
                    if self.errors_only && !error {
                        continue;
                    }
                    ui.add(
                        egui::Label::new(egui::RichText::new(line).color(if *error {
                            theme::ERROR
                        } else {
                            theme::TEXT
                        }))
                        .wrap()
                        .selectable(true),
                    );
                }
            });
    }
}

impl ProducerApp {
    pub(super) fn show_status(&mut self, ui: &mut egui::Ui) {
        let console = &mut self.console;
        console.started.get_or_insert_with(Instant::now);
        if let Some(status) = self.status.take() {
            let (error, text) = match status {
                Ok(s) => (false, tr(&s).to_owned()),
                Err(e) => (true, tr(&e.to_string()).to_owned()),
            };
            console.record(error, tr("Project"), &text);
            console.latest = Some((error, text));
        }
        if let Some(error) = self.live.take_start_error() {
            console.record(true, tr("Live playback"), &error);
            console.latest = Some((true, error));
        }
        let live = self.live.summary().to_owned();
        let live = live.as_str();
        let problem = self.live.problem().is_some();
        if console.last_live.as_deref() != Some(live) {
            console.record(problem, tr("Live playback"), live);
            console.last_live = Some(live.to_owned());
        }
        egui::Panel::bottom("status")
            .exact_size(29.)
            .frame(theme::panel(theme::BAR, 12, 3))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let count = console.entries.iter().filter(|(error, _)| *error).count();
                    let label = if count == 0 {
                        tr("Console").to_owned()
                    } else {
                        message("Console · {count} errors", &[("count", &count)])
                    };
                    ui.toggle_value(&mut console.open, label);
                    ui.separator();
                    let color = if problem {
                        theme::ERROR
                    } else if !self.live.active() {
                        theme::MUTED
                    } else if self.live.state() == Some(super::PlaybackState::Playing) {
                        theme::GOOD
                    } else {
                        theme::WARNING
                    };
                    let summary = if problem {
                        tr("Live error").to_owned()
                    } else if let Some(time) = self.live.timecode() {
                        format!("{live}  {time}")
                    } else {
                        live.to_owned()
                    };
                    if ui
                        .button(egui::RichText::new(summary).color(color))
                        .on_hover_text(live)
                        .clicked()
                    {
                        if problem {
                            console.open = true;
                            console.errors_only = false;
                        } else {
                            self.live.open = true;
                        }
                    }
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.available_width() > 540.
                            && let Some(doc) = &self.document
                        {
                            let p = doc.project();
                            ui.label(theme::muted(message(
                                "{assets} assets · {tracks} tracks · {outputs} outputs",
                                &[
                                    ("assets", &p.assets.len()),
                                    ("tracks", &p.layers.len()),
                                    ("outputs", &p.stage.outputs.len()),
                                ],
                            )));
                            ui.separator();
                        }
                        let (text, color) = if self.job.is_some() || self.save_job.is_some() {
                            ui.spinner();
                            (
                                if self.job.is_some() {
                                    tr("Working…")
                                } else {
                                    tr("Saving…")
                                },
                                theme::ACCENT,
                            )
                        } else if problem {
                            (live, theme::ERROR)
                        } else if let Some((error, text)) = &console.latest {
                            (
                                text.as_str(),
                                if *error { theme::ERROR } else { theme::TEXT },
                            )
                        } else {
                            (tr("Ready"), theme::MUTED)
                        };
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(text).color(color)).truncate(),
                            )
                            .on_hover_text(text);
                        });
                    });
                });
            });
        if console.open {
            let max = (ui.available_height() * 0.45).max(90.);
            egui::Panel::bottom("console")
                .resizable(true)
                .default_size(160.)
                .size_range(90. ..=max)
                .frame(theme::panel(theme::PANEL, 12, 5))
                .show(ui, |ui| console.draw(ui));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_recent_events_when_the_status_message_is_reset() {
        let mut console = Console::default();
        console.record(true, "Live", "old failure");
        for _ in 0..LIMIT {
            console.record(false, "Project", "saved");
        }
        console.latest = Some((true, "failure".into()));
        console.reset_message();
        assert!(console.latest.is_none());
        assert_eq!(console.entries.len(), LIMIT);
        assert!(console.entries.iter().all(|(error, _)| !error));
    }
}
