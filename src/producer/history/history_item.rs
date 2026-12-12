use super::EditLabel;

#[derive(Clone, Debug)]
pub struct HistoryItem {
    pub label: EditLabel,
    pub index: usize,
}
