use std::{
    io,
    num::{NonZeroU32, NonZeroU64},
    path::Path,
};

use crate::{
    asset_manager::{cache_filename, sha256},
    media::{image_format, read_image},
    model::{
        AssetManifest, AssetMetadata, AssetRef, Cue, FrameRate, ManifestAsset, Show, Timeline,
    },
};

pub fn image_show(path: &Path, seconds: NonZeroU64) -> io::Result<(Show, String)> {
    let id = sha256(path)?;
    let format = image_format(path)?;
    let frame = read_image(path, format)?;
    let rate = NonZeroU32::new(30).unwrap();
    let duration_frames = seconds
        .get()
        .checked_mul(u64::from(rate.get()))
        .and_then(NonZeroU64::new)
        .ok_or_else(|| io::Error::other("Image duration exceeds the timeline range"))?;
    let filename = cache_filename(&id, format.extension()).unwrap();
    let content = AssetRef::Image {
        id: id.clone(),
        format,
    };
    let asset_manifest = AssetManifest::new(
        id.clone(),
        1,
        vec![ManifestAsset {
            asset_id: "media".into(),
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Image".into()),
            content: content.clone(),
            size_bytes: path.metadata().ok().map(|metadata| metadata.len()),
            metadata: AssetMetadata {
                width: Some(frame.size()[0] as u32),
                height: Some(frame.size()[1] as u32),
                ..AssetMetadata::default()
            },
        }],
    );
    let show = Show {
        revision: 1,
        asset_manifest: Some(asset_manifest),
        timeline: Timeline {
            hidden: false,
            program: None,
            frame_rate: FrameRate::new(rate, NonZeroU32::MIN),
            cue: Cue {
                asset: content,
                duration_frames,
            },
        },
    };
    Ok((show, filename))
}
