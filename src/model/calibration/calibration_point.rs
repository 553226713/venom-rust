use serde::{Deserialize, Serialize};

/// A point in normalized output or source coordinates.
///
/// `(0, 0)` is the output's top-left corner and `(1, 1)` its bottom-right
/// corner. Values may leave the unit square during calibration so projectors
/// can overscan, but they must always be finite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationPoint {
    pub x: f32,
    pub y: f32,
}

impl CalibrationPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub const fn origin() -> Self {
        Self::new(0.0, 0.0)
    }

    pub const fn unit() -> Self {
        Self::new(1.0, 1.0)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub(crate) fn x64(self) -> f64 {
        f64::from(self.x)
    }

    pub(crate) fn y64(self) -> f64 {
        f64::from(self.y)
    }
}
