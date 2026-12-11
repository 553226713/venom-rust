use venom::localization::tr;
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Target {
    Windowed,
    Fullscreen(String),
}

impl Target {
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Windowed => tr("Virtual screen"),
            Self::Fullscreen(monitor) => monitor,
        }
    }
}
