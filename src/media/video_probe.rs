use std::{
    io,
    num::{NonZeroU32, NonZeroU64},
    path::Path,
    time::Duration,
};

use ffmpeg_next as ffmpeg;

use crate::model::{FrameRate, VideoFormat};

pub(crate) struct VideoProbe {
    pub(crate) frame_rate: FrameRate,
    pub(crate) duration_frames: NonZeroU64,
    pub(crate) duration: Duration,
    pub(crate) format: VideoFormat,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) video_codec: String,
    pub(crate) pixel_format: String,
    pub(crate) audio_codec: Option<String>,
}

impl VideoProbe {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let input = open_input(path)?;
        let stream = video_stream(&input)?;
        let parameters = stream.parameters();
        let video_codec = parameters.id().name().to_owned();
        let decoder = ffmpeg::codec::context::Context::from_parameters(parameters)
            .map_err(ffmpeg_error)?
            .decoder()
            .video()
            .map_err(ffmpeg_error)?;
        let width = decoder.width();
        let height = decoder.height();
        if width == 0 || height == 0 || width > 3840 || height > 2160 {
            return Err(invalid(
                "video dimensions must be between 1x1 and 3840x2160",
            ));
        }
        let pixel_format = decoder
            .format()
            .descriptor()
            .map(|descriptor| descriptor.name().to_owned())
            .unwrap_or_else(|| "unknown".to_owned());
        let rate = stream.avg_frame_rate();
        let numerator = positive(rate.numerator())?;
        let denominator = positive(rate.denominator())?;
        let frame_rate = FrameRate::new(numerator, denominator);
        let nanos = if stream.duration() > 0 {
            timestamp_nanos(stream.duration(), stream.time_base())?
        } else {
            i128::from(input.duration()) * 1_000
        };
        let duration = Duration::from_nanos(
            u64::try_from(nanos).map_err(|_| invalid("invalid video duration"))?,
        );
        let duration_frames = u64::try_from(frame_rate.covering_frames(duration))
            .ok()
            .and_then(NonZeroU64::new)
            .ok_or_else(|| invalid("invalid video duration"))?;
        let audio_codec = input
            .streams()
            .best(ffmpeg::media::Type::Audio)
            .map(|stream| stream.parameters().id().name().to_owned());
        Ok(Self {
            frame_rate,
            duration_frames,
            duration,
            format: VideoFormat::detect(input.metadata().get("major_brand"), path),
            width,
            height,
            video_codec,
            pixel_format,
            audio_codec,
        })
    }
}

pub(super) fn open_input(path: &Path) -> io::Result<ffmpeg::format::context::Input> {
    if path.to_str().is_none_or(|name| name.contains('\0')) {
        return Err(invalid("invalid video path"));
    }
    if !path.metadata()?.is_file() {
        return Err(invalid("video path must point to a regular file"));
    }
    ffmpeg::init().map_err(ffmpeg_error)?;
    let mut options = ffmpeg::Dictionary::new();
    options.set("protocol_whitelist", "file");
    let input = ffmpeg::format::input_with_dictionary(path, options).map_err(ffmpeg_error)?;
    if !input.format().name().split(',').any(|name| name == "mov") {
        return Err(invalid("expected an MP4 or MOV video"));
    }
    Ok(input)
}

pub(super) fn video_stream(
    input: &ffmpeg::format::context::Input,
) -> io::Result<ffmpeg::Stream<'_>> {
    input
        .streams()
        .best(ffmpeg::media::Type::Video)
        .ok_or_else(|| invalid("file has no video stream"))
}

pub(super) fn timestamp_nanos(ticks: i64, time_base: ffmpeg::Rational) -> io::Result<i128> {
    let numerator = positive(time_base.numerator())?;
    let denominator = positive(time_base.denominator())?;
    Ok(
        i128::from(ticks) * i128::from(numerator.get()) * 1_000_000_000
            / i128::from(denominator.get()),
    )
}

fn positive(value: i32) -> io::Result<NonZeroU32> {
    u32::try_from(value)
        .ok()
        .and_then(NonZeroU32::new)
        .ok_or_else(|| invalid("invalid video time base or frame rate"))
}

pub(super) fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(super) fn ffmpeg_error(error: ffmpeg::Error) -> io::Error {
    io::Error::other(format!("FFmpeg: {error}"))
}
