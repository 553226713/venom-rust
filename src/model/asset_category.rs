/// A data-driven media-library category.
///
/// Playable media has stable semantic categories. Arbitrary imported files use
/// their sanitized extension so the UI never needs a fixed list of file types.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssetCategory {
    Image,
    Video,
    TestPattern,
    File(String),
}
