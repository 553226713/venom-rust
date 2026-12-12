use std::{io, path::Path, sync::Arc, time::Duration};

use crate::model::AssetRef;

use super::{VideoFrame, VideoStream, read_image};

pub(crate) enum VisualMedia {
    Video(VideoStream),
    Image(Arc<VideoFrame>),
}

impl VisualMedia {
    pub(crate) fn open(path: &Path, asset: &AssetRef) -> io::Result<Self> {
        match asset {
            AssetRef::Media { .. } => Ok(Self::Video(VideoStream::open(path.to_owned())?)),
            AssetRef::Image { format, .. } => Ok(Self::Image(Arc::new(read_image(path, *format)?))),
            AssetRef::File { .. } => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "file assets are not playable",
            )),
            AssetRef::TestPattern => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "test pattern does not use file media",
            )),
        }
    }

    pub(crate) fn frame_at(&self, time: Duration) -> Option<Arc<VideoFrame>> {
        match self {
            Self::Video(stream) => stream.frame_at(time),
            Self::Image(frame) => Some(frame.clone()),
        }
    }

    pub(crate) fn error(&self) -> Option<String> {
        match self {
            Self::Video(stream) => stream.error(),
            Self::Image(_) => None,
        }
    }
}
