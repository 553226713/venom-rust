#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackColor {
    Blue,
    Teal,
    Green,
    Amber,
    Rose,
    Violet,
}
