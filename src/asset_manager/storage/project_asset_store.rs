use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use crate::{
    asset_manager::{cache_filename, copy_with_hash, sha256},
    media::{VideoProbe, image_format, read_image},
    model::{AssetMetadata, AssetRef, Project, ProjectAsset},
};

use super::StoredAsset;

/// Content-addressed media storage owned by one project file.
pub struct ProjectAssetStore {
    project_path: PathBuf,
    root: PathBuf,
}

impl ProjectAssetStore {
    pub fn new(project_path: &Path) -> io::Result<Self> {
        let project_path = std::path::absolute(project_path)?;
        let name = project_path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| {
                name.strip_suffix(".venom.json")
                    .or_else(|| name.strip_suffix(".json"))
            })
            .filter(|name| !name.trim().is_empty())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Project path must end in .venom.json",
                )
            })?;
        let root = project_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("{name}.assets"));
        Ok(Self { project_path, root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn object_path(&self, content: &AssetRef) -> io::Result<PathBuf> {
        let id = content.content_id().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Expected file-backed media")
        })?;
        let extension = content.extension().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Expected file-backed media")
        })?;
        let filename = cache_filename(id, extension).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Invalid asset content hash")
        })?;
        Ok(self.root.join("objects").join(&id[..2]).join(filename))
    }

    pub fn poster_path(&self, content_id: &str) -> io::Result<PathBuf> {
        let filename = cache_filename(content_id, "png").ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Invalid asset content hash")
        })?;
        Ok(self.root.join("posters").join(filename))
    }

    pub fn relative_path(&self, path: &Path) -> io::Result<PathBuf> {
        let parent = self.project_path.parent().unwrap_or_else(|| Path::new("."));
        let relative = path.strip_prefix(parent).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Managed asset is outside the project directory",
            )
        })?;
        let parts = relative
            .iter()
            .map(|part| part.to_str())
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Managed asset path is not portable",
                )
            })?;
        Ok(PathBuf::from(parts.join("/")))
    }

    /// Copies, hashes, inspects and atomically stores one source file.
    pub fn ingest(
        &self,
        source: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> io::Result<StoredAsset> {
        if !source.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a media file",
            ));
        }
        let temporary = self.root.join("temp").join(format!(
            ".{}-{}.part",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(temporary.parent().expect("temporary asset parent"))?;
        let result = self.ingest_temporary(source, &temporary, cancel, progress);
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    fn ingest_temporary(
        &self,
        source: &Path,
        temporary: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> io::Result<StoredAsset> {
        let id = copy_with_hash(source, temporary, cancel, progress)?;
        let size_bytes = temporary.metadata()?.len();
        let (content, metadata) = inspect(temporary, source, id)?;
        let destination = self.object_path(&content)?;
        fs::create_dir_all(destination.parent().expect("object parent"))?;
        if destination.is_file() {
            if sha256(&destination)? != content.content_id().unwrap_or_default() {
                fs::remove_file(&destination)?;
                fs::rename(temporary, &destination)?;
            } else {
                fs::remove_file(temporary)?;
            }
        } else {
            fs::rename(temporary, &destination)?;
        }
        Ok(StoredAsset {
            source: self.relative_path(&destination)?,
            content,
            size_bytes,
            metadata,
        })
    }

    /// Restores a missing or corrupt managed object from an exact-content source.
    pub fn restore(&self, asset: &ProjectAsset, source: &Path) -> io::Result<()> {
        if !asset.managed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Only managed media can be restored",
            ));
        }
        let destination = self.object_path(&asset.content)?;
        let temporary = self.root.join("temp").join(format!(
            ".restore-{}-{}.part",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(temporary.parent().expect("temporary asset parent"))?;
        let result = (|| {
            let cancel = AtomicBool::new(false);
            let id = copy_with_hash(source, &temporary, &cancel, &mut |_, _| {})?;
            if asset.content.content_id() != Some(id.as_str()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "SHA-256 mismatch",
                ));
            }
            fs::create_dir_all(destination.parent().expect("object parent"))?;
            if destination.exists() {
                fs::remove_file(&destination)?;
            }
            fs::rename(&temporary, &destination)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    /// Removes managed objects no longer referenced by the project.
    pub fn cleanup(&self, project: &Project) -> io::Result<(usize, u64)> {
        self.cleanup_with_pins(project, &BTreeSet::new())
    }

    /// Removes unreferenced objects while retaining content pinned by published
    /// revisions.
    pub fn cleanup_with_pins(
        &self,
        project: &Project,
        pinned: &BTreeSet<String>,
    ) -> io::Result<(usize, u64)> {
        let mut referenced: BTreeSet<&str> = project
            .assets
            .iter()
            .filter(|asset| asset.managed)
            .filter_map(|asset| asset.content.content_id())
            .collect();
        referenced.extend(pinned.iter().map(String::as_str));
        let objects = self.root.join("objects");
        if !objects.exists() {
            return Ok((0, 0));
        }
        let mut removed = 0usize;
        let mut bytes = 0u64;
        for entry in fs::read_dir(&objects)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            for object in fs::read_dir(entry.path())? {
                let object = object?;
                if !object.file_type()?.is_file() {
                    continue;
                }
                let path = object.path();
                let id = path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                if referenced.contains(id) {
                    continue;
                }
                bytes += object.metadata()?.len();
                fs::remove_file(path)?;
                removed += 1;
            }
        }
        let posters = self.root.join("posters");
        if posters.exists() {
            for poster in fs::read_dir(posters)? {
                let poster = poster?;
                if !poster.file_type()?.is_file() {
                    continue;
                }
                let path = poster.path();
                let id = path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                if referenced.contains(id) {
                    continue;
                }
                bytes += poster.metadata()?.len();
                fs::remove_file(path)?;
                removed += 1;
            }
        }
        Ok((removed, bytes))
    }
}

fn inspect(path: &Path, source: &Path, id: String) -> io::Result<(AssetRef, AssetMetadata)> {
    if let Ok(format) = image_format(path) {
        let frame = read_image(path, format)?;
        let [width, height] = frame.size();
        return Ok((
            AssetRef::Image { id, format },
            AssetMetadata {
                width: Some(width as u32),
                height: Some(height as u32),
                ..AssetMetadata::default()
            },
        ));
    }
    let extension = file_extension(source);
    if matches!(extension.as_str(), "mp4" | "mov") {
        let probe = VideoProbe::open(path)?;
        return Ok((
            AssetRef::Media {
                id,
                format: probe.format,
            },
            AssetMetadata {
                width: Some(probe.width),
                height: Some(probe.height),
                duration: Some(probe.duration),
                frame_rate: Some(probe.frame_rate),
                video_codec: Some(probe.video_codec),
                pixel_format: Some(probe.pixel_format),
                audio_codec: probe.audio_codec,
            },
        ));
    }
    Ok((AssetRef::File { id, extension }, AssetMetadata::default()))
}

fn file_extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.trim().to_ascii_lowercase())
        .filter(|extension| {
            !extension.is_empty()
                && extension.len() <= 16
                && extension
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric())
        })
        .unwrap_or_else(|| "bin".into())
}

#[cfg(test)]
mod tests;
