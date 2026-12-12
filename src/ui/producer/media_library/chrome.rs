use eframe::egui::{self, Align, Layout, RichText, vec2};
use venom::{
    localization::{message, tr},
    producer::Document,
};

use super::{FolderFilter, MediaAction, MediaFilter, MediaLibrary, MediaSort, theme};
use crate::media_import_progress::MediaImportProgress;

impl MediaLibrary {
    pub(super) fn chrome(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        enabled: bool,
        importing: Option<&MediaImportProgress>,
        actions: &mut Vec<MediaAction>,
    ) {
        self.header(ui, document, enabled, actions);
        if let Some(progress) = importing {
            self.import_progress(ui, progress, actions);
        }
        self.search(ui);
        self.filters(ui);
        self.folder_row(ui, document, enabled, actions);
    }

    fn header(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        enabled: bool,
        actions: &mut Vec<MediaAction>,
    ) {
        ui.horizontal(|ui| {
            ui.label(theme::title(tr("Media library")));
            ui.label(theme::mono(format!(
                "· {}",
                document.project().assets.len()
            )));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let import = egui::Button::new(
                    RichText::new(tr("Import"))
                        .font(theme::semibold(12.0))
                        .color(egui::Color32::from_rgb(12, 27, 43)),
                )
                .fill(theme::ACCENT)
                .min_size(vec2(70.0, 28.0));
                if ui.add_enabled(enabled, import).clicked() {
                    actions.push(MediaAction::Import);
                }
            });
        });
    }

    fn import_progress(
        &mut self,
        ui: &mut egui::Ui,
        progress: &MediaImportProgress,
        actions: &mut Vec<MediaAction>,
    ) {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(message(
                "Importing {current} of {total}",
                &[("current", &progress.current), ("total", &progress.total)],
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button(tr("Cancel")).clicked() {
                    actions.push(MediaAction::CancelImport);
                }
            });
        });
        if let Some(source) = &progress.source {
            let name = source
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_else(|| source.to_str().unwrap_or_default());
            ui.label(theme::muted(name))
                .on_hover_text(source.display().to_string());
        }
        ui.add(
            egui::ProgressBar::new(progress.fraction())
                .desired_width(ui.available_width())
                .show_percentage(),
        );
    }

    fn search(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(tr("Search media"))
                .desired_width(ui.available_width()),
        );
    }

    fn filters(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (filter, label) in [
                (MediaFilter::All, tr("All")),
                (MediaFilter::Video, tr("Video")),
                (MediaFilter::Image, tr("Image")),
                (MediaFilter::Issues, tr("Issues")),
                (MediaFilter::Unused, tr("Unused")),
            ] {
                ui.selectable_value(&mut self.filter, filter, label);
            }
        });
    }

    fn folder_row(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        enabled: bool,
        actions: &mut Vec<MediaAction>,
    ) {
        let selected_folder = match &self.folder {
            FolderFilter::Folder(id) => document
                .project()
                .asset_folder(id)
                .map(|folder| (folder.id.clone(), folder.name.clone())),
            _ => None,
        };
        let has_external = document.project().assets.iter().any(|asset| !asset.managed);

        ui.horizontal(|ui| {
            let selected = match &self.folder {
                FolderFilter::All => tr("All folders"),
                FolderFilter::Uncategorized => tr("Uncategorized"),
                FolderFilter::Folder(id) => document
                    .project()
                    .asset_folder(id)
                    .map_or(tr("All folders"), |folder| folder.name.as_str()),
            };
            egui::ComboBox::from_id_salt("media-folder-filter")
                .selected_text(selected)
                .width((ui.available_width() - 92.0).clamp(90.0, 180.0))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.folder, FolderFilter::All, tr("All folders"));
                    ui.selectable_value(
                        &mut self.folder,
                        FolderFilter::Uncategorized,
                        tr("Uncategorized"),
                    );
                    for folder in &document.project().asset_folders {
                        ui.selectable_value(
                            &mut self.folder,
                            FolderFilter::Folder(folder.id.clone()),
                            &folder.name,
                        );
                    }
                });
            if ui
                .add_enabled(enabled, egui::Button::new("+"))
                .on_hover_text(tr("New folder"))
                .clicked()
            {
                self.folders.begin_create();
            }
            ui.menu_button("...", |ui| {
                if ui.button(tr("Paste")).clicked() {
                    actions.push(MediaAction::Paste);
                    ui.close();
                }
                if ui.button(tr("Verify media")).clicked() {
                    actions.push(MediaAction::Verify);
                    ui.close();
                }
                if has_external && ui.button(tr("Collect media")).clicked() {
                    actions.push(MediaAction::Collect);
                    ui.close();
                }
                if ui.button(tr("Clean unused")).clicked() {
                    actions.push(MediaAction::Clean);
                    ui.close();
                }
                if ui.button(tr("Publish revision")).clicked() {
                    actions.push(MediaAction::Publish);
                    ui.close();
                }

                ui.separator();
                ui.menu_button(tr("Sort"), |ui| {
                    for (sort, label) in [
                        (MediaSort::Name, tr("Name")),
                        (MediaSort::Size, tr("Size")),
                        (MediaSort::Duration, tr("Duration")),
                    ] {
                        if ui.selectable_label(self.sort == sort, label).clicked() {
                            self.sort = sort;
                            ui.close();
                        }
                    }
                });

                ui.separator();
                if ui.button(tr("New folder")).clicked() {
                    self.folders.begin_create();
                    ui.close();
                }
                if let Some((id, name)) = &selected_folder {
                    if ui.button(tr("Rename folder")).clicked() {
                        self.folders.begin_rename(id.clone(), name.clone());
                        ui.close();
                    }
                    if ui.button(tr("Delete folder")).clicked() {
                        actions.push(MediaAction::DeleteFolder(id.clone()));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(tr("Tools"));
        });

        let folder_id = match &self.folder {
            FolderFilter::Folder(id) => Some(id.as_str()),
            _ => None,
        };
        self.folders.draw(ui, folder_id, enabled, actions);
    }
}
