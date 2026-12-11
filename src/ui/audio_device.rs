use std::{io, num::NonZeroU32, time::Instant};
use venom::localization::tr;

use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use venom::{producer::PreviewAudio, runner::ClusterAudio};

pub trait AudioSamples: Send + 'static {
    fn samples(&self, start: Instant, rate: u32, count: usize) -> impl Iterator<Item = (f32, f32)>;
}

impl AudioSamples for ClusterAudio {
    fn samples(&self, start: Instant, rate: u32, count: usize) -> impl Iterator<Item = (f32, f32)> {
        ClusterAudio::samples(self, start, rate, count)
    }
}

impl AudioSamples for PreviewAudio {
    fn samples(&self, start: Instant, rate: u32, count: usize) -> impl Iterator<Item = (f32, f32)> {
        PreviewAudio::samples(self, start, rate, count)
    }
}

pub struct AudioDevice {
    device: Device,
    config: SupportedStreamConfig,
}

impl AudioDevice {
    pub fn open() -> io::Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| io::Error::other(tr("No default audio output device")))?;
        let config = device.default_output_config().map_err(io::Error::other)?;
        if config.channels() == 0 || config.sample_rate().0 == 0 {
            return Err(io::Error::other(tr("Invalid audio output configuration")));
        }
        Ok(Self { device, config })
    }

    pub fn rate(&self) -> NonZeroU32 {
        NonZeroU32::new(self.config.sample_rate().0).unwrap()
    }

    pub fn start(self, audio: impl AudioSamples) -> io::Result<Stream> {
        let config = self.config.config();
        let stream = match self.config.sample_format() {
            SampleFormat::F32 => build::<f32>(&self.device, &config, audio),
            SampleFormat::I16 => build::<i16>(&self.device, &config, audio),
            SampleFormat::U16 => build::<u16>(&self.device, &config, audio),
            SampleFormat::I32 => build::<i32>(&self.device, &config, audio),
            SampleFormat::F64 => build::<f64>(&self.device, &config, audio),
            sample_format => Err(io::Error::other(format!(
                "Unsupported audio output format: {sample_format:?}"
            ))),
        }?;
        stream.play().map_err(io::Error::other)?;
        Ok(stream)
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    audio: impl AudioSamples,
) -> io::Result<Stream> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    device
        .build_output_stream(
            config,
            move |output: &mut [T], info| {
                let timestamp = info.timestamp();
                let device_latency = timestamp
                    .playback
                    .duration_since(&timestamp.callback)
                    .unwrap_or_default();
                let start = Instant::now() + device_latency;
                let count = output.len() / channels;
                output.fill(T::from_sample(0.0));
                for (frame, (left, right)) in output
                    .chunks_exact_mut(channels)
                    .zip(audio.samples(start, rate, count))
                {
                    if channels == 1 {
                        frame[0] = T::from_sample((left + right) * 0.5);
                    } else {
                        frame[0] = T::from_sample(left);
                        frame[1] = T::from_sample(right);
                    }
                }
            },
            |error| eprintln!("Audio output: {error}"),
            None,
        )
        .map_err(io::Error::other)
}
