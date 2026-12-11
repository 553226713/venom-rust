use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    media::{PcmTrack, mix_audio},
    model::{AssetRef, Project},
};

use super::PreviewTransport;

pub(super) struct PreviewAudioPlan {
    pub(super) project: Arc<Project>,
    pub(super) clock: PreviewTransport,
    pub(super) solo: Option<String>,
    pub(super) tracks: Arc<HashMap<AssetRef, PcmTrack>>,
}

impl PreviewAudioPlan {
    pub(super) fn sample(&self, start: Instant, offset: Duration, rate: u32) -> (f32, f32) {
        let Some(position) = self.clock.playing_position(&self.project, start, offset) else {
            return (0.0, 0.0);
        };
        let frame_rate = self.project.frame_rate;
        let frame = u64::try_from(frame_rate.elapsed_frames(position)).unwrap_or(u64::MAX);
        let fractional = position.saturating_sub(frame_rate.frame_time(frame));
        let cues = self.project.scene_at(frame, &[], self.solo.as_deref());
        mix_audio(
            cues,
            |sample| {
                let asset = self.project.asset_for(sample.cue)?;
                let track = self.tracks.get(&asset.content)?;
                Some((sample, track))
            },
            fractional,
            frame_rate,
            rate,
        )
    }
}
