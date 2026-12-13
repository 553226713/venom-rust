use venom::localization::tr;
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum RibbonTab {
    #[default]
    Project,
    Edit,
    Playback,
    View,
}

impl RibbonTab {
    pub(super) const ALL: [Self; 4] = [Self::Project, Self::Edit, Self::Playback, Self::View];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Project => tr("Project"),
            Self::Edit => tr("Edit"),
            Self::Playback => tr("Playback"),
            Self::View => tr("View"),
        }
    }
}
