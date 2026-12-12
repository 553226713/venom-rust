use super::AssetHealth;

/// Current health and timeline usage for one library entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetStatus {
    pub health: AssetHealth,
    pub detail: Option<String>,
    pub cue_ids: Vec<String>,
}

impl AssetStatus {
    pub fn is_used(&self) -> bool {
        !self.cue_ids.is_empty()
    }
}
