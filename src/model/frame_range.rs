/// A half-open range in programme frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameRange {
    pub start: u64,
    pub end: u64,
}

impl FrameRange {
    pub fn contains(self, frame: u64) -> bool {
        (self.start..self.end).contains(&frame)
    }

    pub fn bounded(self, length: u64) -> Option<Self> {
        let end = self.end.min(length);
        (self.start < end).then_some(Self {
            start: self.start,
            end,
        })
    }
}
