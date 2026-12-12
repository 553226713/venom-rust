use venom::localization::tr;
pub enum PickerKind {
    NewProject,
    OpenProject,
    Import,
    Relink(String),
    Replace(String),
}

impl PickerKind {
    pub fn title(&self) -> &str {
        match self {
            Self::NewProject => tr("New project folder"),
            Self::OpenProject => tr("Open project"),
            Self::Import => tr("Import media"),
            Self::Relink(_) => tr("Locate media"),
            Self::Replace(_) => tr("Replace media"),
        }
    }
}
