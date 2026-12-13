//! Show data shared by editing, scheduling, and playback.

mod asset;
mod asset_category;
mod asset_ref;
mod calibration;
mod cue;
mod cue_draft;
mod cue_effects;
mod frame_range;
mod frame_rate;
mod image_format;
mod media_end;
mod outline;
pub use outline::{BezierNode, Outline, ProjectionShape};
mod output_processing;
mod output_test_pattern;
pub use output_processing::{
    BlackLevel, BlendEdge, BlendOverlap, ColorCorrection, EdgeBlend, OutputRotation,
};
pub use output_test_pattern::OutputTestPattern;
mod program;
mod project;
mod scene3d;
mod scene_cue;
pub use scene3d::{MeshModel, Primitive, Projector, SceneObject};

pub(crate) fn default_true() -> bool {
    true
}
mod section_end;
mod show;
mod show_section;
mod timeline;
mod timeline_marker;
mod timeline_settings;
mod video_format;

pub use asset::{AssetFolder, AssetManifest, AssetMetadata, ManifestAsset};
pub use asset_category::AssetCategory;
pub use asset_ref::AssetRef;
pub use calibration::{
    CalibrationError, CalibrationPoint, Homography, MAX_GRID_SIZE, MIN_GRID_SIZE,
    MeshInterpolation, MeshWarp, PRESET_GRID_SIZE, ScreenCalibration, ScreenWarpMode,
};
pub use cue::Cue;
pub use cue_draft::CueDraft;
pub use cue_effects::CueEffects;
pub use frame_range::FrameRange;
pub use frame_rate::FrameRate;
pub use image_format::ImageFormat;
pub use media_end::MediaEnd;
pub use program::Program;
pub use project::{
    CalibrationPreset, MediaCue, PlacementFit, Project, ProjectAsset, ProjectLayer, Stage,
    StageOutput, TrackColor, TrackSettings, VisualPlacement,
};
pub use scene_cue::{SceneCue, scene_cues};
pub use section_end::SectionEnd;
pub use show::Show;
pub use show_section::ShowSection;
pub use timeline::Timeline;
pub use timeline_marker::TimelineMarker;
pub use timeline_settings::TimelineSettings;
pub use video_format::VideoFormat;
