pub enum TimelineAnnotation {
    AddMarker(u64),
    MoveMarker { id: String, frame: u64 },
    RenameMarker { id: String, name: String },
    RemoveMarker(String),
    SetIn(u64),
    SetOut(u64),
    ClearRange,
    SetLoop(bool),
}
