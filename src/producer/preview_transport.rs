use std::time::{Duration, Instant};

use crate::{
    model::Project,
    playback::{Clock, MonotonicClock, PlaybackCommand, PlaybackSnapshot, Transport},
};

/// Producer preview transport. It uses the same frame clock as the Runner.
#[derive(Clone, Default)]
pub struct PreviewTransport {
    clock: MonotonicClock,
    transport: Transport,
}

impl PreviewTransport {
    pub fn apply(&mut self, project: &Project, command: PlaybackCommand) {
        if project.duration_frames() != 0 {
            self.transport
                .apply_at(project.into(), command, self.clock.now());
        }
    }

    pub(crate) fn playing_position(
        &self,
        project: &Project,
        start: Instant,
        offset: Duration,
    ) -> Option<Duration> {
        self.transport
            .playing_position(project.into(), self.clock.at(start).saturating_add(offset))
    }

    pub fn snapshot(&self, project: &Project) -> PlaybackSnapshot {
        self.transport.snapshot_at(project.into(), self.clock.now())
    }
}
