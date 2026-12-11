use venom::localization::tr;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsCategory {
    #[default]
    General,
    StageCanvas,
}

impl SettingsCategory {
    pub const ALL: [Self; 2] = [Self::General, Self::StageCanvas];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => tr("General"),
            Self::StageCanvas => tr("Stage canvas"),
        }
    }
}
