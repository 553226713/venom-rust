use std::time::Duration;

use crate::playback::PlaybackSnapshot;

use super::NodeAssetStatus;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct NodeStatus {
    pub id: String,
    pub online: bool,
    pub ready: bool,
    pub applied_sequence: Option<u64>,
    pub sampled_at: Option<Duration>,
    pub playback: Option<PlaybackSnapshot>,
    pub asset_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<NodeAssetStatus>,
    pub output_error: Option<String>,
}
