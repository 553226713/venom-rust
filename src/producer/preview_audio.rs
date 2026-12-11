use std::{
    collections::{HashMap, HashSet},
    io,
    num::NonZeroU32,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::{
    media::read_video_audio,
    model::{AssetRef, Project},
    project_file,
};

use super::{Document, PreviewTransport, preview_audio_plan::PreviewAudioPlan};

/// Holds immutable audio plans. The device callback takes a snapshot once per buffer.
#[derive(Clone, Default)]
pub struct PreviewAudio {
    plan: Arc<Mutex<Option<Arc<PreviewAudioPlan>>>>,
}

impl PreviewAudio {
    pub fn load(document: &Document, rate: NonZeroU32) -> io::Result<Self> {
        let mut tracks = HashMap::new();
        for (asset, path) in Self::sources(document) {
            if let Some(track) = read_video_audio(&path, rate.get()).map_err(|error| {
                io::Error::new(error.kind(), format!("{}: {error}", path.display()))
            })? {
                tracks.insert(asset, track);
            }
        }
        let audio = Self::default();
        *audio.plan.lock().unwrap() = Some(Arc::new(PreviewAudioPlan {
            project: Arc::new(document.project().clone()),
            clock: PreviewTransport::default(),
            solo: None,
            tracks: Arc::new(tracks),
        }));
        Ok(audio)
    }

    pub fn sources(document: &Document) -> Vec<(AssetRef, PathBuf)> {
        let project = document.project();
        let used: HashSet<_> = project
            .layers
            .iter()
            .flat_map(|layer| &layer.cues)
            .filter_map(|cue| cue.asset_id.as_deref())
            .collect();
        let mut unique = HashSet::new();
        project
            .assets
            .iter()
            .filter(|asset| {
                used.contains(asset.id.as_str())
                    && matches!(&asset.content, AssetRef::Media { .. })
                    && unique.insert(&asset.content)
            })
            .map(|asset| {
                (
                    asset.content.clone(),
                    project_file::asset_path(document.path(), asset),
                )
            })
            .collect()
    }

    pub fn sync(&self, project: &Project, clock: &PreviewTransport, solo: Option<&str>) {
        let previous = self.plan.lock().unwrap().clone();
        if let Some(previous) = previous {
            let project = if previous.project.as_ref() == project {
                previous.project.clone()
            } else {
                Arc::new(project.clone())
            };
            let next = Arc::new(PreviewAudioPlan {
                project,
                clock: clock.clone(),
                solo: solo.map(str::to_owned),
                tracks: previous.tracks.clone(),
            });
            *self.plan.lock().unwrap() = Some(next);
        }
    }

    pub fn samples(
        &self,
        start: Instant,
        rate: u32,
        count: usize,
    ) -> impl Iterator<Item = (f32, f32)> {
        let plan = self.plan.try_lock().ok().and_then(|plan| plan.clone());
        (0..count).map(move |index| {
            let offset = Duration::from_nanos(index as u64 * 1_000_000_000 / u64::from(rate));
            plan.as_ref()
                .map_or((0.0, 0.0), |plan| plan.sample(start, offset, rate))
        })
    }
}
