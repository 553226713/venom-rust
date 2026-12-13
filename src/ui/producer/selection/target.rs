#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionTarget {
    Project,
    Stage,
    Output(String),
    Surface(String),
    Mask {
        output: String,
        id: String,
    },
    SceneObject(String),
    Track(String),
    Cue(String),
    Asset(String),
    #[allow(dead_code)]
    AssetFolder(String),
    Marker(String),
    Section(String),
}

impl SelectionTarget {
    #[allow(dead_code)]
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Project | Self::Stage => None,
            Self::Output(id)
            | Self::Surface(id)
            | Self::Mask { id, .. }
            | Self::SceneObject(id)
            | Self::Track(id)
            | Self::Cue(id)
            | Self::Asset(id)
            | Self::AssetFolder(id)
            | Self::Marker(id)
            | Self::Section(id) => Some(id),
        }
    }

    pub fn is_cue(&self) -> bool {
        matches!(self, Self::Cue(_))
    }

    pub fn is_asset(&self) -> bool {
        matches!(self, Self::Asset(_))
    }
}
