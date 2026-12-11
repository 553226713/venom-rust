use super::clipboard_target::ClipboardTarget;
use venom::producer::{CueBatch, CueCut, SectionEdit, TimelineAnnotation, TrackEdit};

pub enum TimelineCommand {
    Batch { edit: CueBatch, seek: Option<u64> },
    EditCut { edit: CueCut, frame: u64 },
    RollCut { left: String, frame: u64 },
    Annotate(TimelineAnnotation),
    EditSection(SectionEdit),
    InspectSection(String),
    AddTrack,
    EditTrack { id: String, action: TrackEdit },
    SoloTrack(String),
    DeleteCue { id: String, close_gap: bool },
    DeleteEmptyTrack(String),
    RenameTrack { id: String, name: String },
    RevealMedia(String),
    CopyCue(String),
    Paste(ClipboardTarget),
}
