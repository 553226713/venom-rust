use std::{io, num::NonZeroU32, path::Path, sync::Arc, time::Duration};

use crate::{
    media::{PcmTrack, VideoFrame, VisualMedia, read_audio},
    model::AssetRef,
};

pub(super) struct PreparedMedia {
    visual: VisualMedia,
    audio: Option<Arc<PcmTrack>>,
}

impl PreparedMedia {
    pub(super) fn open(
        path: &Path,
        asset: &AssetRef,
        rate: Option<NonZeroU32>,
    ) -> io::Result<Self> {
        let visual = VisualMedia::open(path, asset)?;
        let audio = match (&visual, rate) {
            (VisualMedia::Video(stream), Some(rate)) => {
                read_audio(path, rate.get(), stream.origin_nanos)?.map(Arc::new)
            }
            _ => None,
        };
        Ok(Self { visual, audio })
    }

    pub(super) fn frame_at(&self, position: Duration) -> Option<Arc<VideoFrame>> {
        self.visual.frame_at(position)
    }

    pub(super) fn error(&self) -> Option<String> {
        self.visual.error()
    }

    pub(super) fn audio(&self) -> Option<Arc<PcmTrack>> {
        self.audio.clone()
    }
}
