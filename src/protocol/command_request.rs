use crate::playback::PlaybackCommand;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct CommandRequest {
    pub session: u64,
    pub revision: u64,
    pub sequence: u64,
    pub command: PlaybackCommand,
}
