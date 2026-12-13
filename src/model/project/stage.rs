use std::num::NonZeroU32;

use super::StageOutput;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub width: NonZeroU32,
    pub height: NonZeroU32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<crate::model::ProjectionShape>,
    pub outputs: Vec<StageOutput>,
}

impl Stage {
    pub fn contains(&self, output: &StageOutput) -> bool {
        if output.projector.as_ref().is_some_and(|p| p.enabled) {
            return output.width.get() <= 16384
                && output.height.get() <= 16384
                && output.x.checked_add(output.width.get()).is_some()
                && output.y.checked_add(output.height.get()).is_some();
        }
        u64::from(output.x) + u64::from(output.width.get()) <= u64::from(self.width.get())
            && u64::from(output.y) + u64::from(output.height.get()) <= u64::from(self.height.get())
    }
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            width: NonZeroU32::new(1920).unwrap(),
            height: NonZeroU32::new(1080).unwrap(),
            surfaces: Vec::new(),
            outputs: Vec::new(),
        }
    }
}
