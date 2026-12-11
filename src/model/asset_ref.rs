use super::ImageFormat;

/// A generated pattern or a media identifier resolved by the Asset Manager.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AssetRef {
    TestPattern,
    Media { id: String },
    Image { id: String, format: ImageFormat },
}
