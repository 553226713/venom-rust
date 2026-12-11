use std::{io, path::Path, time::Duration};

use ffmpeg_next::{
    self as ffmpeg, Error, Packet, Rational, codec, decoder, format,
    software::scaling::{Context, Flags},
    util::frame::Video,
};

use super::{
    VideoFrame,
    video_probe::{ffmpeg_error, invalid, open_input, timestamp_nanos, video_stream},
};

pub(super) struct NativeDecoder {
    input: format::context::Input,
    stream: usize,
    time_base: Rational,
    decoder: decoder::Video,
    scaler: Option<Context>,
    first_pts: Option<i64>,
    draining: bool,
    size: Option<[u32; 2]>,
}

impl NativeDecoder {
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        let input = open_input(path)?;
        let stream = video_stream(&input)?;
        let index = stream.index();
        let time_base = stream.time_base();
        let mut codec =
            codec::context::Context::from_parameters(stream.parameters()).map_err(ffmpeg_error)?;
        codec.set_threading(codec::threading::Config::count(2));
        let decoder = codec.decoder().video().map_err(ffmpeg_error)?;
        Ok(Self {
            input,
            stream: index,
            time_base,
            decoder,
            scaler: None,
            first_pts: None,
            draining: false,
            size: None,
        })
    }

    pub(super) fn origin_nanos(&self) -> io::Result<i128> {
        let pts = self
            .first_pts
            .ok_or_else(|| invalid("video has no first timestamp"))?;
        timestamp_nanos(pts, self.time_base)
    }

    pub(super) fn seek_frames(
        &mut self,
        target: Duration,
    ) -> io::Result<(Option<VideoFrame>, Option<VideoFrame>)> {
        let first_pts = self
            .first_pts
            .ok_or_else(|| invalid("video has no first timestamp"))?;
        let start = timestamp_nanos(first_pts, self.time_base)?;
        let offset = i128::try_from(target.as_nanos()).map_err(io::Error::other)?;
        let timestamp =
            i64::try_from((start + offset).div_euclid(1_000)).map_err(io::Error::other)?;
        self.input
            .seek(timestamp, ..timestamp)
            .map_err(ffmpeg_error)?;
        self.decoder.flush();
        self.draining = false;
        let mut previous = None;
        while let Some(frame) = self.next_decoded()? {
            let timestamp = self.timestamp(&frame)?;
            if timestamp > target {
                let previous = previous
                    .map(|(frame, timestamp)| self.convert(&frame, timestamp))
                    .transpose()?;
                return Ok((previous, Some(self.convert(&frame, timestamp)?)));
            }
            previous = Some((frame, timestamp));
        }
        let previous = previous
            .map(|(frame, timestamp)| self.convert(&frame, timestamp))
            .transpose()?;
        Ok((previous, None))
    }

    pub(super) fn next_frame(&mut self) -> io::Result<Option<VideoFrame>> {
        let Some(decoded) = self.next_decoded()? else {
            return Ok(None);
        };
        let timestamp = self.timestamp(&decoded)?;
        self.convert(&decoded, timestamp).map(Some)
    }

    fn next_decoded(&mut self) -> io::Result<Option<Video>> {
        loop {
            let mut decoded = Video::empty();
            match self.decoder.receive_frame(&mut decoded) {
                Ok(()) => return Ok(Some(decoded)),
                Err(Error::Eof) => return Ok(None),
                Err(Error::Other { errno }) if errno == ffmpeg::error::EAGAIN && !self.draining => {
                }
                Err(error) => return Err(ffmpeg_error(error)),
            }

            loop {
                let mut packet = Packet::empty();
                match packet.read(&mut self.input) {
                    Ok(()) if packet.stream() == self.stream => {
                        self.decoder.send_packet(&packet).map_err(ffmpeg_error)?;
                        break;
                    }
                    Ok(()) => (),
                    Err(Error::Eof) => {
                        self.decoder.send_eof().map_err(ffmpeg_error)?;
                        self.draining = true;
                        break;
                    }
                    Err(error) => return Err(ffmpeg_error(error)),
                }
            }
        }
    }

    fn timestamp(&mut self, decoded: &Video) -> io::Result<Duration> {
        let pts = decoded
            .timestamp()
            .ok_or_else(|| invalid("decoded video frame has no timestamp"))?;
        let origin = *self.first_pts.get_or_insert(pts);
        let offset = pts
            .checked_sub(origin)
            .ok_or_else(|| invalid("video timestamp overflow"))?;
        let nanos = timestamp_nanos(offset, self.time_base)?.max(0);
        Ok(Duration::from_nanos(
            u64::try_from(nanos).map_err(io::Error::other)?,
        ))
    }

    fn convert(&mut self, decoded: &Video, timestamp: Duration) -> io::Result<VideoFrame> {
        let width = decoded.width();
        let height = decoded.height();
        if width == 0 || height == 0 || width > 3840 || height > 2160 {
            return Err(invalid(
                "video dimensions must be between 1x1 and 3840x2160",
            ));
        }

        if *self.size.get_or_insert([width, height]) != [width, height] {
            return Err(invalid("video resolution changes mid-stream"));
        }

        if self.scaler.as_ref().is_none_or(|scaler| {
            let input = scaler.input();
            input.format != decoded.format() || input.width != width || input.height != height
        }) {
            self.scaler = Some(
                Context::get(
                    decoded.format(),
                    width,
                    height,
                    format::Pixel::RGBA,
                    width,
                    height,
                    Flags::BILINEAR,
                )
                .map_err(ffmpeg_error)?,
            );
        }
        let mut rgba_frame = Video::empty();
        self.scaler
            .as_mut()
            .unwrap()
            .run(decoded, &mut rgba_frame)
            .map_err(ffmpeg_error)?;
        let row_bytes = width as usize * 4;
        let mut rgba = Vec::with_capacity(row_bytes * height as usize);
        for row in rgba_frame
            .data(0)
            .chunks_exact(rgba_frame.stride(0))
            .take(height as usize)
        {
            rgba.extend_from_slice(&row[..row_bytes]);
        }
        Ok(VideoFrame {
            timestamp,
            size: [width as usize, height as usize],
            rgba,
        })
    }
}
