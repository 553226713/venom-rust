use std::{io, path::Path};

use crate::{
    asset_manager::{cache_filename, sha256},
    media::VideoProbe,
    model::{AssetManifest, AssetMetadata, AssetRef, Cue, ManifestAsset, Show, Timeline},
};

pub fn video_show(path: &Path) -> io::Result<(Show, String)> {
    let id = sha256(path)?;
    let probe = VideoProbe::open(path)?;
    let filename = cache_filename(&id, probe.format.extension()).unwrap();
    let content = AssetRef::Media {
        id: id.clone(),
        format: probe.format,
    };
    let asset_manifest = AssetManifest::new(
        id.clone(),
        1,
        vec![ManifestAsset {
            asset_id: "media".into(),
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Video".into()),
            content: content.clone(),
            size_bytes: path.metadata().ok().map(|metadata| metadata.len()),
            metadata: AssetMetadata {
                width: Some(probe.width),
                height: Some(probe.height),
                duration: Some(probe.duration),
                frame_rate: Some(probe.frame_rate),
                video_codec: Some(probe.video_codec.clone()),
                pixel_format: Some(probe.pixel_format.clone()),
                audio_codec: probe.audio_codec.clone(),
            },
        }],
    );
    Ok((
        Show {
            revision: 1,
            asset_manifest: Some(asset_manifest),
            timeline: Timeline {
                hidden: false,
                program: None,
                frame_rate: probe.frame_rate,
                cue: Cue {
                    asset: content,
                    duration_frames: probe.duration_frames,
                },
            },
        },
        filename,
    ))
}
