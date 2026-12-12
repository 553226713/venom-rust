use venom::{
    playback::PlaybackCommand,
    producer::{CueEdit, ScreenEdit, SectionEdit, ShapeEdit, TimelineAnnotation, TrackEdit},
};

use crate::{media_library::MediaAction, output_routing::Target, selection::SelectionTarget};

pub enum InspectorAction {
    Edit(InspectorEdit),
    Select(SelectionTarget),
    Media(MediaAction),
    Timeline(crate::timeline_command::TimelineCommand),
    SetOutputTarget { id: String, target: Option<Target> },
    PreviewOutput(String),
    EditMasks(String),
    Playback(PlaybackCommand),
}

pub enum InspectorEdit {
    ProjectName(String),
    Cue(CueEdit),
    Track { id: String, edit: TrackEdit },
    Screen(ScreenEdit),
    Shape(ShapeEdit),
    Section(SectionEdit),
    Marker(TimelineAnnotation),
}
