use std::{collections::BTreeMap, time::Duration};

use super::{AssetRef, MediaCue, ProjectLayer, Stage, TimelineSettings};

/// Published, path-independent programme. Runner resolves only cache hashes.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Program {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene_objects: Vec<super::SceneObject>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project_id: String,
    pub stage: Stage,
    pub layers: Vec<ProjectLayer>,
    pub assets: BTreeMap<String, AssetRef>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub video_durations: BTreeMap<String, Duration>,
    #[serde(default, skip_serializing_if = "TimelineSettings::is_default")]
    pub timeline_settings: TimelineSettings,
}

impl Program {
    pub fn video_duration(&self, cue: &MediaCue) -> Option<Duration> {
        self.video_durations.get(cue.asset_id.as_deref()?).copied()
    }
}
