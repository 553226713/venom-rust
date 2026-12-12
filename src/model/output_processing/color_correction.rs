use serde::{Deserialize, Serialize};

/// Per-output color correction, evaluated in linear light.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorCorrection {
    #[serde(default = "one")]
    pub brightness: f32,
    #[serde(default = "one")]
    pub contrast: f32,
    #[serde(default = "one")]
    pub gamma: f32,
}

impl ColorCorrection {
    pub const fn neutral() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            gamma: 1.0,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::neutral()
    }

    pub fn validate(self) -> bool {
        self.brightness.is_finite()
            && (0.0..=2.0).contains(&self.brightness)
            && self.contrast.is_finite()
            && (0.0..=2.0).contains(&self.contrast)
            && self.gamma.is_finite()
            && (0.2..=5.0).contains(&self.gamma)
    }

    /// Precomputes the channel response used by CPU uploads. Applying the
    /// same table to RGB keeps stills, video and test patterns consistent.
    pub fn channel_lut(self) -> [u8; 256] {
        std::array::from_fn(|index| {
            let srgb = index as f32 / 255.0;
            let linear = srgb_to_linear(srgb) * self.brightness;
            let contrasted = (linear - 0.5) * self.contrast + 0.5;
            let corrected = contrasted.max(0.0).powf(1.0 / self.gamma);
            (linear_to_srgb(corrected).clamp(0.0, 1.0) * 255.0).round() as u8
        })
    }
}

impl Default for ColorCorrection {
    fn default() -> Self {
        Self::neutral()
    }
}

const fn one() -> f32 {
    1.0
}

pub fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_curve_is_an_identity_lookup() {
        let lut = ColorCorrection::neutral().channel_lut();
        for (index, value) in lut.into_iter().enumerate() {
            assert!((i16::from(value) - index as i16).abs() <= 1);
        }
    }

    #[test]
    fn brightness_raises_the_midtones() {
        let mut color = ColorCorrection::neutral();
        color.brightness = 1.2;
        assert!(color.channel_lut()[128] > 128);
    }
}
