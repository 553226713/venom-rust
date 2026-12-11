use std::{io, path::Path};

use ffmpeg_next::{
    self as ffmpeg, ChannelLayout, Error, Packet, codec, decoder,
    format::{self, sample::Type as SampleType},
    media::Type,
    software::resampling::Context,
    util::frame::Audio,
};

use super::{
    PcmTrack,
    video_probe::{ffmpeg_error, invalid, open_input, timestamp_nanos},
};

const STEREO_FORMAT: format::Sample = format::Sample::F32(SampleType::Packed);

struct AudioDecoder {
    output_rate: u32,
    time_base: ffmpeg::Rational,
    video_origin: i128,
    resampler: Option<Context>,
    write_at: Option<i64>,
    expected_input: i64,
    pcm: PcmTrack,
}

pub(crate) fn read_audio(
    path: &Path,
    output_rate: u32,
    video_origin: i128,
) -> io::Result<Option<PcmTrack>> {
    let mut input = open_input(path)?;
    let Some(stream) = input.streams().best(Type::Audio) else {
        return Ok(None);
    };
    let index = stream.index();
    let mut audio = AudioDecoder {
        output_rate,
        time_base: stream.time_base(),
        video_origin,
        resampler: None,
        write_at: None,
        expected_input: 0,
        pcm: PcmTrack::default(),
    };
    let mut decoder = codec::context::Context::from_parameters(stream.parameters())
        .and_then(|context| context.decoder().audio())
        .map_err(ffmpeg_error)?;
    let mut packet = Packet::empty();
    loop {
        match packet.read(&mut input) {
            Ok(()) if packet.stream() == index => {
                decoder.send_packet(&packet).map_err(ffmpeg_error)?;
                audio.receive(&mut decoder)?;
            }
            Ok(()) => {}
            Err(Error::Eof) => break,
            Err(error) => return Err(ffmpeg_error(error)),
        }
    }
    decoder.send_eof().map_err(ffmpeg_error)?;
    audio.receive(&mut decoder)?;
    audio.flush()?;
    if audio.write_at.is_none() {
        return Err(invalid("audio track has no decodable samples"));
    }
    Ok(Some(audio.pcm))
}

impl AudioDecoder {
    fn receive(&mut self, decoder: &mut decoder::Audio) -> io::Result<()> {
        let mut decoded = Audio::empty();
        loop {
            match decoder.receive_frame(&mut decoded) {
                Ok(()) => self.append(&mut decoded)?,
                Err(Error::Eof) => return Ok(()),
                Err(Error::Other { errno }) if errno == ffmpeg::error::EAGAIN => return Ok(()),
                Err(error) => return Err(ffmpeg_error(error)),
            }
        }
    }

    fn append(&mut self, decoded: &mut Audio) -> io::Result<()> {
        let pts = decoded
            .timestamp()
            .or_else(|| decoded.pts())
            .ok_or_else(|| invalid("decoded audio has no timestamp"))?;
        let (channels, input_rate) = (decoded.channels(), decoded.rate());
        if channels == 0 || input_rate == 0 {
            return Err(invalid("invalid audio channel count or sample rate"));
        }
        if decoded.channel_layout().is_empty() {
            decoded.set_channel_layout(ChannelLayout::default(i32::from(channels)));
        }
        let time = timestamp_nanos(pts, self.time_base)? - self.video_origin;
        let start = i64::try_from(time * i128::from(self.output_rate) / 1_000_000_000)
            .map_err(io::Error::other)?;
        let converted_length = (decoded.samples() as u64 * u64::from(self.output_rate))
            .div_ceil(u64::from(input_rate));
        let discontinuity = self.write_at.is_some()
            && start.abs_diff(self.expected_input) > u64::from(self.output_rate / 100);
        if discontinuity
            || self.resampler.as_ref().is_none_or(|context| {
                let input = context.input();
                input.format != decoded.format()
                    || input.channel_layout != decoded.channel_layout()
                    || input.rate != input_rate
            })
        {
            self.flush()?;
            self.resampler = Some(
                Context::get(
                    decoded.format(),
                    decoded.channel_layout(),
                    input_rate,
                    STEREO_FORMAT,
                    ChannelLayout::STEREO,
                    self.output_rate,
                )
                .map_err(ffmpeg_error)?,
            );
            self.write_at = Some(start);
        }
        self.expected_input = start.saturating_add(converted_length as i64);
        let resampler = self.resampler.as_mut().unwrap();
        let delay = resampler
            .delay()
            .map_or(0, |delay| delay.output.max(0) as usize);
        let mut output = Audio::new(
            STEREO_FORMAT,
            converted_length as usize + delay,
            ChannelLayout::STEREO,
        );
        resampler.run(decoded, &mut output).map_err(ffmpeg_error)?;
        self.write(&output)
    }

    fn flush(&mut self) -> io::Result<()> {
        while let Some(context) = self.resampler.as_mut() {
            let Some(delay) = context.delay() else { break };
            if delay.output <= 0 {
                break;
            }
            let mut output = Audio::new(
                STEREO_FORMAT,
                delay.output as usize + 32,
                ChannelLayout::STEREO,
            );
            context.flush(&mut output).map_err(ffmpeg_error)?;
            if output.samples() == 0 {
                break;
            }
            self.write(&output)?;
        }
        Ok(())
    }

    fn write(&mut self, audio: &Audio) -> io::Result<()> {
        if audio.samples() > 0 {
            let start = self.write_at.unwrap();
            self.pcm.insert(start, audio.plane::<(f32, f32)>(0))?;
            self.write_at = Some(start.saturating_add(audio.samples() as i64));
        }
        Ok(())
    }
}
