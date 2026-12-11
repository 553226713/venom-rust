use super::SectionEnd;

/// The section runs to the next section start or the end of the programme.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowSection {
    pub id: String,
    pub name: String,
    pub start_frame: u64,
    #[serde(default)]
    pub end: SectionEnd,
}
