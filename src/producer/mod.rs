//! Application services for editing a local show document.

mod document;
mod edit;
mod history;
mod media_edit;
mod preset_edit;
mod preview;
mod preview_audio;
mod preview_audio_plan;
mod preview_transport;
pub use preset_edit::PresetEdit;
mod scene_edit;
pub use scene_edit::SceneEdit;
mod screen_edit;
mod shape_edit;
pub use shape_edit::ShapeEdit;
mod section_edit;
mod show_clipboard;
mod timeline_annotation;
mod timeline_edit;
mod track_command;
mod track_edit;
mod visibility_edit;

pub use visibility_edit::{VisibilityEdit, VisibilityTarget};

pub use document::Document;
pub use edit::{EditCommand, EditContext};
pub use history::{
    ChangeSet, EditHistory, EditLabel, HistoryDirection, HistoryItem, HistoryOutcome, MergeKey,
    ProjectState, RevisionId,
};
pub use preview::{CueDraft, Preview, PreviewContent, PreviewFrame};
pub use preview_audio::PreviewAudio;
pub use preview_transport::PreviewTransport;
pub use screen_edit::ScreenEdit;
pub use section_edit::SectionEdit;
pub use show_clipboard::ShowClipboard;
pub use timeline_annotation::TimelineAnnotation;
pub use timeline_edit::{
    BatchCueMove, CueAction, CueBatch, CueCut, CueDragBounds, CueEdit, CuePlacement, CutAction,
};
pub use track_command::TrackCommand;
pub use track_edit::TrackEdit;
