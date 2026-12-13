/// Per-content preparation state reported by a Runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NodeAssetState {
    Waiting,
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NodeAssetStatus {
    pub content_id: String,
    pub state: NodeAssetState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
