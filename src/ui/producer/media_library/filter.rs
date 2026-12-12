/// Type and health filters applied to the media grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaFilter {
    #[default]
    All,
    Video,
    Image,
    Issues,
    Unused,
}

/// Stable ordering choices for library entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaSort {
    #[default]
    Name,
    Size,
    Duration,
}

/// Folder scope shown by the media library.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FolderFilter {
    #[default]
    All,
    Uncategorized,
    Folder(String),
}
