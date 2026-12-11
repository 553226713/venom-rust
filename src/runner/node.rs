use crate::{
    model::Show,
    playback::{Clock, PlaybackCommand, PlaybackEngine, PlaybackSnapshot},
};

pub struct Runner<C> {
    id: String,
    show: Show,
    playback: PlaybackEngine<C>,
}

impl<C: Clock> Runner<C> {
    pub fn new(id: String, show: Show, clock: C) -> Self {
        let playback = PlaybackEngine::new(&show.timeline, clock);
        Self { id, show, playback }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn show(&self) -> &Show {
        &self.show
    }

    pub fn apply(&mut self, command: PlaybackCommand) {
        self.playback.apply(command);
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.playback.snapshot()
    }
}
