#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimelineMarker {
    pub id: String,
    pub frame: u64,
    pub name: String,
}
