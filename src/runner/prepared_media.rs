use std::{io, num::NonZeroU32, path::Path, sync::Arc, time::Duration};

use crate::{
    media::{PcmTrack, VideoFrame, VisualMedia, read_audio},
    model::AssetRef,
};

pub(super) enum PreparedMedia {
    Verified,
    Model(Arc<crate::model::MeshModel>),
    Media {
        visual: VisualMedia,
        audio: Option<Arc<PcmTrack>>,
    },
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
        Ok(Self::Media { visual, audio })
    }

    pub(super) fn frame_at(&self, position: Duration) -> Option<Arc<VideoFrame>> {
        match self {
            Self::Media { visual, .. } => visual.frame_at(position),
            _ => None,
        }
    }

    pub(super) fn error(&self) -> Option<String> {
        match self {
            Self::Media { visual, .. } => visual.error(),
            _ => None,
        }
    }

    pub(super) fn audio(&self) -> Option<Arc<PcmTrack>> {
        match self {
            Self::Media { audio, .. } => audio.clone(),
            _ => None,
        }
    }
}
