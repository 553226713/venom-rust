use super::{AssetCategory, ImageFormat, VideoFormat};

/// A generated pattern or a media identifier resolved by the Asset Manager.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AssetRef {
    TestPattern,
    Media {
        id: String,
        #[serde(default)]
        format: VideoFormat,
    },
    Image {
        id: String,
        format: ImageFormat,
    },
    /// Any other imported file. It is stored and published like media, but it
    /// cannot be decoded into a visual source.
    File {
        id: String,
        extension: String,
    },
}

impl AssetRef {
    /// Returns the immutable content identifier for file-backed media.
    pub fn content_id(&self) -> Option<&str> {
        match self {
            Self::TestPattern => None,
            Self::Media { id, .. } | Self::Image { id, .. } | Self::File { id, .. } => Some(id),
        }
    }

    /// Returns the canonical cache extension without trusting a source path.
    pub fn extension(&self) -> Option<&str> {
        match self {
            Self::TestPattern => None,
            Self::Media { format, .. } => Some(format.extension()),
            Self::Image { format, .. } => Some(format.extension()),
            Self::File { extension, .. } => Some(extension),
        }
    }

    pub fn is_video(&self) -> bool {
        matches!(self, Self::Media { .. })
    }

    pub fn is_image(&self) -> bool {
        matches!(self, Self::Image { .. })
    }

    pub fn is_playable(&self) -> bool {
        !matches!(self, Self::File { .. })
    }

    pub fn category(&self) -> AssetCategory {
        match self {
            Self::Media { .. } => AssetCategory::Video,
            Self::Image { .. } => AssetCategory::Image,
            Self::TestPattern => AssetCategory::TestPattern,
            Self::File { extension, .. } => AssetCategory::File(extension.clone()),
        }
    }
}
