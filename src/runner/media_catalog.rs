use std::{
    collections::{HashMap, HashSet},
    io,
    sync::Arc,
};

use crate::{
    media::PcmTrack,
    model::{AssetManifest, AssetRef, Timeline},
    protocol::{NodeAssetState, NodeAssetStatus},
};

use super::{media_key::MediaKey, media_window::MediaWindow, prepared_media::PreparedMedia};

#[derive(Default)]
pub(super) struct MediaCatalog {
    required: Vec<MediaKey>,
    verified: HashSet<AssetRef>,
    window: MediaWindow,
    pub(super) loaded: HashMap<MediaKey, PreparedMedia>,
    pub(super) audio_tracks: Arc<HashMap<AssetRef, Arc<PcmTrack>>>,
    error: Option<(MediaKey, String)>,
}

impl MediaCatalog {
    pub(super) fn refresh(&mut self, timeline: &Timeline) {
        let mut unique = HashSet::new();
        self.required.clear();
        let mut require = |a: &AssetRef| {
            if let Some(key) = MediaKey::new(a, None)
                && unique.insert(a.clone())
            {
                self.required.push(key);
            }
        };
        if let Some(program) = &timeline.program {
            for id in program
                .scene_objects
                .iter()
                .filter_map(|o| o.shape.asset_id())
                .chain(
                    program
                        .layers
                        .iter()
                        .flat_map(|l| &l.cues)
                        .filter_map(|c| c.asset_id.as_deref()),
                )
            {
                if let Some(a) = program.assets.get(id) {
                    require(a);
                }
            }
        } else if !timeline.hidden {
            require(&timeline.cue.asset);
        }
        self.verified.retain(|a| unique.contains(a));
        self.error = None;
        self.seek(timeline, 0, None);
    }

    pub(super) fn seek(&mut self, timeline: &Timeline, frame: u64, pending: Option<u64>) {
        self.window = MediaWindow::at(timeline, frame, pending);
        let count = self.loaded.len();
        self.loaded
            .retain(|key, _| self.window.entries.iter().any(|(k, _)| k == key));
        if count == self.loaded.len() {
            return;
        }
        self.audio_tracks = Arc::new(
            self.loaded
                .iter()
                .filter_map(|(key, media)| media.audio().map(|track| (key.asset.clone(), track)))
                .collect(),
        );
    }

    pub(super) fn ready(&self) -> bool {
        self.required.len() == self.verified.len()
            && self
                .window
                .entries
                .iter()
                .take(self.window.pinned)
                .all(|(key, _)| self.loaded.contains_key(key))
    }

    pub(super) fn missing(&self) -> Option<(MediaKey, bool)> {
        self.window
            .entries
            .iter()
            .find(|(key, _)| !self.loaded.contains_key(key))
            .map(|(key, _)| (key.clone(), true))
            .or_else(|| {
                self.required
                    .iter()
                    .find(|k| !self.verified.contains(&k.asset))
                    .map(|k| (k.clone(), false))
            })
    }

    pub(super) fn complete(&mut self, key: MediaKey, result: io::Result<PreparedMedia>) {
        if !self.required.iter().any(|k| k.asset == key.asset) {
            return;
        }
        match result {
            Ok(media) => {
                self.verified.insert(key.asset.clone());
                if self
                    .error
                    .as_ref()
                    .is_some_and(|(failed, _)| failed.asset == key.asset)
                {
                    self.error = None;
                }
                let Some((_, time)) = self.window.entries.iter().find(|(k, _)| *k == key) else {
                    return;
                };
                if matches!(media, PreparedMedia::Verified) {
                    return;
                }
                media.frame_at(*time);
                if !self.audio_tracks.contains_key(&key.asset)
                    && let Some(track) = media.audio()
                {
                    Arc::make_mut(&mut self.audio_tracks).insert(key.asset.clone(), track);
                }
                self.loaded.insert(key, media);
            }
            Err(error) => {
                self.verified.remove(&key.asset);
                self.error = Some((key, error.to_string()));
            }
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
                let error = self
                    .error
                    .as_ref()
                    .filter(|(key, _)| key.asset.content_id() == Some(content_id));
                let state = if error.is_some() {
                    NodeAssetState::Failed
                } else if self.verified.contains(&asset.content)
                    && self
                        .window
                        .entries
                        .iter()
                        .take(self.window.pinned)
                        .filter(|(k, _)| k.asset == asset.content)
                        .all(|(k, _)| self.loaded.contains_key(k))
                {
                    NodeAssetState::Ready
                } else {
                    NodeAssetState::Waiting
                };
                Some(NodeAssetStatus {
                    transfer: None,
                    content_id: content_id.to_owned(),
                    state,
                    error: error.map(|(_, error)| error.clone()),
                })
            })
            .collect()
    }
}
