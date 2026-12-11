use super::{TrackColor, VisualPlacement};

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrackSettings {
    pub locked: bool,
    pub hidden: bool,
    pub collapsed: bool,
    pub color: Option<TrackColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<VisualPlacement>,
}

impl TrackSettings {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
