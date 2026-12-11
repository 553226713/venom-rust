use crate::model::{TrackColor, VisualPlacement};

pub enum TrackEdit {
    SetLocked(bool),
    SetHidden(bool),
    SetCollapsed(bool),
    SetColor(Option<TrackColor>),
    SetPlacement(Option<VisualPlacement>),
    Reorder { target: String },
}
