use std::time::Duration;

use crate::model::{FrameRange, SectionEnd};

use super::{PlaybackCommand, PlaybackSnapshot, PlaybackState, Timing};

/// A transport anchor evaluated in the clock domain supplied by its owner.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) struct Transport {
    anchor_frame: u64,
    elapsed_before_resume: Duration,
    resumed_at: Duration,
    state: PlaybackState,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bypass_work_loop: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release_section: Option<u64>,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            anchor_frame: 0,
            elapsed_before_resume: Duration::ZERO,
            resumed_at: Duration::ZERO,
            state: PlaybackState::Stopped,
            bypass_work_loop: false,
            release_section: None,
        }
    }
}

impl Transport {
    pub(crate) fn apply_at(&mut self, timing: Timing<'_>, command: PlaybackCommand, now: Duration) {
        *self = self.normalized(timing, now);

        match command {
            PlaybackCommand::Go => self.go(timing, now),
            PlaybackCommand::JumpSection(frame) if timing.has_section(frame) => {
                self.release_section = None;
                self.anchor_frame = frame;
                self.elapsed_before_resume = Duration::ZERO;
                self.resumed_at = now;
                self.bypass_work_loop = true;
                if self.state != PlaybackState::Playing {
                    self.state = PlaybackState::Paused;
                }
            }
            PlaybackCommand::Play
                if !matches!(
                    self.state,
                    PlaybackState::Playing | PlaybackState::WaitingForGo
                ) =>
            {
                if self.state == PlaybackState::Ended {
                    self.anchor_frame = 0;
                }
                if let Some(range) = self.work_loop(timing)
                    && !range.contains(self.anchor_frame)
                {
                    self.anchor_frame = range.start;
                    self.elapsed_before_resume = Duration::ZERO;
                }
                self.resumed_at = now;
                self.state = PlaybackState::Playing;
            }
            PlaybackCommand::Pause if self.state == PlaybackState::Playing => {
                self.elapsed_before_resume = self.elapsed_at(now);
                self.state = PlaybackState::Paused;
            }
            PlaybackCommand::Stop => {
                self.release_section = None;
                self.anchor_frame = 0;
                self.bypass_work_loop = false;
                self.elapsed_before_resume = Duration::ZERO;
                self.state = PlaybackState::Stopped;
            }
            PlaybackCommand::Seek(frame) => {
                self.release_section = None;
                self.anchor_frame = frame.min(timing.last_frame);
                if self.state == PlaybackState::Playing
                    && let Some(range) = self.work_loop(timing)
                    && !range.contains(self.anchor_frame)
                {
                    self.anchor_frame = range.start;
                }
                self.elapsed_before_resume = Duration::ZERO;
                self.resumed_at = now;
                if self.state != PlaybackState::Playing {
                    self.state = PlaybackState::Paused;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn snapshot_at(&self, timing: Timing<'_>, now: Duration) -> PlaybackSnapshot {
        let (frame, _, state) = self.evaluate(timing, now);
        let go_armed = self.release_section.is_some_and(|start| {
            timing
                .section_at(frame)
                .is_some_and(|(section, _)| section.start_frame == start)
                && state != PlaybackState::Ended
        });
        PlaybackSnapshot {
            frame,
            state,
            go_armed,
        }
    }

    pub(crate) fn playing_position(&self, timing: Timing<'_>, now: Duration) -> Option<Duration> {
        let (_, position, state) = self.evaluate(timing, now);
        (state == PlaybackState::Playing).then_some(position)
    }

    fn normalized(mut self, timing: Timing<'_>, now: Duration) -> Self {
        let snapshot = self.snapshot_at(timing, now);
        if matches!(
            snapshot.state,
            PlaybackState::Ended | PlaybackState::WaitingForGo
        ) {
            self.anchor_frame = snapshot.frame;
            self.elapsed_before_resume = Duration::ZERO;
            self.state = snapshot.state;
            self.release_section = None;
        }
        self
    }

    fn go(&mut self, timing: Timing<'_>, now: Duration) {
        let (frame, position, state) = self.evaluate(timing, now);
        let section = timing.section_at(frame);
        if state == PlaybackState::WaitingForGo {
            let next = section.map_or(frame, |(_, end)| end);
            self.anchor_frame = next.min(timing.last_frame);
            self.elapsed_before_resume = Duration::ZERO;
            self.resumed_at = now;
            self.bypass_work_loop = true;
            self.state = if next > timing.last_frame {
                PlaybackState::Ended
            } else {
                PlaybackState::Playing
            };
        } else if state == PlaybackState::Playing
            && let Some((section, _)) = section
            && section.end != SectionEnd::Continue
        {
            // Re-anchor at the current phase when GO is pressed during a loop.
            self.anchor_frame = frame;
            self.elapsed_before_resume =
                position.saturating_sub(timing.frame_rate.frame_time(frame));
            self.resumed_at = now;
            self.bypass_work_loop = true;
            self.release_section = Some(section.start_frame);
        } else if state != PlaybackState::Playing {
            self.bypass_work_loop |= !timing.sections.is_empty();
            self.apply_at(timing, PlaybackCommand::Play, now);
        }
    }

    fn work_loop(&self, timing: Timing<'_>) -> Option<FrameRange> {
        timing.looping.filter(|_| !self.bypass_work_loop)
    }

    fn evaluate(&self, timing: Timing<'_>, now: Duration) -> (u64, Duration, PlaybackState) {
        let elapsed = self.elapsed_at(now);
        let rate = timing.frame_rate;
        if let Some(range) = self.work_loop(timing)
            && (self.state == PlaybackState::Playing || range.contains(self.anchor_frame))
        {
            let (frame, position) = rate.loop_position(range, self.anchor_frame, elapsed);
            return (frame, position, self.state);
        }

        let frame = u128::from(self.anchor_frame) + rate.elapsed_frames(elapsed);
        if elapsed != Duration::ZERO {
            let sections = timing.active_sections();
            let start = sections
                .partition_point(|section| section.start_frame <= self.anchor_frame)
                .saturating_sub(1);
            for index in start..sections.len() {
                let section = &sections[index];
                let end = sections
                    .get(index + 1)
                    .map_or(timing.last_frame + 1, |section| section.start_frame);
                if frame < u128::from(end) {
                    break;
                }
                if self.release_section == Some(section.start_frame) {
                    continue;
                }
                match section.end {
                    SectionEnd::Continue => {}
                    SectionEnd::WaitForGo => {
                        return (
                            end - 1,
                            rate.frame_time(end - 1),
                            PlaybackState::WaitingForGo,
                        );
                    }
                    SectionEnd::LoopUntilGo => {
                        let range = FrameRange {
                            start: section.start_frame,
                            end,
                        };
                        let (frame, position) =
                            rate.section_loop_position(range, self.anchor_frame, elapsed);
                        return (frame, position, self.state);
                    }
                }
            }
        }
        if frame > u128::from(timing.last_frame) {
            return (
                timing.last_frame,
                rate.frame_time(timing.last_frame),
                PlaybackState::Ended,
            );
        }
        let position = rate.frame_time(self.anchor_frame).saturating_add(elapsed);
        (frame as u64, position, self.state)
    }

    fn elapsed_at(&self, now: Duration) -> Duration {
        if self.state == PlaybackState::Playing {
            self.elapsed_before_resume
                .saturating_add(now.saturating_sub(self.resumed_at))
        } else {
            self.elapsed_before_resume
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use crate::model::FrameRate;

    use super::*;

    #[test]
    fn work_area_wraps_on_the_exclusive_out_frame_with_audio_in_phase() {
        let rate = FrameRate::new(
            NonZeroU32::new(30_000).unwrap(),
            NonZeroU32::new(1001).unwrap(),
        );
        let timing = Timing {
            frame_rate: rate,
            last_frame: 100,
            looping: Some(FrameRange { start: 17, end: 22 }),
            sections: &[],
        };
        let mut transport = Transport::default();
        transport.apply_at(timing, PlaybackCommand::Seek(70), Duration::ZERO);
        assert_eq!(transport.snapshot_at(timing, Duration::ZERO).frame, 70);
        transport.apply_at(timing, PlaybackCommand::Play, Duration::ZERO);
        assert_eq!(transport.snapshot_at(timing, Duration::ZERO).frame, 17);
        let wrap = rate.frame_time(5);
        assert_eq!(
            transport
                .snapshot_at(timing, wrap - Duration::from_nanos(1))
                .frame,
            21
        );
        assert_eq!(transport.snapshot_at(timing, wrap).frame, 17);
        assert_eq!(
            rate.elapsed_frames(transport.playing_position(timing, wrap).unwrap()),
            17
        );
        let many_loops = rate.frame_time(503);
        assert_eq!(transport.snapshot_at(timing, many_loops).frame, 20);
        transport.apply_at(timing, PlaybackCommand::Pause, many_loops);
        assert_eq!(
            transport
                .snapshot_at(timing, many_loops + Duration::from_secs(10))
                .frame,
            20
        );
        assert!(transport.playing_position(timing, many_loops).is_none());
    }

    #[test]
    fn sections_wait_resume_and_play_the_last_loop_pass_after_go() {
        use crate::model::ShowSection;

        let rate = FrameRate::new(
            NonZeroU32::new(30_000).unwrap(),
            NonZeroU32::new(1001).unwrap(),
        );
        let section = |name: &str, start_frame, end| ShowSection {
            id: name.into(),
            name: name.into(),
            start_frame,
            end,
        };
        let sections = [
            section("Intro", 0, SectionEnd::Continue),
            section("Waiting", 10, SectionEnd::WaitForGo),
            section("Vamp", 20, SectionEnd::LoopUntilGo),
            section("Exit", 30, SectionEnd::Continue),
        ];
        let timing = Timing {
            frame_rate: rate,
            last_frame: 39,
            looping: None,
            sections: &sections,
        };
        let mut transport = Transport::default();
        let command = |transport: &mut Transport, action, at| {
            transport.apply_at(timing, action, rate.frame_time(at))
        };
        command(&mut transport, PlaybackCommand::Go, 0);
        assert_eq!(transport.snapshot_at(timing, rate.frame_time(10)).frame, 10);
        let waiting = transport.snapshot_at(timing, rate.frame_time(70));
        assert_eq!(waiting.state, PlaybackState::WaitingForGo);
        assert_eq!(waiting.frame, 19);
        assert!(
            transport
                .playing_position(timing, rate.frame_time(70))
                .is_none()
        );
        command(&mut transport, PlaybackCommand::Go, 70);
        assert_eq!(transport.snapshot_at(timing, rate.frame_time(70)).frame, 20);
        let start = rate.frame_time(70);
        let loop_phase = start + rate.frame_time(13);
        assert_eq!(transport.snapshot_at(timing, loop_phase).frame, 23);
        transport.apply_at(timing, PlaybackCommand::Go, loop_phase);
        let armed = transport.snapshot_at(timing, loop_phase);
        assert!(armed.go_armed);
        assert_eq!(armed.frame, 23);
        let release = transport.snapshot_at(timing, loop_phase + rate.frame_time(7));
        assert_eq!(release.frame, 30);
        assert!(!release.go_armed);
        transport.apply_at(
            timing,
            PlaybackCommand::JumpSection(10),
            loop_phase + rate.frame_time(7),
        );
        assert_eq!(
            transport
                .snapshot_at(timing, loop_phase + rate.frame_time(7))
                .frame,
            10
        );
    }
}
