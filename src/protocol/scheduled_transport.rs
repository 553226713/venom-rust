use std::time::Duration;

use crate::playback::Transport;

#[derive(Debug, Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct ScheduledTransport {
    pub(crate) sequence: u64,
    pub(crate) effective_at: Duration,
    pub(crate) transport: Transport,
}
