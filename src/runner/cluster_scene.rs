use std::sync::Arc;

use crate::model::Program;

use super::cluster_layer::ClusterLayer;

#[derive(Clone)]
pub struct ClusterScene {
    pub models: std::collections::HashMap<String, Arc<crate::model::MeshModel>>,
    pub program: Arc<Program>,
    pub layers: Vec<ClusterLayer>,
}
