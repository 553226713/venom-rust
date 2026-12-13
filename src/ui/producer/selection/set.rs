#![allow(dead_code)]

use crate::calibration_handle::CalibrationHandle;
use venom::model::Project;

use super::{NodeRef, SelectionOrigin, SelectionTarget};

#[derive(Clone, Debug)]
pub struct Selection {
    items: Vec<SelectionTarget>,
    primary: Option<SelectionTarget>,
    origin: SelectionOrigin,
    nodes: Vec<NodeRef>,
    point: Option<CalibrationHandle>,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            items: vec![SelectionTarget::Project],
            primary: Some(SelectionTarget::Project),
            origin: SelectionOrigin::Navigator,
            nodes: Vec::new(),
            point: None,
        }
    }
}

impl Selection {
    pub fn items(&self) -> &[SelectionTarget] {
        &self.items
    }

    pub fn primary(&self) -> Option<&SelectionTarget> {
        self.primary.as_ref()
    }

    pub fn origin(&self) -> SelectionOrigin {
        self.origin
    }

    pub fn nodes(&self) -> &[NodeRef] {
        &self.nodes
    }

    pub fn is_cue(&self) -> bool {
        matches!(self.primary(), Some(SelectionTarget::Cue(_)))
    }

    pub fn cue_ids(&self) -> Vec<&str> {
        self.items
            .iter()
            .filter_map(|item| match item {
                SelectionTarget::Cue(id) => Some(id.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn select(&mut self, target: SelectionTarget, origin: SelectionOrigin) {
        self.items = vec![target.clone()];
        self.primary = Some(target);
        self.origin = origin;
        self.nodes.clear();
        self.point = None;
    }

    pub fn select_project(&mut self, origin: SelectionOrigin) {
        self.select(SelectionTarget::Project, origin);
    }

    pub fn select_many(&mut self, targets: Vec<SelectionTarget>, origin: SelectionOrigin) {
        if targets.is_empty() {
            self.select_project(origin);
            return;
        }
        self.primary = targets.first().cloned();
        self.items = targets;
        self.origin = origin;
        self.nodes.clear();
        self.point = None;
    }

    pub fn select_cues(&mut self, ids: impl IntoIterator<Item = String>, origin: SelectionOrigin) {
        let items: Vec<_> = ids.into_iter().map(SelectionTarget::Cue).collect();
        if items.is_empty() {
            self.select_project(origin);
            return;
        }
        self.primary = items.first().cloned();
        self.items = items;
        self.origin = origin;
        self.nodes.clear();
        self.point = None;
    }

    pub fn point(&self) -> Option<CalibrationHandle> {
        self.point
    }

    pub fn set_point(&mut self, point: Option<CalibrationHandle>) {
        if matches!(self.primary, Some(SelectionTarget::Output(_))) {
            self.point = point;
        }
    }

    pub fn set_nodes(&mut self, nodes: Vec<NodeRef>) {
        if matches!(self.primary, Some(SelectionTarget::Surface(_))) && self.nodes != nodes {
            self.nodes = nodes;
        }
    }

    pub fn same_cues(&self, ids: &[String]) -> bool {
        let selected: Vec<_> = self.cue_ids().into_iter().map(str::to_owned).collect();
        selected.len() == ids.len() && ids.iter().all(|id| selected.iter().any(|sel| sel == id))
    }

    pub fn reconcile(&mut self, project: &Project) {
        let previous = self.primary.clone();
        self.items.retain(|target| exists(project, target));
        if self.items.is_empty() {
            let fallback = previous
                .and_then(|target| fallback(project, target))
                .unwrap_or(SelectionTarget::Project);
            self.items.push(fallback);
        }
        if self
            .primary
            .as_ref()
            .is_none_or(|primary| !self.items.contains(primary))
        {
            self.primary = self.items.first().cloned();
        }
        self.point = self.point.filter(|point| {
            let Some(SelectionTarget::Output(id)) = self.primary() else {
                return false;
            };
            project
                .stage
                .outputs
                .iter()
                .find(|o| &o.id == id)
                .and_then(|o| o.calibration.as_ref())
                .is_some_and(|cal| point.valid_for(cal))
        });
        if !matches!(self.primary, Some(SelectionTarget::Surface(_))) {
            self.nodes.clear();
        } else if let Some(SelectionTarget::Surface(id)) = self.primary.as_ref() {
            if let Some(shape) = project.stage.surfaces.iter().find(|shape| &shape.id == id) {
                self.nodes.retain(|node| {
                    shape
                        .outline
                        .contours
                        .get(node.contour)
                        .is_some_and(|path| node.index < path.len())
                });
            } else {
                self.nodes.clear();
            }
        }
    }
}

fn fallback(project: &Project, target: SelectionTarget) -> Option<SelectionTarget> {
    match target {
        SelectionTarget::Cue(id) => project
            .cue_track(&id)
            .map(|track| SelectionTarget::Track(track.id.clone())),
        SelectionTarget::SceneObject(_)
        | SelectionTarget::Output(_)
        | SelectionTarget::Surface(_) => Some(SelectionTarget::Stage),
        SelectionTarget::Mask { output, .. } => {
            if project
                .stage
                .outputs
                .iter()
                .any(|screen| screen.id == output)
            {
                Some(SelectionTarget::Output(output))
            } else {
                Some(SelectionTarget::Stage)
            }
        }
        SelectionTarget::Project | SelectionTarget::Stage => Some(target),
        _ => None,
    }
}

fn exists(project: &Project, target: &SelectionTarget) -> bool {
    match target {
        SelectionTarget::Project | SelectionTarget::Stage => true,
        SelectionTarget::Output(id) => project.stage.outputs.iter().any(|output| &output.id == id),
        SelectionTarget::SceneObject(id) => project.scene_objects.iter().any(|o| &o.id == id),
        SelectionTarget::Surface(id) => project.stage.surfaces.iter().any(|shape| &shape.id == id),
        SelectionTarget::Mask { output, id } => project
            .stage
            .outputs
            .iter()
            .find(|screen| &screen.id == output)
            .is_some_and(|screen| screen.masks.iter().any(|mask| &mask.id == id)),
        SelectionTarget::Track(id) => project.layers.iter().any(|track| &track.id == id),
        SelectionTarget::Cue(id) => project.cue(id).is_some(),
        SelectionTarget::Asset(id) => project.asset(id).is_some(),
        SelectionTarget::AssetFolder(id) => project.asset_folder(id).is_some(),
        SelectionTarget::Marker(id) => project
            .timeline_settings
            .markers
            .iter()
            .any(|marker| &marker.id == id),
        SelectionTarget::Section(id) => project
            .timeline_settings
            .sections
            .iter()
            .any(|section| &section.id == id),
    }
}
