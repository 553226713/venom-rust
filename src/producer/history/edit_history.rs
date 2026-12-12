use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::model::Project;

use super::{
    EditLabel, HistoryDirection, HistoryEntry, HistoryItem, HistoryOutcome, MergeKey, ProjectState,
    RevisionId,
};

const MAX_STEPS: usize = 256;
const MAX_BYTES: usize = 512 * 1024 * 1024;
const MERGE_WINDOW: Duration = Duration::from_millis(750);

#[derive(Clone)]
pub struct EditHistory {
    current: RevisionId,
    saved: RevisionId,
    next_revision: u64,
    base_index: usize,
    undo: VecDeque<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    bytes: usize,
    max_steps: usize,
    max_bytes: usize,
    last_merge: Option<(MergeKey, Instant)>,
}

impl EditHistory {
    pub fn new(_project: &Project) -> Self {
        Self {
            current: RevisionId(0),
            saved: RevisionId(0),
            next_revision: 1,
            base_index: 0,
            undo: VecDeque::new(),
            redo: Vec::new(),
            bytes: 0,
            max_steps: MAX_STEPS,
            max_bytes: MAX_BYTES,
            last_merge: None,
        }
    }

    pub fn with_limits(project: &Project, max_steps: usize, max_bytes: usize) -> Self {
        let mut history = Self::new(project);
        history.max_steps = max_steps.max(1);
        history.max_bytes = max_bytes;
        history
    }

    pub fn dirty(&self) -> bool {
        self.current != self.saved
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.current;
        self.last_merge = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&EditLabel> {
        self.undo.back().map(|entry| &entry.label)
    }

    pub fn redo_label(&self) -> Option<&EditLabel> {
        self.redo.last().map(|entry| &entry.label)
    }

    pub fn current_index(&self) -> usize {
        self.base_index + self.undo.len()
    }

    pub fn base_index(&self) -> usize {
        self.base_index
    }

    pub fn items(&self) -> Vec<HistoryItem> {
        let mut items = Vec::with_capacity(self.undo.len() + self.redo.len());
        for (index, entry) in self.undo.iter().enumerate() {
            items.push(HistoryItem {
                label: entry.label.clone(),
                index: self.base_index + index + 1,
            });
        }
        for (offset, entry) in self.redo.iter().rev().enumerate() {
            items.push(HistoryItem {
                label: entry.label.clone(),
                index: self.base_index + self.undo.len() + offset + 1,
            });
        }
        items
    }

    pub fn record(
        &mut self,
        label: EditLabel,
        before: ProjectState,
        merge: Option<MergeKey>,
    ) -> RevisionId {
        let from = self.current;
        let to = self.allocate_revision();
        self.clear_redo();

        let now = Instant::now();
        let can_merge = merge.is_some()
            && self.undo.back().is_some_and(|entry| entry.to == from)
            && self.last_merge.as_ref().is_some_and(|(key, at)| {
                Some(key) == merge.as_ref() && now.duration_since(*at) <= MERGE_WINDOW
            });
        if can_merge {
            let merge = merge.expect("merge checked above");
            let entry = self.undo.back_mut().expect("merge checked above");
            entry.to = to;
            self.current = to;
            self.last_merge = Some((merge, now));
            return to;
        }

        self.bytes += before.estimated_bytes();
        self.undo.push_back(HistoryEntry {
            label,
            snapshot: Arc::new(before),
            from,
            to,
        });
        self.current = to;
        self.last_merge = merge.map(|key| (key, now));
        self.trim();
        to
    }

    pub fn undo(&mut self, project: &mut Project) -> Option<HistoryOutcome> {
        let entry = self.undo.pop_back()?;
        let HistoryEntry {
            label,
            snapshot,
            from,
            to,
            ..
        } = entry;
        let change = snapshot.change(project);
        let current = Arc::new(ProjectState::capture(project));
        self.bytes += current.estimated_bytes();
        self.redo.push(HistoryEntry {
            label: label.clone(),
            snapshot: current,
            from,
            to,
        });
        Arc::unwrap_or_clone(snapshot).restore(project);
        self.current = from;
        self.last_merge = None;
        self.trim();
        Some(HistoryOutcome {
            direction: HistoryDirection::Undo,
            label,
            change,
        })
    }

    pub fn redo(&mut self, project: &mut Project) -> Option<HistoryOutcome> {
        let entry = self.redo.pop()?;
        let HistoryEntry {
            label,
            snapshot,
            from,
            to,
            ..
        } = entry;
        let change = snapshot.change(project);
        let current = Arc::new(ProjectState::capture(project));
        self.bytes += current.estimated_bytes();
        self.undo.push_back(HistoryEntry {
            label: label.clone(),
            snapshot: current,
            from,
            to,
        });
        Arc::unwrap_or_clone(snapshot).restore(project);
        self.current = to;
        self.last_merge = None;
        self.trim();
        Some(HistoryOutcome {
            direction: HistoryDirection::Redo,
            label,
            change,
        })
    }

    pub fn goto(&mut self, index: usize, project: &mut Project) -> Option<HistoryOutcome> {
        let target = index.clamp(
            self.base_index,
            self.base_index + self.undo.len() + self.redo.len(),
        );
        let target = target - self.base_index;
        let mut outcome = None;
        while self.undo.len() > target {
            outcome = self.undo(project);
        }
        while self.undo.len() < target {
            outcome = self.redo(project);
        }
        outcome
    }

    fn allocate_revision(&mut self) -> RevisionId {
        let revision = RevisionId(self.next_revision);
        self.next_revision = self.next_revision.saturating_add(1);
        revision
    }

    fn clear_redo(&mut self) {
        for entry in self.redo.drain(..) {
            self.bytes = self.bytes.saturating_sub(entry.snapshot.estimated_bytes());
        }
    }

    fn trim(&mut self) {
        while self.undo.len() > self.max_steps
            || (self.bytes > self.max_bytes && self.undo.len() > 1)
        {
            if let Some(entry) = self.undo.pop_front() {
                self.bytes = self.bytes.saturating_sub(entry.snapshot.estimated_bytes());
                self.base_index = self.base_index.saturating_add(1);
            } else {
                break;
            }
        }
    }
}
