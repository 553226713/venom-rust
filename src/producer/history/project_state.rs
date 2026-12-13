use std::mem::size_of;

use crate::model::{
    AssetFolder, Project, ProjectAsset, ProjectLayer, ProjectionShape, Stage, StageOutput,
};

use super::ChangeSet;

/// Complete editable project state, used as the undo/redo memento.
///
/// Keeping the whole `Project` here means new model fields become undoable
/// without a command-specific inverse implementation.
#[derive(Clone)]
pub struct ProjectState {
    project: Project,
}

impl ProjectState {
    pub fn capture(project: &Project) -> Self {
        Self {
            project: project.clone(),
        }
    }

    pub fn restore(self, project: &mut Project) {
        *project = self.project;
    }

    pub fn matches(&self, project: &Project) -> bool {
        self.project == *project
    }

    pub fn change(&self, project: &Project) -> ChangeSet {
        let before = &self.project;
        ChangeSet {
            identity: before.format_version != project.format_version
                || before.id != project.id
                || before.name != project.name
                || before.frame_rate != project.frame_rate,
            assets: before.assets != project.assets,
            folders: before.asset_folders != project.asset_folders,
            layers: before.layers != project.layers,
            stage: before.stage != project.stage
                || before.scene_objects != project.scene_objects
                || before.calibration_presets != project.calibration_presets,
            settings: before.timeline_settings != project.timeline_settings,
        }
    }

    /// Rough heap estimate for history budgeting. It intentionally avoids
    /// serializing the project on every edit.
    pub fn estimated_bytes(&self) -> usize {
        estimate_project(&self.project)
    }
}

fn string_bytes(value: &str) -> usize {
    value.len()
}

fn option_string_bytes(value: Option<&str>) -> usize {
    value.map_or(0, string_bytes)
}

fn estimate_project(project: &Project) -> usize {
    size_of::<Project>()
        + string_bytes(&project.id)
        + string_bytes(&project.name)
        + estimate_assets(&project.assets)
        + estimate_folders(&project.asset_folders)
        + estimate_layers(&project.layers)
        + estimate_stage(&project.stage)
        + project
            .scene_objects
            .iter()
            .map(|o| size_of::<crate::model::SceneObject>() + o.name.len() + o.id.len())
            .sum::<usize>()
        + project.calibration_presets.len()
            * size_of::<std::sync::Arc<crate::model::CalibrationPreset>>()
        + project
            .timeline_settings
            .markers
            .iter()
            .map(|marker| string_bytes(&marker.id) + string_bytes(&marker.name))
            .sum::<usize>()
        + project
            .timeline_settings
            .sections
            .iter()
            .map(|section| string_bytes(&section.id) + string_bytes(&section.name))
            .sum::<usize>()
}

fn estimate_assets(assets: &[ProjectAsset]) -> usize {
    assets
        .iter()
        .map(|asset| {
            string_bytes(&asset.id)
                + string_bytes(&asset.name)
                + asset.source.as_os_str().len()
                + option_string_bytes(asset.content.content_id())
                + option_string_bytes(asset.folder_id.as_deref())
                + asset
                    .tags
                    .iter()
                    .map(|tag| string_bytes(tag))
                    .sum::<usize>()
        })
        .sum()
}

fn estimate_folders(folders: &[AssetFolder]) -> usize {
    folders
        .iter()
        .map(|folder| string_bytes(&folder.id) + string_bytes(&folder.name))
        .sum()
}

fn estimate_layers(layers: &[ProjectLayer]) -> usize {
    layers
        .iter()
        .map(|layer| {
            string_bytes(&layer.id)
                + string_bytes(&layer.name)
                + layer
                    .cues
                    .iter()
                    .map(|cue| {
                        string_bytes(&cue.id)
                            + option_string_bytes(cue.asset_id.as_deref())
                            + option_string_bytes(cue.surface_id.as_deref())
                            + option_string_bytes(cue.output_id.as_deref())
                            + option_string_bytes(cue.group_id.as_deref())
                    })
                    .sum::<usize>()
        })
        .sum()
}

fn estimate_stage(stage: &Stage) -> usize {
    estimate_shapes(&stage.surfaces) + stage.outputs.iter().map(estimate_output).sum::<usize>()
}

fn estimate_output(output: &StageOutput) -> usize {
    string_bytes(&output.id)
        + option_string_bytes(output.name.as_deref())
        + size_of::<Option<crate::model::ScreenCalibration>>()
        + size_of::<Option<crate::model::OutputTestPattern>>()
        + estimate_shapes(&output.masks)
}

fn estimate_shapes(shapes: &[ProjectionShape]) -> usize {
    shapes
        .iter()
        .map(|shape| {
            string_bytes(&shape.id)
                + string_bytes(&shape.name)
                + shape
                    .outline
                    .contours
                    .iter()
                    .map(|path| path.len() * size_of::<[i32; 6]>())
                    .sum::<usize>()
        })
        .sum()
}
