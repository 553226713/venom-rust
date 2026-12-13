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
    /// Fraction of the lift suppressed in each overlap, in BlendEdge order.
    #[serde(default, skip_serializing_if = "no_reduction")]
    pub overlap_reduction: [f32; 4],
}

impl BlackLevel {
    pub const fn neutral() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            feather: 0.5,
            overlap_reduction: [0.0; 4],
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

    /// Relative RGB lift after the output fade. Mirrors fragment_lift followed
    /// by fragment_edge, with a smooth transition at the inner strip boundary.
    pub fn lift_weight(self, blend: super::EdgeBlend, uv: [f32; 2]) -> f32 {
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let alpha = blend.attenuation(uv);
        let mut factor = alpha + (smooth(alpha) - alpha) * self.feather;
        let distances = [uv[0], 1.0 - uv[0], uv[1], 1.0 - uv[1]];
        for ((d, w), reduction) in distances
            .into_iter()
            .zip(blend.widths())
            .zip(self.overlap_reduction)
        {
            if w > 0.0 && reduction > 0.0 {
                let t = ((1.0 - d / w) / self.feather.max(0.001)).clamp(0.0, 1.0);
                factor *= 1.0 - reduction * smooth(t);
            }
        }
        factor * alpha
    }

    pub fn validate(self) -> bool {
        self.channels()
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=0.1).contains(&value))
            && self
                .overlap_reduction
                .into_iter()
                .all(|v| (0.0..=1.0).contains(&v))
            && self.feather.is_finite()
            && (0.0..=1.0).contains(&self.feather)
    }
}

impl Default for BlackLevel {
    fn default() -> Self {
        Self::neutral()
    }
}

fn no_reduction(values: &[f32; 4]) -> bool {
    *values == [0.0; 4]
}

const fn default_feather() -> f32 {
    0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BlendEdge, EdgeBlend};
    #[test]
    fn reduction_only_affects_selected_overlap_and_survives_reload() {
        let mut black = BlackLevel::neutral();
        black.red = 0.03;
        let mut blend = EdgeBlend::neutral();
        for edge in BlendEdge::ALL {
            blend.set_width(edge, 0.25);
        }
        let sites = [[0.125, 0.5], [0.875, 0.5], [0.5, 0.125], [0.5, 0.875]];
        for edge in BlendEdge::ALL {
            black.overlap_reduction = [0.0; 4];
            black.overlap_reduction[edge.index()] = 1.0;
            assert_eq!(black.lift_weight(blend, [0.5, 0.5]), 1.0);
            for (i, uv) in sites.iter().enumerate() {
                assert_eq!(
                    black.lift_weight(blend, *uv),
                    if i == edge.index() { 0.0 } else { 0.25 }
                );
            }
            assert_eq!(
                black.lift_weight(EdgeBlend::neutral(), sites[edge.index()]),
                1.0
            );
            assert_eq!(
                serde_json::from_str::<BlackLevel>(&serde_json::to_string(&black).unwrap())
                    .unwrap(),
                black
            );
        }
        black.overlap_reduction[0] = 1.1;
        assert!(!black.validate());
    }
}
