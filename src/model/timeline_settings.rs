use super::{FrameRange, ShowSection, TimelineMarker};

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimelineSettings {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<TimelineMarker>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<ShowSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_area: Option<FrameRange>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub looping: bool,
}

impl TimelineSettings {
    pub(crate) fn is_default(&self) -> bool {
        self.markers.is_empty()
            && self.sections.is_empty()
            && self.work_area.is_none()
            && !self.looping
    }

    pub fn loop_range(&self, duration: u64) -> Option<FrameRange> {
        if !self.looping || duration == 0 {
            return None;
        }
        Some(
            self.work_area
                .and_then(|area| area.bounded(duration))
                .unwrap_or(FrameRange {
                    start: 0,
                    end: duration,
                }),
        )
    }
}
