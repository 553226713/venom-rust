use std::time::Duration;

use crate::playback::PlaybackSnapshot;

use super::NodeAssetStatus;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct NodeReport {
    pub id: String,
    pub session: Option<u64>,
    pub prepared_revision: Option<u64>,
    pub applied_sequence: Option<u64>,
    pub sampled_at: Option<Duration>,
    pub playback: Option<PlaybackSnapshot>,
    pub asset_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<NodeAssetStatus>,
    #[serde(default)]
    pub outputs: Box<[String]>,
    #[serde(default)]
    pub peaks: Option<[u8; 2]>,
    pub output_error: Option<String>,
    #[serde(default)]
    pub supports_program: bool,
    #[serde(default)]
    pub program_revision: Option<u64>,
}
