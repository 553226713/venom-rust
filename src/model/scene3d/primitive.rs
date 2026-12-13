use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Primitive {
    Obj {
        asset_id: String,
    },
    Glb {
        asset_id: String,
    },
    Plane {
        width: f32,
        height: f32,
    },
    Box {
        width: f32,
        height: f32,
        depth: f32,
    },
    Cylinder {
        radius: f32,
        height: f32,
    },
    Arc {
        radius: f32,
        height: f32,
        degrees: f32,
    },
}

impl Primitive {
    pub fn model_extension(&self) -> Option<&str> {
        match self {
            Self::Glb { .. } => Some("glb"),
            Self::Obj { .. } => Some("obj"),
            _ => None,
        }
    }
    pub fn asset_id(&self) -> Option<&str> {
        if let Self::Glb { asset_id } | Self::Obj { asset_id } = self {
            Some(asset_id)
        } else {
            None
        }
    }
    pub const TEMPLATES: [Self; 4] = [
        Self::Arc {
            radius: 5.,
            height: 3.,
            degrees: 120.,
        },
        Self::Plane {
            width: 4.,
            height: 3.,
        },
        Self::Box {
            width: 2.,
            height: 2.,
            depth: 2.,
        },
        Self::Cylinder {
            radius: 1.,
            height: 3.,
        },
    ];
    pub fn label(&self) -> &'static str {
        match self {
            Self::Glb { .. } => "GLB model",
            Self::Obj { .. } => "OBJ model",
            Self::Plane { .. } => "Plane",
            Self::Box { .. } => "Box",
            Self::Cylinder { .. } => "Cylinder",
            Self::Arc { .. } => "Curved screen",
        }
    }
    pub fn valid(&self) -> bool {
        let length = |v: f32| (0.01..=1000.).contains(&v);
        match *self {
            Self::Glb { ref asset_id } | Self::Obj { ref asset_id } => !asset_id.trim().is_empty(),
            Self::Plane { width, height } => length(width) && length(height),
            Self::Box {
                width,
                height,
                depth,
            } => length(width) && length(height) && length(depth),
            Self::Cylinder { radius, height } => length(radius) && length(height),
            Self::Arc {
                radius,
                height,
                degrees,
            } => length(radius) && length(height) && (1.0..=360.).contains(&degrees),
        }
    }
}
