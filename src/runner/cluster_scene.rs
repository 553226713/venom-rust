use std::sync::Arc;

use crate::model::Program;

use super::cluster_layer::ClusterLayer;

#[derive(Clone)]
pub struct ClusterScene {
    pub program: Arc<Program>,
    pub layers: Vec<ClusterLayer>,
}
