use std::{
    borrow::Cow,
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use crate::model::{AssetCategory, AssetMetadata, AssetRef};

/// The logical ID survives relinking. The content hash is carried by the media reference.
///
/// `source` is a portable relative path for managed assets or an external locator
/// for linked assets.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectAsset {
    pub id: String,
    pub name: String,
    pub source: PathBuf,
    pub content: AssetRef,
    #[serde(default)]
    pub managed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "AssetMetadata::is_empty")]
    pub metadata: AssetMetadata,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub tags: BTreeSet<String>,
}

impl ProjectAsset {
    pub fn duration(&self) -> Option<std::time::Duration> {
        self.metadata.duration
    }

    pub fn is_video(&self) -> bool {
        self.content.is_video()
    }

    pub fn is_image(&self) -> bool {
        self.content.is_image()
    }

    pub fn is_playable(&self) -> bool {
        self.content.is_playable()
    }

    pub fn category(&self) -> AssetCategory {
        self.content.category()
    }

    pub fn matches_query(&self, query: &str, folder_name: Option<&str>) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.name.to_lowercase().contains(&query)
            || self.display_name().to_lowercase().contains(&query)
            || self
                .tags
                .iter()
                .any(|tag| tag.to_lowercase().contains(&query))
            || folder_name.is_some_and(|name| name.to_lowercase().contains(&query))
    }

    pub fn source_file_name(&self) -> Option<&Path> {
        self.source.file_name().map(Path::new)
    }

    pub fn display_name(&self) -> Cow<'_, str> {
        let stem = self
            .name
            .rsplit_once('.')
            .map_or(self.name.as_str(), |(stem, _)| stem);
        if stem.len() >= 32 && stem.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let kind = match self.content {
                AssetRef::Image { .. } => "Image",
                AssetRef::Media { .. } => "Video",
                AssetRef::File { .. } => "File",
                AssetRef::TestPattern => "Test pattern",
            };
            return Cow::Owned(format!("{kind} · {}…", &stem[..8]));
        }
        Cow::Borrowed(&self.name)
    }
}
