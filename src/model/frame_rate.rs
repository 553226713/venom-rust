use std::{num::NonZeroU32, time::Duration};

use super::FrameRange;

/// Frames per second as a ratio, including fractional rates such as 30000/1001.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRate {
    numerator: NonZeroU32,
    denominator: NonZeroU32,
}

impl FrameRate {
    pub const fn new(numerator: NonZeroU32, denominator: NonZeroU32) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub const fn numerator(self) -> NonZeroU32 {
        self.numerator
    }

    pub const fn denominator(self) -> NonZeroU32 {
        self.denominator
    }

    pub(crate) fn elapsed_frames(self, elapsed: Duration) -> u128 {
        let nanos_per_second = 1_000_000_000u128;
        elapsed.as_nanos() * u128::from(self.numerator.get())
            / (nanos_per_second * u128::from(self.denominator.get()))
    }

    pub fn frame_time(self, frame: u64) -> Duration {
        let nanos = (u128::from(frame) * u128::from(self.denominator.get()) * 1_000_000_000)
            .div_ceil(u128::from(self.numerator.get()));
        Self::duration_from_nanos(nanos)
    }

    pub(crate) fn loop_position(
        self,
        range: FrameRange,
        anchor: u64,
        elapsed: Duration,
    ) -> (u64, Duration) {
        let units = 1_000_000_000 * u128::from(self.denominator.get());
        let rate = u128::from(self.numerator.get());
        let offset = if range.contains(anchor) {
            anchor - range.start
        } else {
            0
        };
        let length = u128::from(range.end - range.start) * units;
        let phase = (u128::from(offset) * units + elapsed.as_nanos() * rate) % length;
        let frame = range.start + (phase / units) as u64;
        let nanos = (u128::from(range.start) * units + phase).div_ceil(rate);
        (frame, Self::duration_from_nanos(nanos))
    }

    pub(crate) fn section_loop_position(
        self,
        range: FrameRange,
        anchor: u64,
        elapsed: Duration,
    ) -> (u64, Duration) {
        let units = 1_000_000_000 * u128::from(self.denominator.get());
        let rate = u128::from(self.numerator.get());
        let after_cut =
            (elapsed.as_nanos() * rate).saturating_sub(u128::from(range.end - anchor) * units);
        let phase = after_cut % (u128::from(range.end - range.start) * units);
        let frame = range.start + (phase / units) as u64;
        let nanos = (u128::from(range.start) * units + phase).div_ceil(rate);
        (frame, Self::duration_from_nanos(nanos))
    }

    fn duration_from_nanos(nanos: u128) -> Duration {
        let seconds = nanos / 1_000_000_000;
        if let Ok(seconds) = u64::try_from(seconds) {
            Duration::new(seconds, (nanos % 1_000_000_000) as u32)
        } else {
            Duration::MAX
        }
    }

    pub(crate) fn covering_frames(self, duration: Duration) -> u128 {
        (duration.as_nanos() * u128::from(self.numerator.get()))
            .div_ceil(1_000_000_000 * u128::from(self.denominator.get()))
    }

    /// Converts frame boundaries, including the exclusive boundary after frame u64::MAX.
    pub(crate) fn convert_frame(self, frame: u128, target: Self) -> u128 {
        let numerator =
            frame * u128::from(self.denominator.get()) * u128::from(target.numerator.get());
        let denominator = u128::from(self.numerator.get()) * u128::from(target.denominator.get());
        (numerator + denominator / 2) / denominator
    }
}
