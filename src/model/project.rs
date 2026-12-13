//! Editable show data. Cluster snapshots carry the current runtime show separately.

mod calibration_preset;
pub use calibration_preset::CalibrationPreset;
mod media_cue;
mod placement_fit;
mod project_asset;
mod project_layer;
mod stage;
mod stage_output;
mod track_color;
mod track_settings;
mod visual_placement;

pub use media_cue::MediaCue;
pub use placement_fit::PlacementFit;
pub use project_asset::ProjectAsset;
pub use project_layer::ProjectLayer;
pub use stage::Stage;
pub use stage_output::StageOutput;
pub use track_color::TrackColor;
pub use track_settings::TrackSettings;
pub use visual_placement::VisualPlacement;

use crate::model::{AssetFolder, CueDraft, FrameRate, SceneCue, TimelineSettings, scene_cues};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub frame_rate: FrameRate,
    pub assets: Vec<ProjectAsset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_folders: Vec<AssetFolder>,
    pub layers: Vec<ProjectLayer>,
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene_objects: Vec<super::SceneObject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calibration_presets: Vec<std::sync::Arc<CalibrationPreset>>,
    #[serde(default, skip_serializing_if = "TimelineSettings::is_default")]
    pub timeline_settings: TimelineSettings,
}

impl Project {
    pub const FORMAT_VERSION: u32 = 1;

    pub fn cue(&self, id: &str) -> Option<&MediaCue> {
        let (layer, cue) = self.cue_position(id)?;
        Some(&self.layers[layer].cues[cue])
    }

    pub fn asset_for(&self, cue: &MediaCue) -> Option<&ProjectAsset> {
        let id = cue.asset_id.as_ref()?;
        self.assets.iter().find(|asset| &asset.id == id)
    }

    pub fn asset(&self, id: &str) -> Option<&ProjectAsset> {
        self.assets.iter().find(|asset| asset.id == id)
    }

    pub fn asset_folder(&self, id: &str) -> Option<&AssetFolder> {
        self.asset_folders.iter().find(|folder| folder.id == id)
    }

    /// Returns every cue that currently references an asset.
    pub fn asset_usage(&self, id: &str) -> Vec<&str> {
        self.layers
            .iter()
            .flat_map(|layer| layer.cues.iter())
            .filter(|cue| cue.asset_id.as_deref() == Some(id))
            .map(|cue| cue.id.as_str())
            .collect()
    }

    pub fn scene_at<'a, 'd>(
        &'a self,
        frame: u64,
        drafts: &'d [CueDraft<'a>],
        solo: Option<&str>,
    ) -> impl Iterator<Item = SceneCue<'a>> + use<'a, 'd> {
        scene_cues(
            self.visible_layers(solo),
            &self.stage,
            frame,
            drafts,
            (self.frame_rate, |cue: &MediaCue| {
                self.asset_for(cue)?.duration()
            }),
        )
    }

    pub fn cue_track(&self, id: &str) -> Option<&ProjectLayer> {
        let (index, _) = self.cue_position(id)?;
        self.layers.get(index)
    }

    pub fn expand_cue_groups<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let ids: std::collections::HashSet<_> = ids.into_iter().collect();
        let cues = || self.layers.iter().flat_map(|track| &track.cues);
        let groups: std::collections::HashSet<_> = cues()
            .filter(|cue| ids.contains(cue.id.as_str()))
            .filter_map(|cue| cue.group_id.as_deref())
            .collect();
        cues()
            .filter(|cue| {
                ids.contains(cue.id.as_str())
                    || cue
                        .group_id
                        .as_deref()
                        .is_some_and(|group| groups.contains(group))
            })
            .map(|cue| cue.id.clone())
            .collect()
    }

    pub fn visible_layers<'a>(
        &'a self,
        solo: Option<&str>,
    ) -> impl Iterator<Item = &'a ProjectLayer> + use<'a> {
        let solo = solo.and_then(|id| {
            self.layers
                .iter()
                .position(|track| track.id == id && !track.settings.hidden)
        });
        self.layers
            .iter()
            .enumerate()
            .filter_map(move |(index, track)| {
                (!track.settings.hidden && solo.is_none_or(|selected| index == selected))
                    .then_some(track)
            })
    }

    pub(crate) fn cue_position(&self, id: &str) -> Option<(usize, usize)> {
        self.layers.iter().enumerate().find_map(|(layer, track)| {
            track
                .cues
                .iter()
                .position(|cue| cue.id == id)
                .map(|cue| (layer, cue))
        })
    }

    pub fn duration_frames(&self) -> u64 {
        self.layers
            .iter()
            .filter_map(|layer| layer.cues.last())
            .map(MediaCue::end_frame)
            .max()
            .unwrap_or(0)
    }
}
