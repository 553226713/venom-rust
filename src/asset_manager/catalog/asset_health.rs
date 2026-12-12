/// Availability and integrity state derived from the current project store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetHealth {
    Ready,
    Missing,
    Corrupt,
    Unreadable,
}

impl AssetHealth {
    pub fn has_issue(self) -> bool {
        self != Self::Ready
    }
}
