use std::{
    cell::Cell,
    num::{NonZeroU32, NonZeroU64},
    time::Duration,
};

use crate::{
    model::{AssetRef, Cue, FrameRate, Show, Timeline},
    playback::{Clock, PlaybackCommand, PlaybackSnapshot, PlaybackState},
};

use super::Runner;

impl Clock for &Cell<Duration> {
    fn now(&self) -> Duration {
        self.get()
    }
}

fn runner(
    clock: &Cell<Duration>,
    numerator: u32,
    denominator: u32,
    duration_frames: u64,
) -> Runner<&Cell<Duration>> {
    let show = Show {
        revision: 1,
        asset_manifest: None,
        timeline: Timeline {
            hidden: false,
            program: None,
            frame_rate: FrameRate::new(
                NonZeroU32::new(numerator).unwrap(),
                NonZeroU32::new(denominator).unwrap(),
            ),
            cue: Cue {
                asset: AssetRef::TestPattern,
                duration_frames: NonZeroU64::new(duration_frames).unwrap(),
            },
        },
    };
    Runner::new("test-node".into(), show, clock)
}

#[test]
fn advances_at_frame_boundaries() {
    let clock = Cell::new(Duration::ZERO);
    let mut runner = runner(&clock, 25, 1, 100);
    runner.apply(PlaybackCommand::Play);
    clock.set(Duration::from_millis(39));
    assert_eq!(runner.snapshot().frame, 0);
    clock.set(Duration::from_millis(40));
    assert_eq!(runner.snapshot().frame, 1);
}

#[test]
fn evaluates_fractional_rates_with_integer_arithmetic() {
    let clock = Cell::new(Duration::ZERO);
    let mut runner = runner(&clock, 30_000, 1001, 60_000);
    runner.apply(PlaybackCommand::Play);
    clock.set(Duration::from_secs(1001) - Duration::from_nanos(1));
    assert_eq!(runner.snapshot().frame, 29_999);
    clock.set(Duration::from_secs(1001));
    assert_eq!(runner.snapshot().frame, 30_000);
}

#[test]
fn pause_and_resume_preserve_subframe_elapsed_time() {
    let clock = Cell::new(Duration::ZERO);
    let mut runner = runner(&clock, 25, 1, 100);
    runner.apply(PlaybackCommand::Play);
    clock.set(Duration::from_millis(50));
    runner.apply(PlaybackCommand::Pause);
    clock.set(Duration::from_millis(300));
    assert_eq!(
        runner.snapshot(),
        PlaybackSnapshot {
            frame: 1,
            go_armed: false,
            state: PlaybackState::Paused,
        }
    );
    runner.apply(PlaybackCommand::Play);
    clock.set(Duration::from_millis(330));
    assert_eq!(runner.snapshot().frame, 2);
}

#[test]
fn seeking_while_playing_reanchors_to_the_requested_frame() {
    let clock = Cell::new(Duration::ZERO);
    let mut runner = runner(&clock, 25, 1, 100);
    runner.apply(PlaybackCommand::Play);
    clock.set(Duration::from_millis(41));
    runner.apply(PlaybackCommand::Seek(50));
    assert_eq!(runner.snapshot().frame, 50);
    clock.set(Duration::from_millis(81));
    assert_eq!(runner.snapshot().frame, 51);
}

#[test]
fn seeking_while_stopped_clamps_to_the_last_frame_and_stop_rewinds() {
    let clock = Cell::new(Duration::ZERO);
    let mut runner = runner(&clock, 25, 1, 100);
    runner.apply(PlaybackCommand::Seek(u64::MAX));
    assert_eq!(
        runner.snapshot(),
        PlaybackSnapshot {
            frame: 99,
            go_armed: false,
            state: PlaybackState::Paused,
        }
    );
    runner.apply(PlaybackCommand::Stop);
    assert_eq!(
        runner.snapshot(),
        PlaybackSnapshot {
            frame: 0,
            go_armed: false,
            state: PlaybackState::Stopped,
        }
    );
}

#[test]
fn last_frame_gets_its_full_duration_and_play_after_end_restarts() {
    let clock = Cell::new(Duration::ZERO);
    let mut runner = runner(&clock, 25, 1, 2);
    runner.apply(PlaybackCommand::Play);
    clock.set(Duration::from_millis(79));
    assert_eq!(
        runner.snapshot(),
        PlaybackSnapshot {
            frame: 1,
            go_armed: false,
            state: PlaybackState::Playing,
        }
    );
    clock.set(Duration::from_millis(80));
    assert_eq!(
        runner.snapshot(),
        PlaybackSnapshot {
            frame: 1,
            go_armed: false,
            state: PlaybackState::Ended,
        }
    );
    runner.apply(PlaybackCommand::Play);
    assert_eq!(
        runner.snapshot(),
        PlaybackSnapshot {
            frame: 0,
            go_armed: false,
            state: PlaybackState::Playing,
        }
    );
}
