use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::ManifestAsset;

/// Immutable, content-addressed media requirements for one show revision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetManifest {
    pub version: u32,
    pub show_id: String,
    pub show_revision: u64,
    pub digest: String,
    pub assets: Vec<ManifestAsset>,
}

impl AssetManifest {
    pub const VERSION: u32 = 1;

    pub fn new(show_id: String, show_revision: u64, mut assets: Vec<ManifestAsset>) -> Self {
        assets.sort_by(|left, right| {
            left.content
                .content_id()
                .cmp(&right.content.content_id())
                .then_with(|| left.asset_id.cmp(&right.asset_id))
        });
        assets.dedup_by(|left, right| left.content == right.content);
        let mut manifest = Self {
            version: Self::VERSION,
            show_id,
            show_revision,
            digest: String::new(),
            assets,
        };
        manifest.digest = manifest.calculate_digest();
        manifest
    }

    pub fn calculate_digest(&self) -> String {
        #[derive(serde::Serialize)]
        struct Payload<'a> {
            version: u32,
            show_id: &'a str,
            show_revision: u64,
            assets: &'a [ManifestAsset],
        }
        let bytes = serde_json::to_vec(&Payload {
            version: self.version,
            show_id: &self.show_id,
            show_revision: self.show_revision,
            assets: &self.assets,
        })
        .expect("manifest serialization cannot fail");
        format!("{:x}", Sha256::digest(bytes))
    }

    pub fn is_valid(&self) -> bool {
        self.digest == self.calculate_digest()
    }

    pub fn by_content_id(&self) -> BTreeMap<&str, &ManifestAsset> {
        self.assets
            .iter()
            .filter_map(|asset| asset.content.content_id().map(|id| (id, asset)))
            .collect()
    }
}

#[cfg(test)]
mod tests;
