use std::sync::Arc;

use crate::media::VideoFrame;

pub enum PreviewContent {
    Pattern,
    Media(Arc<VideoFrame>),
    Loading,
    Transparent,
    Unavailable(String),
}
