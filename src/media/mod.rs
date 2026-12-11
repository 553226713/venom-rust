//! Native FFmpeg decoding and timestamp-based selection from a bounded video cache.

mod audio_decoder;
mod audio_mix;
mod frame_buffer;
mod native_decoder;
mod pcm_track;
mod still_image;
mod thumbnail;
mod video_frame;
mod video_probe;
mod video_stream;
mod visual_media;

pub use thumbnail::thumbnail;
pub use video_frame::VideoFrame;
pub(crate) use video_probe::VideoProbe;
pub(crate) use video_stream::VideoStream;
pub(crate) use visual_media::VisualMedia;

pub(crate) use still_image::{image_format, read_image};

pub(crate) use audio_decoder::read_audio;
pub(crate) use audio_mix::mix_audio;

pub(crate) fn read_video_audio(
    path: &std::path::Path,
    rate: u32,
) -> std::io::Result<Option<PcmTrack>> {
    let mut decoder = native_decoder::NativeDecoder::open(path)?;
    decoder.next_frame()?;
    read_audio(path, rate, decoder.origin_nanos()?)
}
pub(crate) use pcm_track::{PcmTrack, sample_at};
