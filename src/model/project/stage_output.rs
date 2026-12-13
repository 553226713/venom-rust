use std::num::NonZeroU32;

use crate::model::{
    BlackLevel, ColorCorrection, EdgeBlend, OutputRotation, OutputTestPattern, ScreenCalibration,
};

/// A projector raster or a direct crop in canvas pixels. Projectors sample the entire canvas via UVs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projector: Option<crate::model::Projector>,
    /// Four-corner geometry correction. Missing values keep the direct crop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration: Option<ScreenCalibration>,
    /// Setup aid persisted with the output so the Runner shows the same test
    /// image. It does not affect normal playback when set to `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pattern: Option<OutputTestPattern>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<crate::model::ProjectionShape>,
    #[serde(default, skip_serializing_if = "EdgeBlend::is_default")]
    pub edge_blend: EdgeBlend,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend_partner: Option<String>,
    #[serde(default, skip_serializing_if = "BlackLevel::is_default")]
    pub black_level: BlackLevel,
    #[serde(default, skip_serializing_if = "ColorCorrection::is_default")]
    pub color: ColorCorrection,
    #[serde(default, skip_serializing_if = "OutputRotation::is_none")]
    pub rotation: OutputRotation,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default = "crate::model::default_true")]
    pub visible: bool,
    pub x: u32,
    pub y: u32,
    pub width: NonZeroU32,
    pub height: NonZeroU32,
}

impl StageOutput {
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    pub fn calibration(&self) -> Option<&ScreenCalibration> {
        self.calibration
            .as_ref()
            .filter(|value| !value.is_identity())
    }

    pub fn has_calibration(&self) -> bool {
        self.calibration().is_some()
    }
}

impl OutputRotation {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}
