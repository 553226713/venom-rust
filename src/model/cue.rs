use std::num::NonZeroU64;

use super::AssetRef;

/// The first playback slice has a single cue that starts at frame zero.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub asset: AssetRef,
    pub duration_frames: NonZeroU64,
}
