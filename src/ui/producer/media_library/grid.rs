use eframe::egui::{self, RichText};
use venom::{
    asset_manager::ProjectAssetStore, localization::tr, model::ProjectAsset, producer::Document,
    project_file,
};

use super::{
    FolderFilter, MediaAction, MediaFilter, MediaLibrary, theme,
    tile::{Tile, draw_tile},
};

const TILE_HEIGHT: f32 = 112.0;
const TILE_GAP: f32 = 7.0;

impl MediaLibrary {
    pub(super) fn draw_grid(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        filtered: &[&ProjectAsset],
        enabled: bool,
        actions: &mut Vec<MediaAction>,
    ) {
        if filtered.is_empty() {
            self.empty_state(ui, document, enabled, actions);
            return;
        }

        let columns = ((ui.available_width() + TILE_GAP) / (114.0 + TILE_GAP))
            .floor()
            .max(1.0) as usize;
        let mut scroll = egui::ScrollArea::vertical()
            .max_height(ui.available_height().max(60.0))
            .id_salt("media_tiles");
        if let Some(reveal) = self.reveal.take()
            && let Some(index) = filtered.iter().position(|asset| asset.id == reveal)
        {
            scroll = scroll.vertical_scroll_offset(
                (index / columns) as f32 * (TILE_HEIGHT + ui.spacing().item_spacing.y),
            );
        }

        let store = ProjectAssetStore::new(document.path()).ok();
        scroll.show_rows(
            ui,
            TILE_HEIGHT,
            filtered.len().div_ceil(columns),
            |ui, rows| {
                let tile_width = ((ui.available_width()
                    - TILE_GAP * columns.saturating_sub(1) as f32)
                    / columns as f32)
                    .max(1.0);
                for row in rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = TILE_GAP;
                        for &asset in filtered.iter().skip(row * columns).take(columns) {
                            let Some(status) = document.asset_status(&asset.id) else {
                                continue;
                            };
                            let path = project_file::asset_path(document.path(), asset);
                            let poster_path = store.as_ref().and_then(|store| {
                                asset
                                    .content
                                    .content_id()
                                    .and_then(|id| store.poster_path(id).ok())
                            });
                            let clicked = draw_tile(
                                ui,
                                &mut self.posters,
                                Tile {
                                    asset,
                                    status: &status,
                                    path: &path,
                                    poster_path: poster_path.as_deref(),
                                    selected: self.selected.contains(&asset.id),
                                    enabled,
                                    width: tile_width,
                                },
                                actions,
                            );
                            if clicked {
                                self.select(ui, filtered, &asset.id);
                            }
                        }
                    });
                }
            },
        );
    }

    fn empty_state(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        enabled: bool,
        actions: &mut Vec<MediaAction>,
    ) {
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(theme::BAR)
            .stroke(egui::Stroke::new(1.0, theme::BORDER))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("+")
                            .font(theme::semibold(28.0))
                            .color(theme::MUTED),
                    );
                    ui.add_space(4.0);
                    if document.project().assets.is_empty() {
                        ui.label(theme::muted(tr(
                            "Import media, then drag a thumbnail onto a track.",
                        )));
                        ui.add_space(8.0);
                        if ui
                            .add_enabled(enabled, egui::Button::new(tr("Import media")))
                            .clicked()
                        {
                            actions.push(MediaAction::Import);
                        }
                    } else {
                        ui.label(theme::muted(tr("No matching media.")));
                        ui.add_space(8.0);
                        if ui.button(tr("Clear filters")).clicked() {
                            self.query.clear();
                            self.filter = MediaFilter::All;
                            self.folder = FolderFilter::All;
                        }
                    }
                });
            });
    }
}
