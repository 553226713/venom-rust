use super::MediaEnd;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CueEffects {
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub crossfade_frames: u64,
    pub media_end: MediaEnd,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loop_in_frame: Option<u64>,
}

impl CueEffects {
    pub(crate) fn is_default(effects: &Self) -> bool {
        *effects == Self::default()
    }

    pub(crate) fn gain(self, offset: u64, length: u64, incoming: bool, outgoing: bool) -> f32 {
        let fade_in = if incoming { 0 } else { self.fade_in_frames };
        let fade_out = if outgoing { 0 } else { self.fade_out_frames };
        let total = u128::from(fade_in) + u128::from(fade_out);
        let scale = if total > u128::from(length) {
            length as f64 / total as f64
        } else {
            1.0
        };
        let gain = |frames: u64, position: u64| {
            if frames == 0 {
                1.0
            } else {
                (position as f64 / (frames as f64 * scale)).min(1.0) as f32
            }
        };
        let offset = offset.min(length - 1);
        gain(fade_in, offset).min(gain(fade_out, length - 1 - offset))
    }
}
