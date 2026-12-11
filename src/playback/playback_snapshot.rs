use super::PlaybackState;

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackSnapshot {
    pub frame: u64,
    pub state: PlaybackState,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub go_armed: bool,
}
