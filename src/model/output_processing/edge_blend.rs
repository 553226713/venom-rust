use serde::{Deserialize, Serialize};

use super::BlendEdge;

/// Edge blending for one projector output.
///
/// Widths are fractions of the output, from 0 to 0.5. The curve follows the
/// piecewise S-curve used by projection-mapping tools so two complementary
/// outputs add back to a continuous brightness across their overlap.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeBlend {
    #[serde(default)]
    pub left: f32,
    #[serde(default)]
    pub right: f32,
    #[serde(default)]
    pub top: f32,
    #[serde(default)]
    pub bottom: f32,
    #[serde(default = "default_gamma")]
    pub gamma: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_gamma: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_gamma: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_gamma: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom_gamma: Option<f32>,
}

impl EdgeBlend {
    pub const fn neutral() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
            top: 0.0,
            bottom: 0.0,
            gamma: 2.2,
            left_gamma: None,
            right_gamma: None,
            top_gamma: None,
            bottom_gamma: None,
        }
    }

    pub fn widths(self) -> [f32; 4] {
        [self.left, self.right, self.top, self.bottom]
    }

    pub fn gammas(self) -> [f32; 4] {
        [
            self.left_gamma.unwrap_or(self.gamma),
            self.right_gamma.unwrap_or(self.gamma),
            self.top_gamma.unwrap_or(self.gamma),
            self.bottom_gamma.unwrap_or(self.gamma),
        ]
    }

    pub fn width(self, edge: BlendEdge) -> f32 {
        self.widths()[edge.index()]
    }

    pub fn set_width(&mut self, edge: BlendEdge, width: f32) {
        let width = if width.is_finite() {
            width.clamp(0.0, 0.5)
        } else {
            0.0
        };
        match edge {
            BlendEdge::Left => self.left = width,
            BlendEdge::Right => self.right = width,
            BlendEdge::Top => self.top = width,
            BlendEdge::Bottom => self.bottom = width,
        }
    }

    pub fn gamma_for(self, edge: BlendEdge) -> f32 {
        self.gammas()[edge.index()]
    }

    pub fn set_gamma(&mut self, edge: BlendEdge, gamma: Option<f32>) {
        let gamma = gamma.map(|value| {
            if value.is_finite() {
                value.clamp(1.0, 4.0)
            } else {
                2.2
            }
        });
        match edge {
            BlendEdge::Left => self.left_gamma = gamma,
            BlendEdge::Right => self.right_gamma = gamma,
            BlendEdge::Top => self.top_gamma = gamma,
            BlendEdge::Bottom => self.bottom_gamma = gamma,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::neutral()
    }

    pub fn is_active(self) -> bool {
        self.widths().iter().any(|value| *value > 0.0)
    }

    /// Per-axis attenuation at a normalized output position.
    pub fn attenuation(self, uv: [f32; 2]) -> f32 {
        self.widths()
            .into_iter()
            .zip(self.gammas())
            .enumerate()
            .map(|(index, (width, gamma))| {
                if width <= 0.0 {
                    return 1.0;
                }
                let position = match index {
                    0 => uv[0],
                    1 => 1.0 - uv[0],
                    2 => uv[1],
                    _ => 1.0 - uv[1],
                };
                s_curve((position / width).clamp(0.0, 1.0), gamma)
            })
            .product()
    }

    pub fn validate(self) -> bool {
        self.widths()
            .into_iter()
            .all(|value| value.is_finite() && (0.0..=0.5).contains(&value))
            && self.gamma.is_finite()
            && (1.0..=4.0).contains(&self.gamma)
            && self
                .gammas()
                .into_iter()
                .all(|value| value.is_finite() && (1.0..=4.0).contains(&value))
    }
}

impl Default for EdgeBlend {
    fn default() -> Self {
        Self::neutral()
    }
}

const fn default_gamma() -> f32 {
    2.2
}

fn s_curve(position: f32, gamma: f32) -> f32 {
    if position < 0.5 {
        0.5 * (2.0 * position).powf(gamma)
    } else {
        1.0 - 0.5 * (2.0 * (1.0 - position)).powf(gamma)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complementary_edges_cross_at_half_brightness() {
        let mut blend = EdgeBlend::neutral();
        blend.right = 0.2;
        assert!((blend.attenuation([0.9, 0.5]) - 0.5).abs() < 1.0e-6);
        blend.set_width(BlendEdge::Right, 0.75);
        assert_eq!(blend.right, 0.5);
    }

    #[test]
    fn two_complementary_outputs_add_to_one_across_the_overlap() {
        let mut left = EdgeBlend::neutral();
        left.right = 0.2;
        let mut right = EdgeBlend::neutral();
        right.left = 0.2;
        for step in 0..=20 {
            let position = 0.8 + 0.2 * step as f32 / 20.0;
            let total =
                left.attenuation([position, 0.5]) + right.attenuation([position - 0.8, 0.5]);
            assert!((total - 1.0).abs() < 1.0e-5, "{position}: {total}");
        }
    }
}
