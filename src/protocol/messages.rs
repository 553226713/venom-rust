use std::time::Duration;

use crate::playback::PlaybackSnapshot;

use super::{ClusterSnapshot, CommandRequest, NodeReport, NodeStatus};

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum Request {
    Poll(NodeReport),
    Status,
    Command(CommandRequest),
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum Response {
    Snapshot(Box<ClusterSnapshot>),
    Status {
        session: u64,
        revision: u64,
        accepted_sequence: u64,
        pending_at: Option<Duration>,
        playback: PlaybackSnapshot,
        nodes: Vec<NodeStatus>,
    },
    Scheduled {
        sequence: u64,
        effective_at: Duration,
    },
    Rejected(String),
}
