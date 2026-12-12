use super::media_drop::MediaDrop;
use super::selection::SelectionTarget;
use super::timeline_command::TimelineCommand;
use venom::producer::CueEdit;

#[derive(Default)]
pub struct TimelineInteraction {
    pub seek: Option<u64>,
    pub started_drag: bool,
    pub edit: Option<(CueEdit, u64)>,
    pub media_drop: Option<MediaDrop>,
    pub error: Option<String>,
    pub command: Option<TimelineCommand>,
    pub selection: Option<SelectionTarget>,
}
