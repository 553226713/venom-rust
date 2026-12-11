use crate::model::Timeline;

use super::{Clock, PlaybackCommand, PlaybackSnapshot, Transport};

pub struct PlaybackEngine<C> {
    clock: C,
    timeline: Timeline,
    transport: Transport,
}

impl<C: Clock> PlaybackEngine<C> {
    pub fn new(timeline: &Timeline, clock: C) -> Self {
        Self {
            clock,
            timeline: timeline.clone(),
            transport: Transport::default(),
        }
    }

    pub fn apply(&mut self, command: PlaybackCommand) {
        self.transport
            .apply_at((&self.timeline).into(), command, self.clock.now());
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.transport
            .snapshot_at((&self.timeline).into(), self.clock.now())
    }
}
