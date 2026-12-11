use std::num::{NonZeroU32, NonZeroU64};

use super::{AssetRef, Cue, FrameRate, Timeline};

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub revision: u64,
    pub timeline: Timeline,
}

impl Show {
    pub fn test_pattern() -> Self {
        Self {
            revision: 1,
            timeline: Timeline {
                hidden: false,
                program: None,
                frame_rate: FrameRate::new(NonZeroU32::new(30).unwrap(), NonZeroU32::MIN),
                cue: Cue {
                    asset: AssetRef::TestPattern,
                    duration_frames: NonZeroU64::new(900).unwrap(),
                },
            },
        }
    }
}
