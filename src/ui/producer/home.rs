use std::path::PathBuf;

use eframe::egui;
use venom::localization::tr;

use super::{recent_project::RecentProject, theme};

pub enum HomeAction {
    New,
    Browse,
    Open(PathBuf),
    Remove(PathBuf),
}

impl HomeAction {
    pub fn draw(ui: &mut egui::Ui, history: &[RecentProject], enabled: bool) -> Option<Self> {
        let mut action = None;
        let width = ui.available_width().min(960.0);
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Projects")).font(theme::semibold(34.0)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled_ui(enabled, |ui| {
                                if ui.add(theme::primary(tr("New project…"))).clicked() {
                                    action = Some(Self::New);
                                }
                                if ui.button(tr("Open project…")).clicked() {
                                    action = Some(Self::Browse);
                                }
                            });
                        });
                    });
                    ui.add_space(22.0);
                    ui.label(theme::title(tr("Recent projects")));
                    ui.add_space(5.0);
                    ui.add_enabled_ui(enabled, |ui| {
                        if history.is_empty() {
                            theme::card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(theme::muted(tr("Projects you open will appear here.")));
                            });
                        }
                        egui::ScrollArea::vertical()
                            .id_salt("recent-projects")
                            .show(ui, |ui| {
                                for entry in history {
                                    ui.push_id(&entry.path, |ui| {
                                        theme::card().show(ui, |ui| {
                                            if let Some(row) = Self::row(ui, entry, enabled) {
                                                action = Some(row);
                                            }
                                        });
                                    });
                                }
                            });
                    });
                },
            );
        });
        action
    }
    fn row(ui: &mut egui::Ui, entry: &RecentProject, enabled: bool) -> Option<Self> {
        ui.horizontal(|ui| {
            let path = entry.path.display().to_string();
            let size = egui::vec2((ui.available_width() - 152.0).max(120.0), 43.0);
            let contents =
                ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_min_size(size);
                    ui.add(egui::Label::new(theme::title(&entry.name)).truncate());
                    ui.add(egui::Label::new(theme::muted(&path)).truncate());
                });
            let open = ui.interact(
                contents.response.rect,
                ui.scope_id().with("open-recent"),
                egui::Sense::click(),
            );
            open.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, enabled, &entry.name)
            });
            let open = open
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(path);
            let remove = ui
                .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.button(tr("Remove"))
                        .on_hover_text(tr("Remove from recent projects"))
                        .clicked()
                })
                .inner;
            if remove {
                Some(Self::Remove(entry.path.clone()))
            } else if open.clicked() {
                Some(Self::Open(entry.path.clone()))
            } else {
                None
            }
        })
        .inner
    }
}
