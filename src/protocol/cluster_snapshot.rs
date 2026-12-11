use std::time::Duration;

use crate::{model::Show, playback::PlaybackSnapshot};

use super::ScheduledTransport;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct ClusterSnapshot {
    pub session: u64,
    pub show: Show,
    pub server_time: Duration,
    pub current: ScheduledTransport,
    pub pending: Option<ScheduledTransport>,
}

impl ClusterSnapshot {
    pub(crate) fn playback_at(&self, now: Duration) -> (u64, PlaybackSnapshot) {
        let active = self
            .pending
            .filter(|next| next.effective_at <= now)
            .unwrap_or(self.current);
        let playback = active
            .transport
            .snapshot_at((&self.show.timeline).into(), now);
        (active.sequence, playback)
    }
}
