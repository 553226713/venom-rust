use crate::model::{AssetMetadata, AssetRef};

/// One immutable content requirement in a published show revision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestAsset {
    pub asset_id: String,
    pub name: String,
    pub content: AssetRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "AssetMetadata::is_empty")]
    pub metadata: AssetMetadata,
}
