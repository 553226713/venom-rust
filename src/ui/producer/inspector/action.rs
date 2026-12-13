use venom::{
    playback::PlaybackCommand,
    producer::{CueEdit, ScreenEdit, SectionEdit, ShapeEdit, TimelineAnnotation, TrackEdit},
};

use crate::{media_library::MediaAction, output_routing::Target, selection::SelectionTarget};

pub enum InspectorAction {
    Edit(InspectorEdit),
    Preset(venom::producer::PresetEdit),
    ExportPreset(String),
    ImportPreset,
    Select(SelectionTarget),
    Media(MediaAction),
    Timeline(crate::timeline_command::TimelineCommand),
    SetOutputTarget { id: String, target: Option<Target> },
    PreviewOutput(String),
    EditMasks(String),
    Playback(PlaybackCommand),
}

pub enum InspectorEdit {
    Scene(venom::producer::SceneEdit),
    ProjectName(String),
    Cue(CueEdit),
    Track { id: String, edit: TrackEdit },
    Screen(Box<ScreenEdit>),
    Shape(ShapeEdit),
    Section(SectionEdit),
    Marker(TimelineAnnotation),
}
