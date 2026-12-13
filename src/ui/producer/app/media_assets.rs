use std::{io, path::PathBuf};

use eframe::egui;
use venom::localization::{message, tr};

use super::ProducerApp;
use crate::{
    clipboard_target::ClipboardTarget,
    media_drop::MediaDrop,
    media_import_job::MediaImportJob,
    media_library::MediaAction,
    picker_kind::PickerKind,
    selection::{SelectionOrigin, SelectionTarget},
};

impl ProducerApp {
    pub(super) fn start_media_import(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        if paths.is_empty() || self.job.is_some() || self.media_import.is_some() {
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        match MediaImportJob::start(ctx, document, paths) {
            Ok(job) => {
                self.media_import = Some(job);
                self.status = None;
            }
            Err(error) => self.status = Some(Err(error)),
        }
    }

    pub(super) fn finish_media_import(&mut self, ctx: &egui::Context) {
        let result = self.media_import.as_mut().and_then(|job| job.poll(ctx));
        let Some(result) = result else {
            return;
        };
        self.media_import = None;
        let mut model = None;
        if std::mem::take(&mut self.importing_model)
            && let Ok(results) = &result
        {
            use venom::asset_manager::ImportOutcome;
            model = results.iter().find_map(|r| match &r.outcome {
                ImportOutcome::Imported(a) => Some(a.id.clone()),
                ImportOutcome::Duplicate { asset_id, .. } => Some(asset_id.clone()),
                _ => None,
            });
        }
        self.status = Some(match result {
            Ok(results) => {
                let cancelled = results.iter().any(|result| {
                    matches!(
                        result.outcome,
                        venom::asset_manager::ImportOutcome::Cancelled
                    )
                });
                let Some(document) = &mut self.document else {
                    return;
                };
                let (imported, duplicate, failed) = document.apply_import_results(results);
                let summary = message(
                    "Imported {imported}, skipped {duplicate} duplicate(s), failed {failed}",
                    &[
                        ("imported", &imported),
                        ("duplicate", &duplicate),
                        ("failed", &failed),
                    ],
                );
                if failed > 0 {
                    Err(io::Error::other(summary))
                } else if cancelled {
                    Ok(message(
                        "Media import cancelled · {summary}",
                        &[("summary", &summary)],
                    ))
                } else {
                    Ok(summary)
                }
            }
            Err(error) => Err(error),
        });
        if let Some(asset) = model.and_then(|id| self.document.as_ref()?.project().asset(&id))
            && let Some(object) = crate::scene3d::model_object(asset)
        {
            self.edit_scene(venom::producer::SceneEdit::Add(object));
        }
    }

    pub(super) fn assets(&mut self, ui: &mut egui::Ui) {
        let actions = {
            let Some(document) = &self.document else {
                return;
            };
            let progress = self.media_import.as_ref().map(MediaImportJob::progress);
            self.media_library.draw(
                ui,
                document,
                self.job.is_none() && self.media_import.is_none(),
                progress,
            )
        };
        if let Some(ids) = self.media_library.take_selection_event() {
            if ids.is_empty() {
                if matches!(self.selection.primary(), Some(SelectionTarget::Asset(_))) {
                    self.select(SelectionTarget::Project, SelectionOrigin::MediaLibrary);
                }
            } else if ids.len() == 1 {
                self.select(
                    SelectionTarget::Asset(ids[0].clone()),
                    SelectionOrigin::MediaLibrary,
                );
            } else {
                if self.selection.is_cue() {
                    self.timeline_view.select(None);
                }
                self.selection.select_many(
                    ids.into_iter().map(SelectionTarget::Asset).collect(),
                    SelectionOrigin::MediaLibrary,
                );
            }
        }
        for action in actions {
            self.media_action(action, ui.ctx());
        }
    }

    pub(super) fn media_action(&mut self, action: MediaAction, ctx: &egui::Context) {
        match action {
            MediaAction::Import => self.choose(PickerKind::Import),
            MediaAction::CancelImport => {
                if let Some(import) = &self.media_import {
                    import.cancel();
                }
            }
            MediaAction::Append(id) => {
                let Some(document) = &self.document else {
                    return;
                };
                let frame = document
                    .project()
                    .layers
                    .first()
                    .and_then(|track| track.cues.last())
                    .map_or(0, venom::model::MediaCue::end_frame);
                self.place_media(
                    ctx,
                    MediaDrop {
                        id,
                        track: None,
                        frame,
                    },
                );
            }
            MediaAction::RelinkFolder=>if let Some(folder)=rfd::FileDialog::new().pick_folder(){self.edit_media(ctx,move|doc|{let (count,remaining)=doc.relink_folder(&folder)?;Ok(message("Relinked {count} · {remaining} unresolved",&[("count",&count),("remaining",&remaining)]))})},
            MediaAction::Relink(id) => self.choose(PickerKind::Relink(id)),
            MediaAction::Replace(id) => self.choose(PickerKind::Replace(id)),
            MediaAction::Copy(id) => self.copy_to_clipboard(ctx, &id, true),
            MediaAction::Paste => self.request_paste(ctx, ClipboardTarget::MediaLibrary),
            MediaAction::Rename { id, name } => self.edit_document(|document| {
                document.rename_asset(&id, &name)?;
                Ok(tr("Media renamed").into())
            }),
            MediaAction::Remove { ids } => self.edit_document(|document| {
                document.remove_assets(&ids)?;
                Ok(message(
                    "Removed {count} media item(s)",
                    &[("count", &ids.len())],
                ))
            }),
            MediaAction::Move { ids, folder } => self.edit_document(|document| {
                document.move_assets(&ids, folder.as_deref())?;
                Ok(tr("Media moved").into())
            }),
            MediaAction::SetTags { id, tags } => self.edit_document(|document| {
                document.set_asset_tags(&id, tags)?;
                Ok(tr("Media tags saved").into())
            }),
            MediaAction::CreateFolder(name) => self.edit_document(|document| {
                document.create_asset_folder(&name)?;
                Ok(tr("Folder created").into())
            }),
            MediaAction::RenameFolder { id, name } => self.edit_document(|document| {
                document.rename_asset_folder(&id, &name)?;
                Ok(tr("Folder renamed").into())
            }),
            MediaAction::DeleteFolder(id) => self.edit_document(|document| {
                document.delete_asset_folder(&id)?;
                Ok(tr("Folder deleted").into())
            }),
            MediaAction::Verify => self.edit_media(ctx, |document| {
                document.verify_assets()?;
                Ok(tr("Media checks passed").into())
            }),
            MediaAction::Collect => self.edit_media(ctx, |document| {
                let count = document.collect_external_assets()?;
                Ok(message(
                    "Collected {count} media item(s)",
                    &[("count", &count)],
                ))
            }),
            MediaAction::Clean => self.edit_media(ctx, |document| {
                let (count, bytes) = document.clean_unused_assets()?;
                Ok(message(
                    "Removed {count} unused object(s) · {bytes} bytes",
                    &[("count", &count), ("bytes", &bytes)],
                ))
            }),
            MediaAction::Publish => self.edit_media(ctx, |document| {
                let published = document.publish()?;
                Ok(message(
                    "Published revision {revision} · {count} asset(s). Switch it on air in the publication center.",
                    &[
                        ("revision", &published.revision),
                        ("count", &published.asset_count),
                    ],
                ))
            }),
        }
    }

    pub(super) fn edit_document(
        &mut self,
        edit: impl FnOnce(&mut venom::producer::Document) -> io::Result<String>,
    ) {
        let Some(document) = &mut self.document else {
            return;
        };
        self.status = Some(edit(document));
    }
}
