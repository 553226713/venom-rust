use venom::localization::tr;
pub enum PickerKind {
    NewProject,
    ExportPreset(String),
    ImportPreset,
    OpenProject,
    Import,
    ImportModel,
    Relink(String),
    Replace(String),
}

impl PickerKind {
    pub fn title(&self) -> &str {
        match self {
            Self::ExportPreset(_) => tr("Export calibration preset"),
            Self::ImportPreset => tr("Import calibration preset"),
            Self::NewProject => tr("New project folder"),
            Self::OpenProject => tr("Open project"),
            Self::ImportModel => tr("Import 3D model"),
            Self::Import => tr("Import media"),
            Self::Relink(_) => tr("Locate media"),
            Self::Replace(_) => tr("Replace media"),
        }
    }
}
