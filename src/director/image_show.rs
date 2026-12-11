use std::{
    io,
    num::{NonZeroU32, NonZeroU64},
    path::Path,
};

use crate::{
    asset_manager::{cache_filename, sha256},
    media::image_format,
    model::{AssetRef, Cue, FrameRate, Show, Timeline},
};

pub fn image_show(path: &Path, seconds: NonZeroU64) -> io::Result<(Show, String)> {
    let id = sha256(path)?;
    let format = image_format(path)?;
    let rate = NonZeroU32::new(30).unwrap();
    let duration_frames = seconds
        .get()
        .checked_mul(u64::from(rate.get()))
        .and_then(NonZeroU64::new)
        .ok_or_else(|| io::Error::other("Image duration exceeds the timeline range"))?;
    let filename = cache_filename(&id, format.extension()).unwrap();
    let show = Show {
        revision: 1,
        timeline: Timeline {
            hidden: false,
            program: None,
            frame_rate: FrameRate::new(rate, NonZeroU32::MIN),
            cue: Cue {
                asset: AssetRef::Image { id, format },
                duration_frames,
            },
        },
    };
    Ok((show, filename))
}
