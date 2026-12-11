use std::num::NonZeroU64;

use crate::model::CueEffects;

use super::VisualPlacement;

/// A half-open interval in project frames. A missing asset uses the test pattern.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaCue {
    pub id: String,
    pub start_frame: u64,
    pub duration_frames: NonZeroU64,
    pub source_in_frame: u64,
    pub asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_id: Option<String>,
    pub output_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<VisualPlacement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "CueEffects::is_default")]
    pub effects: CueEffects,
}

impl MediaCue {
    pub fn end_frame(&self) -> u64 {
        self.start_frame.saturating_add(self.duration_frames.get())
    }

    pub fn crossfade_from(&self, left: &Self) -> Option<u64> {
        let length = self
            .effects
            .crossfade_frames
            .min(self.duration_frames.get())
            .min(left.duration_frames.get());
        (left.end_frame() == self.start_frame && self.output_id == left.output_id && length >= 2)
            .then_some(length)
    }

    pub fn source_frame_at(&self, frame: u64) -> Option<u64> {
        let offset = frame.checked_sub(self.start_frame)?;
        if offset >= self.duration_frames.get() {
            return None;
        }
        self.source_in_frame.checked_add(offset)
    }
}
