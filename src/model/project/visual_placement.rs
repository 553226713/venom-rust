use std::num::NonZeroU32;

use super::PlacementFit;

#[cfg(test)]
mod tests;

/// Spatial placement in master-stage pixels, independent of cue timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualPlacement {
    pub x: i32,
    pub y: i32,
    pub width: NonZeroU32,
    pub height: NonZeroU32,
    #[serde(default)]
    pub fit: PlacementFit,
    #[serde(default = "opaque")]
    pub opacity: u8,
}

impl VisualPlacement {
    pub fn in_output(stage: &super::Stage, output_id: Option<&str>) -> Self {
        let output = output_id.and_then(|id| stage.outputs.iter().find(|output| output.id == id));
        Self {
            x: output.map_or(0, |output| output.x.min(i32::MAX as u32) as i32),
            y: output.map_or(0, |output| output.y.min(i32::MAX as u32) as i32),
            width: output.map_or(stage.width, |output| output.width),
            height: output.map_or(stage.height, |output| output.height),
            fit: PlacementFit::Contain,
            opacity: opaque(),
        }
    }

    pub fn validate(self) -> std::io::Result<()> {
        if self.opacity > 100 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Opacity must be between 0 and 100",
            ));
        }
        Ok(())
    }
}

const fn opaque() -> u8 {
    100
}
