use crate::model::{CueEffects, VisualPlacement};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueAction {
    Move(u64),
    SetEffects(CueEffects),
    SetSurface(Option<String>),
    SetOutput(Option<String>),
    SetPlacement(Option<VisualPlacement>),
    MoveToTrack {
        track_id: String,
        start: u64,
    },
    TrimStart(u64),
    TrimEnd(u64),
    SetRange {
        start: u64,
        duration: u64,
        source_in: u64,
    },
    Split {
        at: u64,
        right_id: String,
    },
    Duplicate {
        start: u64,
        copy_id: String,
    },
}
