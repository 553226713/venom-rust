use std::{collections::VecDeque, sync::Arc};

use crate::model::Project;

use super::TimelineState;

const MAX_EDITS: usize = 64;

#[derive(Clone)]
pub(in crate::producer) struct TimelineHistory {
    saved: Arc<TimelineState>,
    undo: VecDeque<Arc<TimelineState>>,
    redo: Vec<Arc<TimelineState>>,
}

impl TimelineHistory {
    pub fn new(project: &Project) -> Self {
        Self {
            saved: Arc::new(TimelineState::capture(project)),
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    pub fn changed(&self, project: &Project) -> bool {
        !self.saved.matches(project)
    }

    pub fn mark_saved(&mut self, project: &Project) {
        self.saved = Arc::new(TimelineState::capture(project));
    }

    pub fn record(&mut self, previous: TimelineState) {
        if self.undo.len() == MAX_EDITS {
            self.undo.pop_front();
        }
        self.undo.push_back(Arc::new(previous));
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, project: &mut Project) {
        if let Some(previous) = self.undo.pop_back() {
            self.redo
                .push(Arc::new(Arc::unwrap_or_clone(previous).replace(project)));
        }
    }

    pub fn redo(&mut self, project: &mut Project) {
        if let Some(next) = self.redo.pop() {
            self.undo
                .push_back(Arc::new(Arc::unwrap_or_clone(next).replace(project)));
        }
    }
}
