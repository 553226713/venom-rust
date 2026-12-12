use serde::{Deserialize, Serialize};

use crate::model::CalibrationPoint;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputRotation {
    #[default]
    None,
    Clockwise90,
    Degrees180,
    Clockwise270,
}

impl OutputRotation {
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::Clockwise90,
        Self::Degrees180,
        Self::Clockwise270,
    ];

    pub const fn degrees(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Clockwise90 => 90,
            Self::Degrees180 => 180,
            Self::Clockwise270 => 270,
        }
    }

    /// Rotates source content into projector space.
    pub fn source_to_output(self, point: CalibrationPoint) -> CalibrationPoint {
        match self {
            Self::None => point,
            Self::Clockwise90 => CalibrationPoint::new(1.0 - point.y, point.x),
            Self::Degrees180 => CalibrationPoint::new(1.0 - point.x, 1.0 - point.y),
            Self::Clockwise270 => CalibrationPoint::new(point.y, 1.0 - point.x),
        }
    }

    /// Inverts `source_to_output` for output-side sampling.
    pub fn output_to_source(self, point: CalibrationPoint) -> CalibrationPoint {
        match self {
            Self::None => point,
            Self::Clockwise90 => CalibrationPoint::new(point.y, 1.0 - point.x),
            Self::Degrees180 => CalibrationPoint::new(1.0 - point.x, 1.0 - point.y),
            Self::Clockwise270 => CalibrationPoint::new(1.0 - point.y, point.x),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rotation_round_trips() {
        let point = CalibrationPoint::new(0.21, 0.73);
        for rotation in OutputRotation::ALL {
            let output = rotation.source_to_output(point);
            let source = rotation.output_to_source(output);
            assert!((source.x - point.x).abs() < 1.0e-6);
            assert!((source.y - point.y).abs() < 1.0e-6);
        }
    }
}
