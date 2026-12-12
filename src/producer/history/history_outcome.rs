use super::{ChangeSet, EditLabel, HistoryDirection};

#[derive(Clone, Debug)]
pub struct HistoryOutcome {
    pub direction: HistoryDirection,
    pub label: EditLabel,
    pub change: ChangeSet,
}
