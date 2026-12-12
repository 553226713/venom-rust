use std::sync::Arc;

use super::{EditLabel, ProjectState, RevisionId};

#[derive(Clone)]
pub(crate) struct HistoryEntry {
    pub label: EditLabel,
    pub snapshot: Arc<ProjectState>,
    pub from: RevisionId,
    pub to: RevisionId,
}
