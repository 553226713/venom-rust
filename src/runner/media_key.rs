use crate::model::AssetRef;

/// Overlapping video cues can request different source times concurrently.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct MediaKey {
    pub(super) asset: AssetRef,
    pub(super) decoder: Option<(usize, usize)>,
}

impl MediaKey {
    pub(super) fn new(asset: &AssetRef, decoder: Option<(usize, usize)>) -> Option<Self> {
        match asset {
            AssetRef::TestPattern => None,
            AssetRef::Image { .. } => Some(Self {
                asset: asset.clone(),
                decoder: None,
            }),
            AssetRef::Media { .. } => Some(Self {
                asset: asset.clone(),
                decoder: decoder.map(|(track, cue)| (track, cue % 2)),
            }),
            AssetRef::File { extension, .. } if matches!(extension.as_str(), "glb" | "obj") => {
                Some(Self {
                    asset: asset.clone(),
                    decoder: None,
                })
            }
            AssetRef::File { .. } => None,
        }
    }
}
