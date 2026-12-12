use std::path::Path;

/// The container formats accepted by the current native video decoder.
#[derive(
    serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, Default,
)]
#[serde(rename_all = "kebab-case")]
pub enum VideoFormat {
    #[default]
    Mp4,
    Mov,
}

impl VideoFormat {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::Mov => "MOV",
        }
    }

    /// Uses the container brand when FFmpeg exposes it and falls back to the
    /// source extension for older files without a major-brand entry.
    pub fn detect(major_brand: Option<&str>, source: &Path) -> Self {
        if major_brand.is_some_and(|brand| brand.trim() == "qt") {
            return Self::Mov;
        }
        match source
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("mov") => Self::Mov,
            _ => Self::Mp4,
        }
    }
}
