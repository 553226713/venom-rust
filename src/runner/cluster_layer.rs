use crate::model::{StageOutput, VisualPlacement};

use super::cluster_content::ClusterContent;

#[derive(Clone)]
pub struct ClusterLayer {
    pub output: Option<StageOutput>,
    pub surface: Option<crate::model::ProjectionShape>,
    pub placement: Option<VisualPlacement>,
    pub gain: f32,
    pub blend_outgoing: bool,
    pub content: ClusterContent,
}
