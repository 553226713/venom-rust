use std::{collections::BTreeSet, io, path::Path, sync::atomic::AtomicBool, time::Duration};

use crate::{
    asset_manager::{
        AssetCatalog, AssetPublisher, AssetStatus, ImportOutcome, ImportResult, ProjectAssetStore,
        Publication,
    },
    model::{AssetFolder, MediaEnd, ProjectAsset},
    project_file,
};

use super::{Document, media_edit, timeline_edit::TimelineState};

impl Document {
    pub fn import_media(&mut self, source: &Path) -> io::Result<()> {
        let asset = media_edit::import(&self.path, source)?;
        if self
            .project
            .assets
            .iter()
            .any(|existing| existing.content == asset.content)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "This media is already in the library",
            ));
        }
        let previous = TimelineState::capture(&self.project);
        self.project.assets.push(asset);
        self.timeline.record(previous);
        self.refresh_assets(false);
        Ok(())
    }

    /// Applies the successful results produced by a background import job.
    pub fn apply_import_results(&mut self, results: Vec<ImportResult>) -> (usize, usize, usize) {
        let previous = TimelineState::capture(&self.project);
        let (mut imported, mut duplicate, mut failed) = (0usize, 0usize, 0usize);
        for result in results {
            match result.outcome {
                ImportOutcome::Imported(asset) => {
                    if self
                        .project
                        .assets
                        .iter()
                        .all(|existing| existing.content != asset.content)
                    {
                        self.project.assets.push(*asset);
                        imported += 1;
                    } else {
                        duplicate += 1;
                    }
                }
                ImportOutcome::Duplicate { .. } => duplicate += 1,
                ImportOutcome::Failed { .. } => failed += 1,
                ImportOutcome::Cancelled => {}
            }
        }
        if imported > 0 {
            self.timeline.record(previous);
        }
        self.refresh_assets(false);
        (imported, duplicate, failed)
    }

    pub fn rename_asset(&mut self, id: &str, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a media name",
            ));
        }
        let asset = self
            .project
            .assets
            .iter()
            .find(|asset| asset.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Media no longer exists"))?;
        if asset.name == name {
            return Ok(());
        }
        let previous = TimelineState::capture(&self.project);
        self.project
            .assets
            .iter_mut()
            .find(|asset| asset.id == id)
            .expect("asset checked above")
            .name = name.to_owned();
        self.timeline.record(previous);
        Ok(())
    }

    pub fn create_asset_folder(&mut self, name: &str) -> io::Result<String> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a folder name",
            ));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let previous = TimelineState::capture(&self.project);
        self.project.asset_folders.push(AssetFolder {
            id: id.clone(),
            name: name.to_owned(),
        });
        self.timeline.record(previous);
        Ok(id)
    }

    pub fn rename_asset_folder(&mut self, id: &str, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a folder name",
            ));
        }
        let folder = self
            .project
            .asset_folders
            .iter()
            .find(|folder| folder.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Folder no longer exists"))?;
        if folder.name == name {
            return Ok(());
        }
        let previous = TimelineState::capture(&self.project);
        self.project
            .asset_folders
            .iter_mut()
            .find(|folder| folder.id == id)
            .expect("folder checked above")
            .name = name.to_owned();
        self.timeline.record(previous);
        Ok(())
    }

    pub fn delete_asset_folder(&mut self, id: &str) -> io::Result<()> {
        if self.project.asset_folder(id).is_none() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Folder no longer exists",
            ));
        }
        let previous = TimelineState::capture(&self.project);
        self.project.asset_folders.retain(|folder| folder.id != id);
        self.project
            .assets
            .iter_mut()
            .filter(|asset| asset.folder_id.as_deref() == Some(id))
            .for_each(|asset| asset.folder_id = None);
        self.timeline.record(previous);
        Ok(())
    }

    pub fn move_assets(&mut self, ids: &[String], folder: Option<&str>) -> io::Result<()> {
        if let Some(folder) = folder
            && self.project.asset_folder(folder).is_none()
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Folder no longer exists",
            ));
        }
        let ids: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
        let changed =
            self.project.assets.iter().any(|asset| {
                ids.contains(asset.id.as_str()) && asset.folder_id.as_deref() != folder
            });
        if !changed {
            return Ok(());
        }
        let previous = TimelineState::capture(&self.project);
        self.project
            .assets
            .iter_mut()
            .filter(|asset| ids.contains(asset.id.as_str()))
            .for_each(|asset| asset.folder_id = folder.map(str::to_owned));
        self.timeline.record(previous);
        Ok(())
    }

    pub fn set_asset_tags(
        &mut self,
        id: &str,
        tags: impl IntoIterator<Item = String>,
    ) -> io::Result<()> {
        let tags = tags
            .into_iter()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect::<BTreeSet<_>>();
        if tags
            .iter()
            .any(|tag| tag.chars().any(char::is_control) || tag.len() > 64)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Tags must be 1 to 64 printable characters",
            ));
        }
        let asset = self
            .project
            .assets
            .iter()
            .find(|asset| asset.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Media no longer exists"))?;
        if asset.tags == tags {
            return Ok(());
        }
        let previous = TimelineState::capture(&self.project);
        self.project
            .assets
            .iter_mut()
            .find(|asset| asset.id == id)
            .expect("asset checked above")
            .tags = tags;
        self.timeline.record(previous);
        Ok(())
    }

    pub fn remove_asset(&mut self, id: &str) -> io::Result<()> {
        self.remove_assets(&[id.to_owned()])
    }

    /// Removes a batch only when every entry exists and is unused.
    pub fn remove_assets(&mut self, ids: &[String]) -> io::Result<()> {
        for id in ids {
            if self.project.asset(id).is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "Media no longer exists",
                ));
            }
            let usage = self.project.asset_usage(id);
            if !usage.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "Media is used by {count} cue(s): {cues}",
                        count = usage.len(),
                        cues = usage.join(", ")
                    ),
                ));
            }
        }
        if ids.is_empty() {
            return Ok(());
        }
        let previous = TimelineState::capture(&self.project);
        self.project
            .assets
            .retain(|asset| !ids.iter().any(|id| id == &asset.id));
        self.timeline.record(previous);
        self.refresh_assets(false);
        Ok(())
    }

    /// Replaces the content behind one logical asset. Cue bindings, name, folder
    /// and tags stay attached to the same asset ID.
    ///
    /// If the requested content already belongs to another library entry, the
    /// edit falls back to merging usage onto that existing entry so the project
    /// keeps one library record per content hash.
    pub fn replace_asset(&mut self, id: &str, source: &Path) -> io::Result<String> {
        let old = self
            .project
            .asset(id)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Media no longer exists"))?;
        let imported = media_edit::import(&self.path, source)?;
        if imported.content == old.content {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "The replacement has the same content",
            ));
        }
        let existing = self
            .project
            .assets
            .iter()
            .find(|asset| asset.id != id && asset.content == imported.content)
            .cloned();

        if let Some(replacement) = existing {
            validate_replacement(&self.project, id, replacement.duration())?;
            let previous = TimelineState::capture(&self.project);
            self.project
                .layers
                .iter_mut()
                .flat_map(|layer| layer.cues.iter_mut())
                .filter(|cue| cue.asset_id.as_deref() == Some(id))
                .for_each(|cue| cue.asset_id = Some(replacement.id.clone()));
            self.timeline.record(previous);
            self.refresh_assets(false);
            return Ok(replacement.id);
        }

        validate_replacement(&self.project, id, imported.duration())?;
        let previous = TimelineState::capture(&self.project);
        let asset = self
            .project
            .assets
            .iter_mut()
            .find(|asset| asset.id == id)
            .expect("asset checked above");
        asset.source = imported.source;
        asset.content = imported.content;
        asset.managed = imported.managed;
        asset.size_bytes = imported.size_bytes;
        asset.metadata = imported.metadata;
        self.timeline.record(previous);
        self.refresh_assets(false);
        Ok(id.to_owned())
    }

    /// Copies version-one external media into the portable project store.
    pub fn collect_external_assets(&mut self) -> io::Result<usize> {
        let store = ProjectAssetStore::new(&self.path)?;
        let cancel = AtomicBool::new(false);
        let mut collected = Vec::new();
        for asset in self.project.assets.iter().filter(|asset| !asset.managed) {
            let source = project_file::asset_path(&self.path, asset);
            let stored = store.ingest(&source, &cancel, &mut |_, _| {})?;
            if stored.content != asset.content {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Media {:?} changed while collecting", asset.id),
                ));
            }
            collected.push((asset.id.clone(), stored));
        }
        if collected.is_empty() {
            return Ok(0);
        }
        let previous = TimelineState::capture(&self.project);
        for (id, stored) in &collected {
            let asset = self
                .project
                .assets
                .iter_mut()
                .find(|asset| &asset.id == id)
                .expect("collected asset exists");
            asset.source = stored.source.clone();
            asset.managed = true;
            asset.size_bytes = Some(stored.size_bytes);
            asset.metadata = stored.metadata.clone();
        }
        self.timeline.record(previous);
        self.refresh_assets(false);
        Ok(collected.len())
    }

    pub fn clean_unused_assets(&mut self) -> io::Result<(usize, u64)> {
        let pinned = AssetPublisher::new(&self.path)?.pinned_content_ids()?;
        ProjectAssetStore::new(&self.path)?.cleanup_with_pins(&self.project, &pinned)
    }

    /// Creates an immutable publication that references media in place.
    pub fn publish(&self) -> io::Result<Publication> {
        AssetPublisher::new(&self.path)?.publish_project(&self.project)
    }

    pub fn relink(&mut self, id: &str, source: &Path) -> io::Result<()> {
        let managed = self
            .project
            .asset(id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Media no longer exists"))?
            .managed;
        let previous = TimelineState::capture(&self.project);
        project_file::relink_asset(&mut self.project, &self.path, id, source)?;
        if !managed {
            self.timeline.record(previous);
        }
        self.refresh_assets(false);
        Ok(())
    }

    /// Returns the cached storage health with timeline usage derived from the
    /// current project. Timeline edits must never leave stale cue references
    /// behind merely because health inspection is cached.
    pub fn asset_status(&self, id: &str) -> Option<AssetStatus> {
        let mut status = self.asset_statuses.get(id)?.clone();
        status.cue_ids = self
            .project
            .asset_usage(id)
            .into_iter()
            .map(str::to_owned)
            .collect();
        Some(status)
    }

    pub fn asset_missing(&self, id: &str) -> bool {
        self.asset_status(id)
            .is_some_and(|status| status.health == crate::asset_manager::AssetHealth::Missing)
    }

    pub fn refresh_assets(&mut self, verify: bool) {
        self.asset_statuses = AssetCatalog::statuses(&self.project, &self.path, verify);
    }

    pub fn verify_assets(&mut self) -> io::Result<()> {
        self.refresh_assets(true);
        let issue = self
            .asset_statuses
            .iter()
            .find(|(_, status)| status.health.has_issue());
        match issue {
            Some((id, status)) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Media {id} is {:?}: {}",
                    status.health,
                    status.detail.as_deref().unwrap_or("unknown error")
                ),
            )),
            None => Ok(()),
        }
    }

    pub fn asset(&self, id: &str) -> Option<&ProjectAsset> {
        self.project.asset(id)
    }
}

fn validate_replacement(
    project: &crate::model::Project,
    id: &str,
    duration: Option<Duration>,
) -> io::Result<()> {
    for layer in &project.layers {
        for cue in &layer.cues {
            if cue.asset_id.as_deref() != Some(id) {
                continue;
            }
            if layer.settings.locked {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unlock tracks that use this media before replacing it",
                ));
            }
            if cue.effects.media_end == MediaEnd::Fit
                && let Some(duration) = duration
            {
                let limit = project.frame_rate.covering_frames(duration);
                let end = u128::from(cue.source_in_frame) + u128::from(cue.duration_frames.get());
                if end > limit {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "A cue extends past the end of the replacement video",
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
