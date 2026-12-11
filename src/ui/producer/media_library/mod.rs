mod action;
mod drag;
mod posters;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Rect, Sense, Stroke, StrokeKind, pos2, vec2,
};
use venom::localization::tr;
use venom::{model::ProjectAsset, producer::Document, project_file};

use super::theme;
pub use action::MediaAction;
pub use drag::MediaDrag;
use posters::Posters;

const TILE_HEIGHT: f32 = 92.0;
const TILE_GAP: f32 = 7.0;

#[derive(Default)]
pub struct MediaLibrary {
    selected: Option<String>,
    query: String,
    rename: Option<String>,
    reveal: bool,
    posters: Posters,
}

impl MediaLibrary {
    pub fn reveal(&mut self, id: String) {
        self.selected = Some(id);
        self.query.clear();
        self.rename = None;
        self.reveal = true;
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        enabled: bool,
    ) -> Option<MediaAction> {
        let mut command = None;
        ui.horizontal(|ui| {
            ui.label(theme::title(tr("Media library")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(enabled, egui::Button::new(tr("Import…")))
                    .clicked()
                {
                    command = Some(MediaAction::Import);
                }
            });
        });
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(enabled, egui::Button::new(tr("Paste")))
                    .on_hover_text(tr("Paste copied media into this show"))
                    .clicked()
                {
                    self.query.clear();
                    command = Some(MediaAction::Paste);
                }
                let search_margin = egui::Margin::symmetric(4, 2);
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(tr("Search media"))
                        .margin(search_margin)
                        .desired_width((ui.available_width() - search_margin.sum().x).max(40.0)),
                );
            });
        });
        let query = self.query.trim().to_lowercase();
        let filtered: Vec<_> = document
            .project()
            .assets
            .iter()
            .filter(|asset| {
                asset.name.to_lowercase().contains(&query)
                    || asset.display_name().to_lowercase().contains(&query)
            })
            .collect();
        let selected = self.selected.as_deref().and_then(|id| {
            document
                .project()
                .assets
                .iter()
                .find(|asset| asset.id == id)
        });
        if filtered.is_empty() {
            let hint = if document.project().assets.is_empty() {
                tr("Import media, then drag a thumbnail onto a track.")
            } else {
                tr("No matching media.")
            };
            ui.label(theme::muted(hint));
        }

        self.posters.collect(ui.ctx());
        let columns = ((ui.available_width() + TILE_GAP) / (82.0 + TILE_GAP))
            .floor()
            .max(1.0) as usize;
        let reserved = if self.rename.is_some() {
            153.0
        } else if selected.is_some() {
            87.0
        } else {
            0.0
        };
        let mut scroll = egui::ScrollArea::vertical()
            .max_height((ui.available_height() - reserved).max(40.0))
            .id_salt("media_tiles");
        if std::mem::take(&mut self.reveal)
            && let Some(index) = filtered
                .iter()
                .position(|asset| self.selected.as_ref() == Some(&asset.id))
        {
            scroll = scroll.vertical_scroll_offset(
                (index / columns) as f32 * (TILE_HEIGHT + ui.spacing().item_spacing.y),
            );
        }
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
                            if self.tile(ui, document, asset, tile_width, enabled, &mut command) {
                                self.selected = Some(asset.id.clone());
                                self.rename = None;
                            }
                        }
                    });
                }
            },
        );
        let selected = self.selected.as_deref().and_then(|id| {
            document
                .project()
                .assets
                .iter()
                .find(|asset| asset.id == id)
        });
        if let Some(asset) = selected {
            ui.separator();
            ui.add(
                egui::Label::new(
                    egui::RichText::new(asset.display_name()).font(theme::semibold(13.0)),
                )
                .truncate(),
            )
            .on_hover_text(
                project_file::asset_path(document.path(), asset)
                    .display()
                    .to_string(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        enabled && !document.asset_missing(&asset.id),
                        egui::Button::new(tr("Append cue")),
                    )
                    .on_hover_text(tr("Append to the end of the first track"))
                    .clicked()
                {
                    command = Some(MediaAction::Append(asset.id.clone()));
                }
                if ui
                    .add_enabled(enabled, egui::Button::new(tr("Locate…")))
                    .clicked()
                {
                    command = Some(MediaAction::Relink(asset.id.clone()));
                }
                if ui
                    .add_enabled(enabled, egui::Button::new(tr("Rename…")))
                    .clicked()
                {
                    self.rename = Some(asset.display_name().into_owned());
                }
            });
            if let Some(name) = &mut self.rename {
                ui.add(
                    egui::TextEdit::singleline(name)
                        .hint_text(tr("Media name"))
                        .desired_width(ui.available_width()),
                );
                let close = ui
                    .horizontal(|ui| {
                        if ui
                            .add_enabled(
                                enabled && !name.trim().is_empty(),
                                egui::Button::new(tr("Save name")),
                            )
                            .clicked()
                        {
                            command = Some(MediaAction::Rename {
                                id: asset.id.clone(),
                                name: name.clone(),
                            });
                        }
                        ui.button(tr("Cancel")).clicked()
                            || matches!(command, Some(MediaAction::Rename { .. }))
                    })
                    .inner;
                if close {
                    self.rename = None;
                }
            }
        }
        command
    }

    fn tile(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        asset: &ProjectAsset,
        width: f32,
        enabled: bool,
        command: &mut Option<MediaAction>,
    ) -> bool {
        let path = project_file::asset_path(document.path(), asset);
        let missing = document.asset_missing(&asset.id);
        let name = asset.display_name();
        let selected = self.selected.as_deref() == Some(&asset.id);
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, TILE_HEIGHT), Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, &name)
        });
        if enabled && !missing {
            response.dnd_set_drag_payload(MediaDrag {
                id: asset.id.clone(),
            });
        }
        response.context_menu(|ui| {
            if ui
                .add_enabled(enabled && !missing, egui::Button::new(tr("Copy media")))
                .clicked()
            {
                *command = Some(MediaAction::Copy(asset.id.clone()));
                ui.close();
            }
        });
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 5, theme::CARD);
        let poster = Rect::from_min_max(
            rect.min + vec2(4.0, 4.0),
            pos2(rect.right() - 4.0, rect.bottom() - 25.0),
        );
        painter.rect_filled(poster, 2, theme::BACKGROUND);
        if !missing && let Some(texture) = self.posters.texture(ui.ctx(), asset, &path) {
            let size = texture.resolution_vec2();
            let fit = (poster.width() / size.x).min(poster.height() / size.y);
            painter.image(
                texture.id(),
                Align2::CENTER_CENTER.align_size_within_rect(size * fit, poster),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            let format = if missing {
                tr("Missing").into()
            } else {
                asset
                    .source
                    .extension()
                    .map(|ext| ext.to_string_lossy().to_uppercase())
                    .unwrap_or_else(|| tr("MEDIA").into())
            };
            painter.text(
                poster.center(),
                Align2::CENTER_CENTER,
                format,
                FontId::monospace(11.0),
                if missing { theme::ERROR } else { theme::MUTED },
            );
        }
        let caption = egui::WidgetText::from(name.as_ref()).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (width - 12.0).max(0.0),
            egui::TextStyle::Body,
        );
        painter.galley(
            pos2(rect.left() + 6.0, rect.bottom() - caption.size().y - 4.0),
            caption,
            theme::TEXT,
        );
        painter.rect_stroke(
            rect,
            5,
            Stroke::new(
                1.0,
                if selected || response.hovered() {
                    theme::ACCENT
                } else {
                    theme::BORDER
                },
            ),
            StrokeKind::Inside,
        );
        response
            .on_hover_text(format!("{}\n{}", asset.name, path.display()))
            .clicked()
    }
}
