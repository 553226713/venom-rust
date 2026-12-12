/// A flat, project-scoped organisation bin for media-library entries.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetFolder {
    pub id: String,
    pub name: String,
}
