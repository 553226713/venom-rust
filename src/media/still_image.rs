use std::{io, path::Path, time::Duration};

use image::ImageReader;

use crate::model::ImageFormat;

use super::VideoFrame;

pub(crate) fn image_format(path: &Path) -> io::Result<ImageFormat> {
    let format = ImageReader::open(path)?.with_guessed_format()?.format();
    match format {
        Some(image::ImageFormat::Png) => Ok(ImageFormat::Png),
        Some(image::ImageFormat::Jpeg) => Ok(ImageFormat::Jpeg),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a PNG or JPEG image",
        )),
    }
}

pub(crate) fn read_image(path: &Path, format: ImageFormat) -> io::Result<VideoFrame> {
    if image_format(path)? != format {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "image format differs from the show",
        ));
    }
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(3840);
    limits.max_image_height = Some(2160);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().map_err(io::Error::other)?.into_rgba8();
    Ok(VideoFrame {
        timestamp: Duration::ZERO,
        size: [rgba.width() as usize, rgba.height() as usize],
        rgba: rgba.into_raw(),
    })
}
