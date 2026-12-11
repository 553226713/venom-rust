use std::{io, path::Path};

use crate::{
    asset_manager::{cache_filename, sha256},
    media::VideoProbe,
    model::{AssetRef, Cue, Show, Timeline},
};

pub fn video_show(path: &Path) -> io::Result<(Show, String)> {
    let id = sha256(path)?;
    let probe = VideoProbe::open(path)?;
    let filename = cache_filename(&id, "mp4").unwrap();
    Ok((
        Show {
            revision: 1,
            timeline: Timeline {
                hidden: false,
                program: None,
                frame_rate: probe.frame_rate,
                cue: Cue {
                    asset: AssetRef::Media { id },
                    duration_frames: probe.duration_frames,
                },
            },
        },
        filename,
    ))
}
