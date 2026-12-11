use crate::model::{Project, ProjectLayer, Stage, TimelineSettings};

#[derive(Clone)]
pub(in crate::producer) struct TimelineState {
    layers: Vec<ProjectLayer>,
    settings: TimelineSettings,
    stage: Stage,
}

impl TimelineState {
    pub fn capture(project: &Project) -> Self {
        Self {
            layers: project.layers.clone(),
            settings: project.timeline_settings.clone(),
            stage: project.stage.clone(),
        }
    }

    pub fn matches(&self, project: &Project) -> bool {
        self.layers == project.layers
            && self.settings == project.timeline_settings
            && self.stage == project.stage
    }

    pub fn replace(self, project: &mut Project) -> Self {
        Self {
            layers: std::mem::replace(&mut project.layers, self.layers),
            settings: std::mem::replace(&mut project.timeline_settings, self.settings),
            stage: std::mem::replace(&mut project.stage, self.stage),
        }
    }
}
