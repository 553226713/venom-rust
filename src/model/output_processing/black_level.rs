use serde::{Deserialize, Serialize};

/// Per-channel projector black lift, applied outside the blend overlap.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlackLevel {
    #[serde(default)]
    pub red: f32,
    #[serde(default)]
    pub green: f32,
    #[serde(default)]
    pub blue: f32,
    #[serde(default = "default_feather")]
    pub feather: f32,
}

impl BlackLevel {
    pub const fn neutral() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            feather: 0.5,
        }
    }

    pub fn channels(self) -> [f32; 3] {
        [self.red, self.green, self.blue]
    }

    pub fn is_default(&self) -> bool {
        *self == Self::neutral()
    }

    pub fn is_active(self) -> bool {
        self.channels().iter().any(|value| *value > 0.0)
    }

    pub fn validate(self) -> bool {
        self.channels()
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=0.1).contains(&value))
            && self.feather.is_finite()
            && (0.0..=1.0).contains(&self.feather)
    }
}

impl Default for BlackLevel {
    fn default() -> Self {
        Self::neutral()
    }
}

const fn default_feather() -> f32 {
    0.5
}
