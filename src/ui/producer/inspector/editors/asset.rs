use eframe::egui::{self, Ui};
use venom::{
    asset_manager::{AssetHealth, AssetStatus},
    localization::{message, tr},
    model::{Project, ProjectAsset},
    project_file,
};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    media_library::{MediaAction, format},
    selection::{Selection, SelectionTarget},
    theme,
};

#[derive(Default)]
pub struct AssetEditor {
    identity: Option<String>,
    original: Option<ProjectAsset>,
    name: String,
    tags: String,
    folder: Option<String>,
}

impl AssetEditor {
    fn target<'a>(&self, selection: &Selection, project: &'a Project) -> Option<&'a ProjectAsset> {
        let Some(SelectionTarget::Asset(id)) = selection.primary() else {
            return None;
        };
        project.asset(id)
    }
}

impl PropertyEditor for AssetEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Asset(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(asset) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        InspectorSummary {
            kind: tr("MEDIA"),
            title: asset.display_name().into_owned(),
            subtitle: asset.content.extension().unwrap_or("media").to_uppercase(),
            color: if asset.is_video() {
                theme::ACCENT
            } else if asset.is_image() {
                theme::GOOD
            } else {
                theme::WARNING
            },
            badges: if asset.is_playable() {
                Vec::new()
            } else {
                vec![format!("242,189,116|{}", tr("Not playable"))]
            },
        }
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        selection: &Selection,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    ) {
        let project = ctx.project();
        let Some(asset) = self.target(selection, project).cloned() else {
            return;
        };
        let status = ctx.document.asset_status(&asset.id);
        if self.identity.as_deref() != Some(asset.id.as_str())
            || self.original.as_ref() != Some(&asset)
        {
            self.identity = Some(asset.id.clone());
            self.original = Some(asset.clone());
            self.name = asset.display_name().into_owned();
            self.tags = asset.tags.iter().cloned().collect::<Vec<_>>().join(", ");
            self.folder = asset.folder_id.clone();
        }

        let height = if ctx.poster.is_some() { 124.0 } else { 84.0 };
        let poster = ctx.poster;
        preview::card(ui, height, |_, painter, rect| {
            if let Some(texture) = poster {
                let size = texture.resolution_vec2();
                let fit = (rect.width() / size.x).min(rect.height() / size.y);
                painter.image(
                    texture.id(),
                    egui::Align2::CENTER_CENTER.align_size_within_rect(size * fit, rect),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                let strip = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), rect.bottom() - 23.0),
                    rect.right_bottom(),
                );
                painter.rect_filled(strip, 2, egui::Color32::from_black_alpha(190));
                painter.text(
                    strip.left_center() + egui::vec2(5.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    asset.display_name(),
                    theme::semibold(11.0),
                    theme::TEXT,
                );
            } else {
                painter.text(
                    rect.left_top(),
                    egui::Align2::LEFT_TOP,
                    asset.content.extension().unwrap_or("media").to_uppercase(),
                    theme::semibold(10.0),
                    theme::ACCENT,
                );
                painter.text(
                    rect.left_top() + egui::vec2(0.0, 19.0),
                    egui::Align2::LEFT_TOP,
                    asset.display_name(),
                    theme::semibold(12.0),
                    theme::TEXT,
                );
                let detail = match (asset.metadata.width, asset.metadata.height) {
                    (Some(width), Some(height)) => format!("{width} × {height} px"),
                    _ if asset.is_playable() => tr("Media").to_owned(),
                    _ => tr("Attachment").to_owned(),
                };
                painter.text(
                    rect.left_bottom(),
                    egui::Align2::LEFT_BOTTOM,
                    detail,
                    egui::FontId::monospace(10.5),
                    theme::MUTED,
                );
            }
        });

        if let Some(status) = &status {
            let (label, color) = health_label(status.health);
            ui.horizontal(|ui| {
                ui.label(field::badge(label, color));
                if let Some(detail) = &status.detail {
                    ui.label(theme::muted(detail));
                }
                if !status.cue_ids.is_empty() {
                    ui.label(theme::muted(message(
                        "Used by {count} cue(s)",
                        &[("count", &status.cue_ids.len())],
                    )));
                }
            });
        }

        let header = section::header(ui, "asset-identity", tr("IDENTITY"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let response = field::text(ui, tr("Display name"), &mut self.name);
                if response.lost_focus() && self.name.trim() != asset.display_name() {
                    actions.push(InspectorAction::Media(MediaAction::Rename {
                        id: asset.id.clone(),
                        name: self.name.trim().to_owned(),
                    }));
                }
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Folder")));
                    egui::ComboBox::from_id_salt(("asset-folder", &asset.id))
                        .selected_text(
                            self.folder
                                .as_deref()
                                .and_then(|id| project.asset_folder(id))
                                .map_or(tr("No folder"), |folder| folder.name.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.folder, None, tr("No folder"));
                            for folder in &project.asset_folders {
                                ui.selectable_value(
                                    &mut self.folder,
                                    Some(folder.id.clone()),
                                    &folder.name,
                                );
                            }
                        });
                    if self.folder != asset.folder_id {
                        actions.push(InspectorAction::Media(MediaAction::Move {
                            ids: vec![asset.id.clone()],
                            folder: self.folder.clone(),
                        }));
                    }
                });
            });
        }
        section::gap(ui);

        let header = section::header(ui, "asset-media", tr("MEDIA"), true, None);
        if header.open {
            egui::Grid::new(("asset-meta", &asset.id))
                .num_columns(2)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    ui.label(theme::muted(tr("Type")));
                    ui.label(theme::mono(format!(
                        "{} · {}",
                        asset.content.extension().unwrap_or("media").to_uppercase(),
                        if asset.managed {
                            tr("Managed")
                        } else {
                            tr("External")
                        }
                    )));
                    ui.end_row();
                    if let Some(size) = asset.size_bytes {
                        ui.label(theme::muted(tr("Size")));
                        ui.label(theme::mono(format::bytes(size)));
                        ui.end_row();
                    }
                    if let Some(duration) = asset.duration() {
                        ui.label(theme::muted(tr("Duration")));
                        ui.label(theme::mono(format::duration(duration)));
                        ui.end_row();
                    }
                    if let Some(rate) = asset.metadata.frame_rate {
                        ui.label(theme::muted(tr("Frame rate")));
                        ui.label(theme::mono(format::frame_rate(rate)));
                        ui.end_row();
                    }
                    if let Some(codec) = &asset.metadata.video_codec {
                        ui.label(theme::muted(tr("Video codec")));
                        ui.label(theme::mono(codec.clone()));
                        ui.end_row();
                    }
                    if let Some(codec) = &asset.metadata.audio_codec {
                        ui.label(theme::muted(tr("Audio codec")));
                        ui.label(theme::mono(codec.clone()));
                        ui.end_row();
                    }
                });
        }
        section::gap(ui);

        let header = section::header(ui, "asset-tags", tr("ORGANIZATION"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let response = field::text(ui, tr("Tags"), &mut self.tags);
                let changed = response.lost_focus()
                    && self.tags != asset.tags.iter().cloned().collect::<Vec<_>>().join(", ");
                if (changed || ui.button(tr("Save tags")).clicked()) && ctx.can_edit {
                    actions.push(InspectorAction::Media(MediaAction::SetTags {
                        id: asset.id.clone(),
                        tags: self
                            .tags
                            .split(',')
                            .map(str::trim)
                            .filter(|tag| !tag.is_empty())
                            .map(str::to_owned)
                            .collect(),
                    }));
                }
            });
        }
        section::gap(ui);

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    ctx.can_edit
                        && status
                            .as_ref()
                            .is_some_and(|status| status.health == AssetHealth::Ready),
                    egui::Button::new(tr("Append cue")),
                )
                .clicked()
            {
                actions.push(InspectorAction::Media(MediaAction::Append(
                    asset.id.clone(),
                )));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Locate…")))
                .clicked()
            {
                actions.push(InspectorAction::Media(MediaAction::Relink(
                    asset.id.clone(),
                )));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Replace…")))
                .clicked()
            {
                actions.push(InspectorAction::Media(MediaAction::Replace(
                    asset.id.clone(),
                )));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Copy media")))
                .clicked()
            {
                actions.push(InspectorAction::Media(MediaAction::Copy(asset.id.clone())));
            }
            let used = status.as_ref().is_some_and(AssetStatus::is_used);
            if ui
                .add_enabled(ctx.can_edit && !used, egui::Button::new(tr("Remove")))
                .on_hover_text(if used {
                    tr("Remove the cues that use this media first")
                } else {
                    tr("Remove this unused media from the library")
                })
                .clicked()
            {
                actions.push(InspectorAction::Media(MediaAction::Remove {
                    ids: vec![asset.id.clone()],
                }));
            }
        });

        if let Some(status) = &status
            && !status.cue_ids.is_empty()
        {
            let header = section::header(ui, "asset-usage", tr("USED BY"), false, None);
            if header.open {
                for cue_id in &status.cue_ids {
                    if ui
                        .add(egui::Button::new(theme::mono(cue_id.clone())).frame(false))
                        .clicked()
                    {
                        actions.push(InspectorAction::Select(SelectionTarget::Cue(
                            cue_id.clone(),
                        )));
                    }
                }
            }
        }

        if ctx.show_advanced {
            section::gap(ui);
            let header = section::header(ui, "asset-advanced", tr("ADVANCED"), false, None);
            if header.open {
                let path = project_file::asset_path(ctx.document.path(), &asset);
                ui.label(theme::muted(tr("Path")));
                ui.add(egui::Label::new(theme::mono(path.display().to_string())).truncate())
                    .on_hover_text(path.display().to_string());
                if let Some(id) = asset.content.content_id() {
                    ui.label(theme::muted("SHA-256"));
                    ui.add(egui::Label::new(theme::mono(id.to_owned())).truncate())
                        .on_hover_text(id);
                }
            }
        }
    }
}

fn health_label(health: AssetHealth) -> (&'static str, egui::Color32) {
    match health {
        AssetHealth::Ready => (tr("Ready"), theme::GOOD),
        AssetHealth::Missing => (tr("Missing"), theme::ERROR),
        AssetHealth::Corrupt => (tr("Corrupt"), theme::ERROR),
        AssetHealth::Unreadable => (tr("Unreadable"), theme::WARNING),
    }
}
