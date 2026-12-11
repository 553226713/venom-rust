use std::{borrow::Cow, path::PathBuf, time::Duration};

use crate::model::AssetRef;

/// The logical ID survives relinking. The content hash is carried by the media reference.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectAsset {
    pub id: String,
    pub name: String,
    pub source: PathBuf,
    pub content: AssetRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_duration: Option<Duration>,
}

impl ProjectAsset {
    pub fn display_name(&self) -> Cow<'_, str> {
        let stem = self
            .name
            .rsplit_once('.')
            .map_or(self.name.as_str(), |(stem, _)| stem);
        if stem.len() >= 32 && stem.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let kind = match self.content {
                AssetRef::Image { .. } => "Image",
                AssetRef::Media { .. } => "Video",
                AssetRef::TestPattern => "Test pattern",
            };
            return Cow::Owned(format!("{kind} · {}…", &stem[..8]));
        }
        Cow::Borrowed(&self.name)
    }
}
