use std::time::Duration;

use crate::playback::PlaybackSnapshot;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct NodeReport {
    pub id: String,
    pub session: Option<u64>,
    pub prepared_revision: Option<u64>,
    pub applied_sequence: Option<u64>,
    pub sampled_at: Option<Duration>,
    pub playback: Option<PlaybackSnapshot>,
    pub asset_error: Option<String>,
    pub output_error: Option<String>,
    #[serde(default)]
    pub supports_program: bool,
    #[serde(default)]
    pub program_revision: Option<u64>,
}
