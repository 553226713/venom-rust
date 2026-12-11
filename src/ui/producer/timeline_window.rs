#[derive(Clone, Copy)]
pub struct TimelineWindow {
    pub start: u64,
    pub span: u64,
}

impl TimelineWindow {
    pub fn end(self) -> u64 {
        self.start.saturating_add(self.span)
    }

    pub fn fraction(self, frame: u64) -> f64 {
        (i128::from(frame) - i128::from(self.start)) as f64 / self.span as f64
    }

    pub fn frame_at(self, fraction: f64) -> u64 {
        self.start
            .saturating_add((fraction.clamp(0.0, 1.0) * self.span as f64).round() as u64)
    }

    pub fn ticks(self, steps: u64) -> impl Iterator<Item = u64> {
        let steps = u128::from(self.span.min(steps).max(1));
        (0..=steps).map(move |tick| self.start + (u128::from(self.span) * tick / steps) as u64)
    }
}
