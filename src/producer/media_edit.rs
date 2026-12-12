use std::{io, num::NonZeroU64, path::Path, sync::atomic::AtomicBool, time::Duration};

use crate::{
    asset_manager::ProjectAssetStore,
    media::VideoProbe,
    model::{AssetRef, MediaCue, Project, ProjectAsset, ProjectLayer},
    project_file,
};

pub(super) fn import(project_path: &Path, source: &Path) -> io::Result<ProjectAsset> {
    let stored = ProjectAssetStore::new(project_path)?.ingest(
        source,
        &AtomicBool::new(false),
        &mut |_, _| {},
    )?;
    let name = source
        .file_name()
        .ok_or_else(|| io::Error::other("Media file needs a name"))?;
    Ok(ProjectAsset {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string_lossy().into_owned(),
        source: stored.source,
        content: stored.content,
        managed: true,
        size_bytes: Some(stored.size_bytes),
        metadata: stored.metadata,
        folder_id: None,
        tags: Default::default(),
    })
}

pub(super) fn place(
    project: &mut Project,
    project_path: &Path,
    id: &str,
    track_id: Option<&str>,
    start_frame: u64,
    (cue_id, placement): (String, Option<crate::model::VisualPlacement>),
) -> io::Result<()> {
    let asset = project
        .assets
        .iter()
        .find(|asset| asset.id == id)
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "Media is no longer in the library")
        })?;
    let source = project_file::asset_path(project_path, asset);
    if !source.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Locate the missing media before adding a cue",
        ));
    }
    let duration = match asset.content {
        AssetRef::Media { .. } => asset
            .duration()
            .map_or(VideoProbe::open(&source)?.duration, |duration| duration),
        AssetRef::Image { .. } => Duration::from_secs(5),
        AssetRef::File { .. } => {
            return Err(io::Error::other(
                "File assets cannot be placed on the timeline",
            ));
        }
        AssetRef::TestPattern => return Err(io::Error::other("Expected a media file")),
    };
    let duration_frames = u64::try_from(project.frame_rate.covering_frames(duration))
        .ok()
        .and_then(NonZeroU64::new)
        .ok_or_else(|| io::Error::other("Media duration exceeds the timeline range"))?;
    insert_cue(
        project,
        track_id,
        MediaCue {
            id: cue_id,
            start_frame,
            duration_frames,
            source_in_frame: 0,
            asset_id: Some(id.to_owned()),
            surface_id: None,
            output_id: None,
            placement,
            group_id: None,
            effects: Default::default(),
        },
    )
}

pub(super) fn insert_cue(
    project: &mut Project,
    track_id: Option<&str>,
    cue: MediaCue,
) -> io::Result<()> {
    let track = match track_id {
        Some(id) => project
            .layers
            .iter()
            .position(|track| track.id == id)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "Target track no longer exists")
            })?,
        None => 0,
    };
    if cue.id.trim().is_empty() || project.cue(&cue.id).is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Cue ID is already in use",
        ));
    }
    let end = cue
        .start_frame
        .checked_add(cue.duration_frames.get())
        .ok_or_else(|| io::Error::other("Cue exceeds the timeline range"))?;
    if project.layers.is_empty() {
        project.layers.push(new_track(project));
    }
    project.layers[track].ensure_unlocked()?;
    let cues = &mut project.layers[track].cues;
    let index = cues.partition_point(|existing| existing.end_frame() <= cue.start_frame);
    if cues.get(index).is_some_and(|cue| cue.start_frame < end) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Cue overlaps another cue on the target track",
        ));
    }
    cues.insert(index, cue);
    Ok(())
}

pub(super) fn new_track(project: &Project) -> ProjectLayer {
    let mut number = project.layers.len() + 1;
    let name = loop {
        let name = if number == 1 {
            "Picture".into()
        } else {
            format!("Picture {number}")
        };
        if !project.layers.iter().any(|layer| layer.name == name) {
            break name;
        }
        number += 1;
    };
    ProjectLayer {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        settings: Default::default(),
        cues: Vec::new(),
    }
}
