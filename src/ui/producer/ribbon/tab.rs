use venom::localization::tr;
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum RibbonTab {
    #[default]
    Project,
    Edit,
    Playback,
    Stage,
    View,
}

impl RibbonTab {
    pub(super) const ALL: [Self; 5] = [
        Self::Project,
        Self::Edit,
        Self::Playback,
        Self::Stage,
        Self::View,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Project => tr("Project"),
            Self::Edit => tr("Edit"),
            Self::Stage => tr("Stage"),
            Self::Playback => tr("Playback"),
            Self::View => tr("View"),
        }
    }
}
