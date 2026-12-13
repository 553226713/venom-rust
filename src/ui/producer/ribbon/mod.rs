mod command;
mod tab;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, StrokeKind, pos2, vec2,
};
use venom::{
    localization::{message, tr},
    model::MediaCue,
    playback::{PlaybackSnapshot, PlaybackState},
    producer::Document,
};

use super::{live_panel::LivePanel, theme};
use tab::RibbonTab;

pub use command::RibbonCommand;

pub struct Ribbon {
    tab: RibbonTab,
    pub show_media: bool,
    pub show_inspector: bool,
    pub show_timeline: bool,
}

impl Default for Ribbon {
    fn default() -> Self {
        Self {
            tab: RibbonTab::default(),
            show_media: true,
            show_inspector: true,
            show_timeline: true,
        }
    }
}

impl Ribbon {
    pub fn show_project_tab(&mut self) {
        self.tab = RibbonTab::Project;
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        document: Option<&Document>,
        position: PlaybackSnapshot,
        selected: Option<&MediaCue>,
        selected_count: usize,
        (enabled, dirty, live): (bool, bool, &LivePanel),
    ) -> Option<RibbonCommand> {
        self.tabs(ui, document, dirty);
        let mut activated = None;
        ui.separator();
        let frame = position.frame;
        let duration = document.map_or(0, |document| document.project().duration_frames());
        let has_project = enabled && document.is_some();
        let undo_hint = document.and_then(Document::undo_label).map(|label| {
            let action = label.render();
            message("Undo {action}", &[("action", &action)])
        });
        let redo_hint = document.and_then(Document::redo_label).map(|label| {
            let action = label.render();
            message("Redo {action}", &[("action", &action)])
        });
        let selected = selected.filter(|cue| {
            document
                .and_then(|doc| doc.project().cue_track(&cue.id))
                .is_some_and(|track| !track.settings.locked)
        });
        ui.horizontal(|ui| match self.tab {
            RibbonTab::Project => {
                commands(
                    ui,
                    tr("File"),
                    &[
                        (RibbonCommand::New, enabled),
                        (RibbonCommand::Open, enabled),
                        (RibbonCommand::Save, has_project && dirty),
                        (RibbonCommand::Home, has_project),
                    ],
                    &mut activated,
                );
                ui.separator();
                commands(
                    ui,
                    tr("Checks"),
                    &[(RibbonCommand::Validate, has_project)],
                    &mut activated,
                );
                ui.separator();
                commands(
                    ui,
                    tr("Delivery"),
                    &[(RibbonCommand::Publish, has_project)],
                    &mut activated,
                );
                ui.separator();
                commands(
                    ui,
                    tr("Preferences"),
                    &[(RibbonCommand::Settings, enabled)],
                    &mut activated,
                );
            }
            RibbonTab::Edit => {
                commands(
                    ui,
                    tr("Media"),
                    &[(RibbonCommand::Import, has_project)],
                    &mut activated,
                );
                ui.separator();
                commands_with_hints(
                    ui,
                    tr("Edit cue"),
                    &[
                        (
                            RibbonCommand::Split,
                            has_project
                                && selected_count == 1
                                && selected.is_some_and(|cue| {
                                    cue.start_frame < frame && frame < cue.end_frame()
                                }),
                            None,
                        ),
                        (
                            RibbonCommand::DeleteCue,
                            has_project && selected.is_some(),
                            None,
                        ),
                        (
                            RibbonCommand::Undo,
                            has_project && document.is_some_and(Document::can_undo),
                            undo_hint,
                        ),
                        (
                            RibbonCommand::Redo,
                            has_project && document.is_some_and(Document::can_redo),
                            redo_hint,
                        ),
                        (RibbonCommand::History, has_project, None),
                    ],
                    &mut activated,
                );
                ui.separator();
                commands(
                    ui,
                    tr("Tracks"),
                    &[(RibbonCommand::AddTrack, has_project)],
                    &mut activated,
                );
                ui.separator();
                commands(
                    ui,
                    tr("Playhead"),
                    &[
                        (RibbonCommand::First, has_project && frame > 0),
                        (RibbonCommand::Previous, has_project && frame > 0),
                        (
                            RibbonCommand::Next,
                            has_project && frame < duration.saturating_sub(1),
                        ),
                        (
                            RibbonCommand::Last,
                            has_project && frame < duration.saturating_sub(1),
                        ),
                    ],
                    &mut activated,
                );
            }
            RibbonTab::Playback => {
                let can_preview = has_project && duration > 0;
                let playing = position.state == PlaybackState::Playing;
                commands(
                    ui,
                    tr("Stage preview"),
                    &[
                        (
                            RibbonCommand::Play,
                            can_preview
                                && !playing
                                && position.state != PlaybackState::WaitingForGo,
                        ),
                        (RibbonCommand::Pause, can_preview && playing),
                        (
                            RibbonCommand::Stop,
                            can_preview && position.state != PlaybackState::Stopped,
                        ),
                        (RibbonCommand::Go, can_preview),
                    ],
                    &mut activated,
                );
                ui.separator();
                commands(
                    ui,
                    tr("Live playback"),
                    &[
                        if live.active() {
                            (
                                RibbonCommand::LiveResume,
                                live.can_send()
                                    && matches!(
                                        live.state(),
                                        Some(
                                            PlaybackState::Paused
                                                | PlaybackState::Stopped
                                                | PlaybackState::Ended
                                        )
                                    ),
                            )
                        } else {
                            (RibbonCommand::LivePlayback, can_preview)
                        },
                        (
                            RibbonCommand::LivePause,
                            live.can_send() && live.state() == Some(PlaybackState::Playing),
                        ),
                        (RibbonCommand::LiveStop, live.active()),
                        (
                            RibbonCommand::LiveGo,
                            live.can_send()
                                && matches!(
                                    live.state(),
                                    Some(PlaybackState::Playing | PlaybackState::WaitingForGo)
                                ),
                        ),
                        (RibbonCommand::LiveSettings, true),
                    ],
                    &mut activated,
                );
            }
            RibbonTab::Stage => {
                commands(
                    ui,
                    tr("Stage"),
                    &[(RibbonCommand::StageScene, has_project)],
                    &mut activated,
                );
            }
            RibbonTab::View => {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (command, selected) in [
                            (RibbonCommand::MediaPanel, self.show_media),
                            (RibbonCommand::InspectorPanel, self.show_inspector),
                            (RibbonCommand::TimelinePanel, self.show_timeline),
                        ] {
                            if command_button(ui, command, has_project, Some(selected), None)
                                .clicked()
                            {
                                activated = Some(command);
                            }
                        }
                    });
                    ui.label(theme::muted(tr("Docks")).size(11.0));
                });
                ui.separator();
                commands(
                    ui,
                    tr("Workspace"),
                    &[(RibbonCommand::ResetLayout, has_project)],
                    &mut activated,
                );
            }
        });
        activated
    }

    fn tabs(&mut self, ui: &mut egui::Ui, document: Option<&Document>, dirty: bool) {
        ui.horizontal(|ui| {
            ui.set_min_height(34.0);
            ui.label(RichText::new("Venom").font(theme::semibold(21.0)));
            ui.label(theme::muted(tr("Producer")));
            ui.add_space(18.0);
            for tab in RibbonTab::ALL {
                let active = self.tab == tab;
                let response = ui.add(
                    egui::Button::new(
                        RichText::new(tab.label())
                            .font(theme::semibold(13.0))
                            .color(if active { theme::ACCENT } else { theme::TEXT }),
                    )
                    .min_size(vec2(68.0, 32.0))
                    .frame(active),
                );
                if response.clicked() {
                    self.tab = tab;
                }
                if self.tab == tab {
                    let x = response.rect.center().x;
                    let y = response.rect.bottom() - 1.0;
                    ui.painter().line_segment(
                        [pos2(x - 18.0, y), pos2(x + 18.0, y)],
                        Stroke::new(2.0, theme::ACCENT),
                    );
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(document) = document {
                    if dirty {
                        ui.colored_label(theme::WARNING, tr("Unsaved"));
                    }
                    let file = document
                        .path()
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.add(egui::Label::new(theme::muted(file)).truncate())
                        .on_hover_text(document.path().display().to_string());
                }
            });
        });
    }
}

fn commands(
    ui: &mut egui::Ui,
    label: &str,
    items: &[(RibbonCommand, bool)],
    activated: &mut Option<RibbonCommand>,
) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(command, enabled) in items {
                if command_button(ui, command, enabled, None, None).clicked() {
                    *activated = Some(command);
                }
            }
        });
        ui.label(theme::muted(label).size(11.0));
    });
}

fn command_button(
    ui: &mut egui::Ui,
    command: RibbonCommand,
    enabled: bool,
    selected: Option<bool>,
    hint: Option<&str>,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let width = match command {
            RibbonCommand::StageScene => 126.0,
            RibbonCommand::LiveSettings | RibbonCommand::ResetLayout => 95.0,
            RibbonCommand::LivePlayback
            | RibbonCommand::LiveResume
            | RibbonCommand::LivePause
            | RibbonCommand::LiveStop => 78.,
            _ => 65.0,
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, 54.0), Sense::click());
        response.widget_info(|| {
            if let Some(selected) = selected {
                egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, command.label())
            } else {
                egui::WidgetInfo::labeled(egui::Role::Button, enabled, command.label())
            }
        });
        let visuals = ui.style().interact(&response);
        if enabled && selected == Some(true) {
            ui.painter().rect(
                rect,
                5,
                ui.visuals().selection.bg_fill,
                ui.visuals().selection.stroke,
                StrokeKind::Inside,
            );
        } else if response.hovered() || response.has_focus() || response.is_pointer_button_down_on()
        {
            ui.painter().rect(
                rect,
                5,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                StrokeKind::Inside,
            );
        }
        let icon_color = if enabled && selected != Some(false) {
            theme::ACCENT
        } else {
            theme::MUTED
        };
        command.icon(
            ui.painter(),
            pos2(rect.center().x, rect.top() + 16.0),
            icon_color,
        );
        let color = if enabled {
            theme::TEXT
        } else {
            Color32::from_rgb(139, 148, 161)
        };
        ui.painter().text(
            pos2(rect.center().x, rect.bottom() - 6.0),
            Align2::CENTER_BOTTOM,
            command.label(),
            FontId::proportional(12.0),
            color,
        );
        response
    })
    .inner
    .on_hover_text(hint.unwrap_or_else(|| command.hint()))
}

fn commands_with_hints(
    ui: &mut egui::Ui,
    label: &str,
    items: &[(RibbonCommand, bool, Option<String>)],
    activated: &mut Option<RibbonCommand>,
) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (command, enabled, hint) in items {
                if command_button(ui, *command, *enabled, None, hint.as_deref()).clicked() {
                    *activated = Some(*command);
                }
            }
        });
        ui.label(theme::muted(label).size(11.0));
    });
}
