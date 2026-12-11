use std::time::Duration;

use crate::{model::Timeline, protocol::ScheduledTransport};

use super::{audio_source::AudioSource, clock_sample::ClockSample};

pub(super) struct AudioPlan {
    pub(super) clock: ClockSample,
    pub(super) source: AudioSource,
    pub(super) timeline: Timeline,
    pub(super) current: ScheduledTransport,
    pub(super) pending: Option<ScheduledTransport>,
}

impl AudioPlan {
    pub(super) fn sample(&self, time: Duration, rate: u32) -> (f32, f32) {
        let active = self
            .pending
            .filter(|next| next.effective_at <= time)
            .unwrap_or(self.current);
        active
            .transport
            .playing_position((&self.timeline).into(), time)
            .map(|position| self.source.sample(position, self.timeline.frame_rate, rate))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        num::{NonZeroU32, NonZeroU64},
        sync::Arc,
        time::Instant,
    };

    use crate::{
        media::PcmTrack,
        model::{AssetRef, Cue, FrameRate, Timeline},
        playback::PlaybackCommand,
    };

    use super::*;

    #[test]
    fn starts_and_pauses_at_the_scheduled_sample_without_rounding_to_video_frames() {
        let timeline = Timeline {
            hidden: false,
            program: None,
            frame_rate: FrameRate::new(NonZeroU32::new(30).unwrap(), NonZeroU32::MIN),
            cue: Cue {
                asset: AssetRef::TestPattern,
                duration_frames: NonZeroU64::new(60).unwrap(),
            },
        };
        let now = Instant::now();
        let mut track = PcmTrack::default();
        track.insert(0, &[(0.5, 0.25), (0.75, 0.5)]).unwrap();
        let start = Duration::from_millis(300);
        let mut live = ScheduledTransport {
            effective_at: start,
            ..Default::default()
        };
        live.transport
            .apply_at((&timeline).into(), PlaybackCommand::Play, start);
        let mut plan = AudioPlan {
            clock: ClockSample::new(now, now, Duration::ZERO),
            source: AudioSource::Single(Arc::new(track)),
            timeline: timeline.clone(),
            current: ScheduledTransport::default(),
            pending: Some(live),
        };
        let next_sample = start + Duration::from_nanos(20_834);
        assert_eq!(
            plan.sample(start - Duration::from_nanos(1), 48_000),
            (0.0, 0.0)
        );
        assert_eq!(plan.sample(start, 48_000), (0.5, 0.25));
        assert_eq!(plan.sample(next_sample, 48_000), (0.75, 0.5));

        let mut pause = live;
        pause.effective_at = next_sample;
        pause
            .transport
            .apply_at((&timeline).into(), PlaybackCommand::Pause, next_sample);
        plan.current = live;
        plan.pending = Some(pause);
        assert_eq!(plan.sample(start, 48_000), (0.5, 0.25));
        assert_eq!(plan.sample(next_sample, 48_000), (0.0, 0.0));
    }
}
