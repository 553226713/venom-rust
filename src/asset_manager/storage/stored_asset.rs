use std::path::PathBuf;

use crate::model::{AssetMetadata, AssetRef};

/// Immutable content that has been verified and placed in a project store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAsset {
    pub content: AssetRef,
    /// Portable path relative to the project file.
    pub source: PathBuf,
    pub size_bytes: u64,
    pub metadata: AssetMetadata,
}
