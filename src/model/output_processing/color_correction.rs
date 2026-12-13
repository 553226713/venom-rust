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
    #[serde(default = "daylight", skip_serializing_if = "is_daylight")]
    pub temperature: u16,
    #[serde(default, skip_serializing_if = "no_tint")]
    pub tint: f32,
    #[serde(default = "unity", skip_serializing_if = "unity_gain")]
    pub gains: [f32; 3],
}

impl ColorCorrection {
    pub const fn neutral() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            gamma: 1.0,
            temperature: daylight(),
            tint: 0.0,
            gains: unity(),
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
            && (2000..=12000).contains(&self.temperature)
            && (-1.0..=1.0).contains(&self.tint)
            && self.gains.iter().all(|v| (0.0..=2.0).contains(v))
    }

    /// Approximate relative black-body radiance at three representative
    /// wavelengths. Normalize against 6500 K and retain clipping headroom.
    /// Positive tint shifts green towards magenta.
    pub fn rgb_multiplier(self) -> [f32; 3] {
        let mut balance = [610.0_f32, 550.0, 460.0].map(|nm| {
            let k = 14_387_769.0 / nm;
            (k / f32::from(daylight())).exp_m1() / (k / f32::from(self.temperature)).exp_m1()
        });
        balance[1] *= 2.0_f32.powf(-self.tint);
        let peak = balance.into_iter().fold(0.0_f32, f32::max);
        std::array::from_fn(|i| balance[i] / peak * self.gains[i])
    }

    pub fn channel_lut(self) -> [[u8; 256]; 3] {
        self.rgb_multiplier().map(|gain| {
            std::array::from_fn(|index| {
                let srgb = index as f32 / 255.0;
                let linear = srgb_to_linear(srgb) * self.brightness;
                let contrasted = (linear - 0.5) * self.contrast + 0.5;
                let corrected = contrasted.max(0.0).powf(1.0 / self.gamma) * gain;
                (linear_to_srgb(corrected).clamp(0.0, 1.0) * 255.0).round() as u8
            })
        })
    }
}

const fn daylight() -> u16 {
    6500
}
const fn unity() -> [f32; 3] {
    [1.0; 3]
}
fn is_daylight(v: &u16) -> bool {
    *v == daylight()
}
fn no_tint(v: &f32) -> bool {
    *v == 0.0
}
fn unity_gain(v: &[f32; 3]) -> bool {
    *v == unity()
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
        for (index, value) in lut.into_iter().flatten().enumerate() {
            assert!((i16::from(value) - (index % 256) as i16).abs() <= 1);
        }
    }

    #[test]
    fn brightness_raises_the_midtones() {
        let mut color = ColorCorrection::neutral();
        color.brightness = 1.2;
        assert!(color.channel_lut()[0][128] > 128);
    }

    #[test]
    fn balance_and_gains_are_independent_and_finite() {
        let mut c: ColorCorrection = serde_json::from_str(r#"{"brightness":1.0}"#).unwrap();
        assert_eq!(c, ColorCorrection::neutral());
        for k in [2000, 3200, 6500, 9000, 12000] {
            c.temperature = k;
            let [r, g, b] = c.rgb_multiplier();
            assert!([r, g, b].iter().all(|v| (0.0..=1.0).contains(v)));
            assert_eq!(r.total_cmp(&b), 6500u16.cmp(&k));
        }
        c.temperature = 6500;
        c.tint = 1.0;
        assert_eq!(c.rgb_multiplier(), [1.0, 0.5, 1.0]);
        c.gains = [0.0, 2.0, 1.0];
        assert_eq!(c.channel_lut().map(|row| row[128]), [0, 128, 128]);
        c.gains[1] = f32::NAN;
        assert!(!c.validate());
        c.gains = [1.0; 3];
        c.temperature = 0;
        assert!(!c.validate());
        c.temperature = 6500;
        c.tint = -1.1;
        assert!(!c.validate());
    }
}
