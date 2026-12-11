use std::sync::Arc;

use crate::media::VideoFrame;

#[derive(Clone)]
pub enum ClusterContent {
    TestPattern,
    Frame(Arc<VideoFrame>),
    Transparent,
    Unavailable,
}
