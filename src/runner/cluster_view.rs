use std::sync::Arc;

use crate::playback::PlaybackSnapshot;

use crate::media::VideoFrame;

use super::cluster_scene::ClusterScene;

pub struct ClusterView {
    pub session: Option<u64>,
    pub connected: bool,
    pub playback: Option<PlaybackSnapshot>,
    pub expects_media: bool,
    pub hidden: bool,
    pub video_frame: Option<Arc<VideoFrame>>,
    pub scene: Option<ClusterScene>,
    pub asset_error: Option<String>,
}
