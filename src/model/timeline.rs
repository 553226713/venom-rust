use std::sync::Arc;

use super::{Cue, FrameRate, Program};

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    pub frame_rate: FrameRate,
    pub cue: Cue,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<Arc<Program>>,
}

impl Timeline {
    pub fn last_frame(&self) -> u64 {
        self.cue.duration_frames.get() - 1
    }
}
