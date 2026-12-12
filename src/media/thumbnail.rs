use std::{io, path::Path};

use crate::model::AssetRef;

use super::{native_decoder::NativeDecoder, read_image};

/// A small poster for a media-library tile. Video uses its first decodable frame.
pub fn thumbnail(path: &Path, asset: &AssetRef) -> io::Result<image::RgbaImage> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other("Expected a media file"));
    }
    let frame = match asset {
        AssetRef::Image { format, .. } => read_image(path, *format)?,
        AssetRef::Media { .. } => {
            let mut decoder = NativeDecoder::open(path)?;
            decoder
                .next_frame()?
                .ok_or_else(|| io::Error::other("Video has no preview frame"))?
        }
        AssetRef::File { .. } => {
            return Err(io::Error::other(
                "File assets do not have a visual thumbnail",
            ));
        }
        AssetRef::TestPattern => return Err(io::Error::other("Expected media for the thumbnail")),
    };
    let [width, height] = frame.size;
    let image = image::RgbaImage::from_raw(width as u32, height as u32, frame.rgba)
        .ok_or_else(|| io::Error::other("Invalid thumbnail image"))?;
    Ok(image::imageops::thumbnail(&image, 256, 144))
}
