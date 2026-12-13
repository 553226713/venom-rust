use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    num::NonZeroU64,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use crate::{
    asset_manager::{cache_filename, copy_with_hash, sha256},
    media::VideoProbe,
    model::{AssetManifest, AssetRef, Cue, ManifestAsset, Program, Project, Show, Timeline},
    project_file,
};

/// Builds a published, path-independent snapshot from a validated project.
pub fn project_show(path: &Path) -> io::Result<(Show, Vec<String>)> {
    project_show_at_revision(path, 1)
}

pub fn project_show_at_revision(path: &Path, revision: u64) -> io::Result<(Show, Vec<String>)> {
    build_project_show(project_file::load(path)?, path, revision, None)
}

pub fn project_show_from_project(
    project: Project,
    path: &Path,
    revision: u64,
) -> io::Result<(Show, Vec<String>)> {
    build_project_show(project, path, revision, None)
}

pub fn prepare_local_show(project: Project, path: &Path, cache: &Path) -> io::Result<Show> {
    build_project_show(project, path, 1, Some(cache)).map(|(show, _)| show)
}

fn build_project_show(
    project: Project,
    path: &Path,
    revision: u64,
    cache: Option<&Path>,
) -> io::Result<(Show, Vec<String>)> {
    project_file::validate(&project)?;
    let duration_frames = NonZeroU64::new(project.duration_frames()).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "The programme has no cues to play",
        )
    })?;
    let layers: Vec<_> = project.visible_layers(None).cloned().collect();
    let used: BTreeSet<_> = layers
        .iter()
        .flat_map(|layer| layer.cues.iter())
        .filter_map(|cue| cue.asset_id.as_deref())
        .chain(
            project
                .scene_objects
                .iter()
                .filter_map(|o| o.shape.asset_id()),
        )
        .collect();
    let mut assets = BTreeMap::new();
    let mut video_durations = BTreeMap::new();
    let mut files = BTreeSet::new();
    let mut manifest_assets = Vec::new();
    for asset in project
        .assets
        .iter()
        .filter(|asset| used.contains(asset.id.as_str()))
    {
        let source = project_file::asset_path(path, asset);
        project_file::check_asset(asset, &source)?;
        if matches!(asset.content, AssetRef::Media { .. }) {
            let probe = VideoProbe::open(&source)?;
            video_durations.insert(asset.id.clone(), probe.duration);
        }
        let filename = asset
            .content
            .content_id()
            .zip(asset.content.extension())
            .and_then(|(id, extension)| cache_filename(id, extension));
        if let Some(filename) = filename {
            if let Some(cache) = cache
                && !files.contains(&filename)
            {
                prepare_cache_file(&source, cache, &filename, asset.content.content_id())?;
            }
            files.insert(filename);
        }
        manifest_assets.push(ManifestAsset {
            asset_id: asset.id.clone(),
            name: asset.name.clone(),
            content: asset.content.clone(),
            size_bytes: asset
                .size_bytes
                .or_else(|| source.metadata().ok().map(|metadata| metadata.len())),
            metadata: asset.metadata.clone(),
        });
        assets.insert(asset.id.clone(), asset.content.clone());
    }
    let show_id = project.id.clone();
    let asset_manifest = AssetManifest::new(show_id, revision, manifest_assets);
    Ok((
        Show {
            revision,
            asset_manifest: Some(asset_manifest),
            timeline: Timeline {
                frame_rate: project.frame_rate,
                cue: Cue {
                    asset: AssetRef::TestPattern,
                    duration_frames,
                },
                hidden: layers.is_empty(),
                program: Some(Arc::new(Program {
                    scene_objects: project.scene_objects,
                    project_id: project.id,
                    stage: project.stage,
                    layers,
                    assets,
                    video_durations,
                    timeline_settings: project.timeline_settings,
                })),
            },
        },
        files.into_iter().collect(),
    ))
}

fn prepare_cache_file(
    source: &Path,
    cache: &Path,
    filename: &str,
    content_id: Option<&str>,
) -> io::Result<()> {
    let expected = content_id
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Expected file-backed media"))?;
    fs::create_dir_all(cache)?;
    let destination = cache.join(filename);
    if destination.is_file() && sha256(&destination)? == expected {
        return Ok(());
    }
    if fs2::available_space(cache)? < source.metadata()?.len() {
        return Err(io::Error::new(
            io::ErrorKind::StorageFull,
            crate::localization::tr("Insufficient deployment disk space"),
        ));
    }
    let temporary = cache.join(format!(".{filename}.{}.part", uuid::Uuid::new_v4()));
    let result = (|| {
        let id = copy_with_hash(source, &temporary, &AtomicBool::new(false), &mut |_, _| {})?;
        if id != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Source changed while preparing the Runner cache",
            ));
        }
        if destination.exists() {
            fs::remove_file(&destination)?;
        }
        fs::rename(&temporary, &destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Resolve the immutable publication against the project store, including
/// objects no longer referenced by the editable timeline.
pub fn prepare_revision(
    project: &Project,
    path: &Path,
    cache: &Path,
    revision: u64,
) -> io::Result<Show> {
    use crate::asset_manager::{AssetPublisher, ProjectAssetStore};
    let show = AssetPublisher::new(path)?.load_show(revision)?;
    let manifest = show
        .asset_manifest
        .as_ref()
        .filter(|m| m.show_id == project.id && m.show_revision == revision)
        .ok_or_else(|| io::Error::other("Publication does not match this project"))?;
    let store = ProjectAssetStore::new(path)?;
    for item in &manifest.assets {
        let content = &item.content;
        let Some(hash) = content.content_id() else {
            continue;
        };
        let name = content
            .extension()
            .filter(|ext| !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
            .and_then(|ext| cache_filename(hash, ext))
            .ok_or_else(|| io::Error::other("Invalid publication asset"))?;
        let source = project
            .assets
            .iter()
            .find(|a| a.content.content_id() == Some(hash))
            .map(|a| project_file::asset_path(path, a))
            .filter(|p| p.is_file())
            .unwrap_or(store.object_path(content)?);
        if sha256(&source)? != hash {
            return Err(io::Error::other(format!("Invalid asset: {}", item.name)));
        }
        prepare_cache_file(&source, cache, &name, Some(hash))?;
    }
    Ok(show)
}
