#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaEnd {
    #[default]
    Fit,
    Stop,
    Loop,
    Hold,
}
