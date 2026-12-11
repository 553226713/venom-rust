use std::time::Duration;

use crate::playback::PlaybackSnapshot;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct NodeStatus {
    pub id: String,
    pub online: bool,
    pub ready: bool,
    pub applied_sequence: Option<u64>,
    pub sampled_at: Option<Duration>,
    pub playback: Option<PlaybackSnapshot>,
    pub asset_error: Option<String>,
    pub output_error: Option<String>,
}
