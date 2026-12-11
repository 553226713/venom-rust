use std::time::Duration;

use crate::model::{FrameRate, SceneCue};

use super::{PcmTrack, sample_at};

pub(crate) fn mix_audio<'a, 'b>(
    cues: impl Iterator<Item = SceneCue<'a>>,
    track: impl Fn(SceneCue<'a>) -> Option<(SceneCue<'a>, &'b PcmTrack)>,
    fractional: Duration,
    frame_rate: FrameRate,
    rate: u32,
) -> (f32, f32) {
    let (left, right) = cues
        .filter_map(track)
        .filter_map(|(sample, track)| {
            let source_time = frame_rate
                .frame_time(sample.audio_frame?)
                .saturating_add(fractional);
            let (left, right) = track.sample(sample_at(source_time, rate));
            Some((left * sample.gain, right * sample.gain))
        })
        .fold((0.0, 0.0), |(l, r), (next_l, next_r)| {
            (l + next_l, r + next_r)
        });
    (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0))
}
