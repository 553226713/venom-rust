use std::{
    collections::{HashMap, HashSet},
    io,
    sync::Arc,
    time::Duration,
};

use crate::{
    media::PcmTrack,
    model::{AssetManifest, AssetRef, Timeline},
    protocol::{NodeAssetState, NodeAssetStatus},
};

use super::{media_key::MediaKey, prepared_media::PreparedMedia};

#[derive(Default)]
pub(super) struct MediaCatalog {
    required: Vec<(MediaKey, Duration)>,
    pub(super) loaded: HashMap<MediaKey, PreparedMedia>,
    pub(super) audio_tracks: Arc<HashMap<AssetRef, Arc<PcmTrack>>>,
    error: Option<(MediaKey, String)>,
}

impl MediaCatalog {
    pub(super) fn refresh(&mut self, timeline: &Timeline) {
        let mut unique = HashSet::new();
        self.required.clear();
        if let Some(program) = &timeline.program {
            for (track, layer) in program.layers.iter().enumerate() {
                for (index, cue) in layer.cues.iter().enumerate() {
                    if let Some(key) = cue
                        .asset_id
                        .as_ref()
                        .and_then(|id| program.assets.get(id))
                        .and_then(|asset| MediaKey::new(asset, Some((track, index))))
                        && unique.insert(key.clone())
                    {
                        self.required
                            .push((key, timeline.frame_rate.frame_time(cue.source_in_frame)));
                    }
                }
            }
        } else if !timeline.hidden
            && let Some(key) = MediaKey::new(&timeline.cue.asset, None)
        {
            unique.insert(key.clone());
            self.required.push((key, Duration::ZERO));
        }
        self.loaded.retain(|key, _| unique.contains(key));
        self.audio_tracks = Arc::new(
            self.loaded
                .iter()
                .filter_map(|(key, media)| media.audio().map(|track| (key.asset.clone(), track)))
                .collect(),
        );
        self.error = None;
    }

    pub(super) fn missing(&self) -> Option<MediaKey> {
        self.required
            .iter()
            .find(|(key, _)| !self.loaded.contains_key(key))
            .map(|(key, _)| key.clone())
    }

    pub(super) fn complete(&mut self, key: MediaKey, result: io::Result<PreparedMedia>) {
        let Some((_, time)) = self.required.iter().find(|(required, _)| required == &key) else {
            return;
        };
        match result {
            Ok(media) => {
                media.frame_at(*time);
                if !self.audio_tracks.contains_key(&key.asset)
                    && let Some(track) = media.audio()
                {
                    Arc::make_mut(&mut self.audio_tracks).insert(key.asset.clone(), track);
                }
                if self
                    .error
                    .as_ref()
                    .is_some_and(|(failed, _)| failed == &key)
                {
                    self.error = None;
                }
                self.loaded.insert(key, media);
            }
            Err(error) => self.error = Some((key, error.to_string())),
        }
    }

    pub(super) fn error(&self) -> Option<String> {
        self.error
            .as_ref()
            .map(|(_, error)| error.clone())
            .or_else(|| self.loaded.values().find_map(PreparedMedia::error))
    }

    pub(super) fn statuses(&self, manifest: &AssetManifest) -> Vec<NodeAssetStatus> {
        manifest
            .assets
            .iter()
            .filter_map(|asset| {
                let content_id = asset.content.content_id()?;
                let required: Vec<_> = self
                    .required
                    .iter()
                    .filter(|(key, _)| key.asset.content_id() == Some(content_id))
                    .map(|(key, _)| key)
                    .collect();
                let error = self
                    .error
                    .as_ref()
                    .filter(|(key, _)| key.asset.content_id() == Some(content_id));
                let state = if error.is_some() {
                    NodeAssetState::Failed
                } else if !required.is_empty()
                    && required.iter().all(|key| self.loaded.contains_key(*key))
                {
                    NodeAssetState::Ready
                } else {
                    NodeAssetState::Waiting
                };
                Some(NodeAssetStatus {
                    content_id: content_id.to_owned(),
                    state,
                    error: error.map(|(_, error)| error.clone()),
                })
            })
            .collect()
    }
}
