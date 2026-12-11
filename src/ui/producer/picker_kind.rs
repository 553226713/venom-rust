use venom::localization::tr;
pub enum PickerKind {
    NewProject,
    OpenProject,
    Import,
    Relink(String),
}

impl PickerKind {
    pub fn title(&self) -> &str {
        match self {
            Self::NewProject => tr("New project"),
            Self::OpenProject => tr("Open project"),
            Self::Import => tr("Import media"),
            Self::Relink(_) => tr("Locate media"),
        }
    }
}
