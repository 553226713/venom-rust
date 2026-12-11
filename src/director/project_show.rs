use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    num::NonZeroU64,
    path::Path,
    sync::Arc,
};

use crate::{
    asset_manager::cache_filename,
    media::VideoProbe,
    model::{AssetRef, Cue, Program, Project, Show, Timeline},
    project_file,
};

/// Builds a published, path-independent snapshot from a validated project.
pub fn project_show(path: &Path) -> io::Result<(Show, Vec<String>)> {
    build_project_show(project_file::load(path)?, path, None)
}

pub fn prepare_local_show(project: Project, path: &Path, cache: &Path) -> io::Result<Show> {
    build_project_show(project, path, Some(cache)).map(|(show, _)| show)
}

fn build_project_show(
    project: Project,
    path: &Path,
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
        .collect();
    let mut assets = BTreeMap::new();
    let mut video_durations = BTreeMap::new();
    let mut files = BTreeSet::new();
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
        let filename = match &asset.content {
            AssetRef::Media { id } => cache_filename(id, "mp4"),
            AssetRef::Image { id, format } => cache_filename(id, format.extension()),
            AssetRef::TestPattern => None,
        };
        if let Some(filename) = filename {
            if let Some(cache) = cache
                && !files.contains(&filename)
            {
                fs::copy(&source, cache.join(&filename))?;
            }
            files.insert(filename);
        }
        assets.insert(asset.id.clone(), asset.content.clone());
    }
    Ok((
        Show {
            revision: 1,
            timeline: Timeline {
                frame_rate: project.frame_rate,
                cue: Cue {
                    asset: AssetRef::TestPattern,
                    duration_frames,
                },
                hidden: layers.is_empty(),
                program: Some(Arc::new(Program {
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
