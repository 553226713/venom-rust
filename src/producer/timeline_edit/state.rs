use crate::model::{AssetFolder, Project, ProjectAsset, ProjectLayer, Stage, TimelineSettings};

#[derive(Clone)]
pub(in crate::producer) struct TimelineState {
    assets: Vec<ProjectAsset>,
    asset_folders: Vec<AssetFolder>,
    layers: Vec<ProjectLayer>,
    settings: TimelineSettings,
    stage: Stage,
}

impl TimelineState {
    pub fn capture(project: &Project) -> Self {
        Self {
            assets: project.assets.clone(),
            asset_folders: project.asset_folders.clone(),
            layers: project.layers.clone(),
            settings: project.timeline_settings.clone(),
            stage: project.stage.clone(),
        }
    }

    pub fn matches(&self, project: &Project) -> bool {
        self.layers == project.layers
            && self.assets == project.assets
            && self.asset_folders == project.asset_folders
            && self.settings == project.timeline_settings
            && self.stage == project.stage
    }

    pub fn replace(self, project: &mut Project) -> Self {
        Self {
            assets: std::mem::replace(&mut project.assets, self.assets),
            asset_folders: std::mem::replace(&mut project.asset_folders, self.asset_folders),
            layers: std::mem::replace(&mut project.layers, self.layers),
            settings: std::mem::replace(&mut project.timeline_settings, self.settings),
            stage: std::mem::replace(&mut project.stage, self.stage),
        }
    }
}
