use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};

use crate::{
    director::project_show_from_project,
    model::{AssetManifest, Project, ProjectAsset, Show},
    project_file,
};

use super::{Publication, PublicationIndex};

/// Publishes immutable show revisions beside a project.
///
/// A publication owns the show, its asset manifest and the publication
/// metadata. Media itself stays in the project content store: publishing only
/// records content references and never copies or hard-links large files.
pub struct AssetPublisher {
    project_path: PathBuf,
    root: PathBuf,
}

impl AssetPublisher {
    pub fn new(project_path: &Path) -> io::Result<Self> {
        let project_path = std::path::absolute(project_path)?;
        let root = project_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("publish");
        Ok(Self { project_path, root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn publish(&self) -> io::Result<Publication> {
        let project = project_file::load(&self.project_path)?;
        self.publish_project(&project)
    }

    /// Publishes the in-memory editable project, including unsaved edits.
    pub fn publish_project(&self, project: &Project) -> io::Result<Publication> {
        fs::create_dir_all(self.root.join("revisions"))?;
        let revision = self.next_revision()?;
        let (show, _) = project_show_from_project(project.clone(), &self.project_path, revision)?;
        let manifest = show
            .asset_manifest
            .clone()
            .ok_or_else(|| io::Error::other("Published show has no asset manifest"))?;

        let temporary = self.root.join("revisions").join(format!(
            ".tmp-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let publication = match self.write_revision(&temporary, revision, project, &show, &manifest)
        {
            Ok(publication) => publication,
            Err(error) => {
                let _ = fs::remove_dir_all(&temporary);
                return Err(error);
            }
        };

        let destination = self.revision_directory(revision);
        if destination.exists() {
            let _ = fs::remove_dir_all(&temporary);
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Published revision {revision} already exists"),
            ));
        }
        fs::rename(&temporary, &destination)?;

        let mut index = self.index()?;
        index.insert(publication.clone());
        // Publishing is not the same as going live. The first publication
        // becomes current automatically; later ones wait for an explicit switch.
        if index.active.is_none() {
            index.active = Some(revision);
        }
        self.write_index(&index)?;
        Ok(publication)
    }

    /// Every retained publication, sorted oldest to newest.
    pub fn index(&self) -> io::Result<PublicationIndex> {
        let path = self.root.join("index.json");
        // The index is derived state. If it is ever damaged, rebuild the
        // publication list from the immutable revision directories.
        let mut index = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PublicationIndex>(&bytes).ok())
            .unwrap_or_default();
        for publication in self.scan_publications()? {
            index.insert(publication);
        }
        index.publications.retain(|publication| {
            self.revision_directory(publication.revision)
                .join(".ready")
                .is_file()
        });
        if index
            .active
            .is_some_and(|revision| index.get(revision).is_none())
        {
            index.active = None;
        }
        if index.active.is_none() {
            index.active = index.latest().map(|publication| publication.revision);
        }
        Ok(index)
    }

    pub fn publication(&self, revision: u64) -> io::Result<Publication> {
        let path = self.revision_directory(revision).join("publication.json");
        read_json(&path)
    }

    pub fn latest(&self) -> io::Result<Option<Publication>> {
        Ok(self.index()?.latest().cloned())
    }

    /// The publication currently on air, falling back to the newest one.
    pub fn current(&self) -> io::Result<Option<Publication>> {
        let index = self.index()?;
        let revision = index
            .active
            .or_else(|| index.latest().map(|publication| publication.revision));
        Ok(revision.and_then(|revision| index.get(revision).cloned()))
    }

    pub fn latest_show(&self) -> io::Result<Option<Show>> {
        let Some(publication) = self.current()? else {
            return Ok(None);
        };
        self.load_show(publication.revision).map(Some)
    }

    pub fn activate(&self, revision: u64) -> io::Result<Publication> {
        let mut index = self.index()?;
        let publication = index
            .get(revision)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown publication"))?;
        index.active = Some(revision);
        self.write_index(&index)?;
        Ok(publication)
    }

    pub fn set_label(&self, revision: u64, label: Option<String>) -> io::Result<Publication> {
        let mut index = self.index()?;
        let mut publication = index
            .get(revision)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown publication"))?;
        publication.label = label
            .map(|label| label.trim().to_owned())
            .filter(|label| !label.is_empty());
        let path = publication.publication_path(&self.root);
        write_json(&path, &publication)?;
        let directory = self.revision_directory(revision);
        for _ in 0..5 {
            let size = directory_package_size(&directory)?;
            if publication.package_size_bytes == size {
                break;
            }
            publication.package_size_bytes = size;
            write_json(&path, &publication)?;
        }
        index.insert(publication.clone());
        self.write_index(&index)?;
        Ok(publication)
    }

    /// Removes one publication. The media it references is untouched; the
    /// caller can run asset cleanup afterwards to release unpinned content.
    pub fn delete(&self, revision: u64) -> io::Result<()> {
        let index = self.index()?;
        if index.get(revision).is_none() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Unknown publication",
            ));
        }
        if index.active == Some(revision) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The broadcast publication cannot be deleted",
            ));
        }
        fs::remove_dir_all(self.revision_directory(revision))?;
        let mut index = self.index()?;
        index.remove(revision);
        self.write_index(&index)
    }

    /// Keeps the newest `keep` publications plus every labeled or broadcast
    /// publication. Returns the deleted revisions.
    pub fn prune(&self, keep: usize) -> io::Result<Vec<u64>> {
        let index = self.index()?;
        let mut protected = BTreeSet::new();
        if let Some(active) = index.active {
            protected.insert(active);
        }
        protected.extend(
            index
                .publications
                .iter()
                .filter(|publication| publication.is_labeled())
                .map(|publication| publication.revision),
        );
        protected.extend(
            index
                .publications
                .iter()
                .rev()
                .take(keep)
                .map(|publication| publication.revision),
        );
        let mut deleted = Vec::new();
        for publication in &index.publications {
            if protected.contains(&publication.revision) {
                continue;
            }
            fs::remove_dir_all(self.revision_directory(publication.revision))?;
            deleted.push(publication.revision);
        }
        if !deleted.is_empty() {
            let mut index = self.index()?;
            for revision in &deleted {
                index.remove(*revision);
            }
            self.write_index(&index)?;
        }
        Ok(deleted)
    }

    pub fn load_show(&self, revision: u64) -> io::Result<Show> {
        let directory = self.revision_directory(revision);
        if !directory.join(".ready").is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Published revision {revision} is incomplete"),
            ));
        }
        let publication = self.publication(revision)?;
        let bytes = fs::read(directory.join("show.json"))?;
        let mut package = Sha256::new();
        package.update(b"show\0");
        package.update(&bytes);
        package.update(b"manifest\0");
        package.update(fs::read(directory.join("manifest.json"))?);
        if publication.revision != revision
            || format!("{:x}", package.finalize()) != publication.package_digest
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Publication checksum mismatch: {revision}"),
            ));
        }
        let show: Show = serde_json::from_slice(&bytes)?;
        if show.revision != revision {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Published show revision {} does not match directory {revision}",
                    show.revision
                ),
            ));
        }
        if let Some(manifest) = &show.asset_manifest
            && !manifest.is_valid()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Published manifest for revision {revision} is invalid"),
            ));
        }
        Ok(show)
    }

    /// Content hashes referenced by every retained publication. Cleanup must
    /// preserve these even when the editable project no longer uses them.
    pub fn pinned_content_ids(&self) -> io::Result<BTreeSet<String>> {
        let revisions = self.root.join("revisions");
        if !revisions.is_dir() {
            return Ok(BTreeSet::new());
        }
        let mut pinned = BTreeSet::new();
        for entry in fs::read_dir(revisions)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') {
                continue;
            }
            let manifest_path = entry.path().join("manifest.json");
            if !manifest_path.is_file() {
                continue;
            }
            let manifest: AssetManifest = read_json(&manifest_path).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!(
                        "Cannot read pinned assets from {}: {error}",
                        manifest_path.display()
                    ),
                )
            })?;
            if !manifest.is_valid() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Published manifest {} is invalid", manifest_path.display()),
                ));
            }
            pinned.extend(
                manifest
                    .assets
                    .iter()
                    .filter_map(|asset| asset.content.content_id().map(str::to_owned)),
            );
        }
        Ok(pinned)
    }

    pub fn revision_directory(&self, revision: u64) -> PathBuf {
        self.root.join(format!("revisions/{revision:06}"))
    }

    fn scan_publications(&self) -> io::Result<Vec<Publication>> {
        let revisions = self.root.join("revisions");
        if !revisions.is_dir() {
            return Ok(Vec::new());
        }
        let mut publications = Vec::new();
        for entry in fs::read_dir(revisions)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path().join("publication.json");
            if !path.is_file() {
                continue;
            }
            if let Ok(publication) = read_json::<Publication>(&path) {
                publications.push(publication);
            }
        }
        publications.sort_by_key(|publication| publication.revision);
        Ok(publications)
    }

    fn next_revision(&self) -> io::Result<u64> {
        let revisions = self.root.join("revisions");
        if !revisions.is_dir() {
            return Ok(1);
        }
        let mut latest = 0;
        for entry in fs::read_dir(revisions)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            if let Some(revision) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u64>().ok())
            {
                latest = latest.max(revision);
            }
        }
        Ok(latest + 1)
    }

    fn write_revision(
        &self,
        directory: &Path,
        revision: u64,
        project: &Project,
        show: &Show,
        manifest: &AssetManifest,
    ) -> io::Result<Publication> {
        fs::create_dir_all(directory)?;
        let by_id: BTreeMap<&str, &ProjectAsset> = project
            .assets
            .iter()
            .map(|asset| (asset.id.as_str(), asset))
            .collect();
        let mut media_size_bytes = 0;
        for asset in &manifest.assets {
            let project_asset = by_id.get(asset.asset_id.as_str()).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "Published asset {:?} is missing from the project",
                        asset.asset_id
                    ),
                )
            })?;
            asset.content.content_id().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Published asset {:?} has no content hash", asset.asset_id),
                )
            })?;
            let source = project_file::asset_path(&self.project_path, project_asset);
            let metadata = source.metadata().map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!(
                        "Published asset {:?} is missing at {}: {error}",
                        asset.asset_id,
                        source.display()
                    ),
                )
            })?;
            if !metadata.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "Published asset {:?} is not a file: {}",
                        asset.asset_id,
                        source.display()
                    ),
                ));
            }
            // Publishing only records the reference: media stays in the
            // project's content store and is never copied or hard-linked.
            media_size_bytes += metadata.len();
        }

        let show_bytes = serde_json::to_vec_pretty(show).map_err(io::Error::other)?;
        let manifest_bytes = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
        let mut package = Sha256::new();
        package.update(b"show\0");
        package.update(&show_bytes);
        package.update(b"manifest\0");
        package.update(&manifest_bytes);
        let mut publication = Publication {
            revision,
            label: None,
            created_at: now_seconds(),
            project_id: project.id.clone(),
            manifest_digest: manifest.digest.clone(),
            package_digest: format!("{:x}", package.finalize()),
            asset_count: manifest.assets.len(),
            package_size_bytes: 0,
            media_size_bytes,
        };

        let show_path = directory.join("show.json");
        let manifest_path = directory.join("manifest.json");
        let publication_path = directory.join("publication.json");
        let ready_path = directory.join(".ready");
        write_bytes(&show_path, &show_bytes)?;
        write_bytes(&manifest_path, &manifest_bytes)?;
        fs::write(&ready_path, b"ready\n")?;
        write_json(&publication_path, &publication)?;
        // The metadata file contains its own package size. Iterate until the
        // stored value matches the files actually written.
        for _ in 0..5 {
            let package_size = directory_package_size(directory)?;
            if publication.package_size_bytes == package_size {
                break;
            }
            publication.package_size_bytes = package_size;
            write_json(&publication_path, &publication)?;
        }
        Ok(publication)
    }

    fn write_index(&self, index: &PublicationIndex) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        write_json(&self.root.join("index.json"), index)
    }
}

fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_file_name(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("publish"),
        uuid::Uuid::new_v4()
    ));
    fs::write(&temporary, bytes)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(temporary, path)
}

fn directory_package_size(directory: &Path) -> io::Result<u64> {
    ["show.json", "manifest.json", "publication.json", ".ready"]
        .into_iter()
        .try_fold(0u64, |total, name| {
            Ok::<_, io::Error>(total + fs::metadata(directory.join(name))?.len())
        })
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    write_bytes(path, &bytes)
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests;
