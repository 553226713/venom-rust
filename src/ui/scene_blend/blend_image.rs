use std::sync::Arc;

use venom::media::VideoFrame;

use crate::scene_geometry::PATTERN_COLORS;

#[derive(Clone, Default)]
pub enum BlendImage {
    #[default]
    Transparent,
    Pattern,
    Media(Arc<VideoFrame>),
}

impl BlendImage {
    pub(super) fn size(&self) -> [u32; 2] {
        match self {
            Self::Transparent => [1, 1],
            Self::Pattern => [8, 1],
            Self::Media(frame) => frame.size().map(|size| size as u32),
        }
    }

    pub(super) fn with_pixels(&self, upload: impl FnOnce(&[u8])) {
        match self {
            Self::Transparent => upload(&[0; 4]),
            Self::Pattern => {
                let bars = PATTERN_COLORS.map(|color| color.to_array());
                upload(bars.as_flattened());
            }
            Self::Media(frame) => upload(frame.rgba()),
        }
    }
}
