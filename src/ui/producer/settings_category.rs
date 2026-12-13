use venom::localization::tr;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsCategory {
    #[default]
    General,
    StageCanvas,
    Startup,
    Devices,
    Schedule,
}

impl SettingsCategory {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::StageCanvas,
        Self::Startup,
        Self::Devices,
        Self::Schedule,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => tr("General"),
            Self::StageCanvas => tr("Stage canvas"),
            Self::Devices => tr("Devices"),
            Self::Schedule => tr("Schedule"),
            Self::Startup => tr("Startup and operation"),
        }
    }
}
