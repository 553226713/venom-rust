use std::collections::BTreeSet;

use venom::model::AssetCategory;

/// Type, tag and health filters applied to the media grid.
///
/// Categories and tags are populated from the project itself. Adding a new
/// asset type or a new tag must not require changing this type or the chip row.
#[derive(Debug, Clone, Default)]
pub struct MediaFilter {
    pub categories: BTreeSet<AssetCategory>,
    pub tags: BTreeSet<String>,
    pub status: MediaStatusFilter,
}

impl MediaFilter {
    pub fn clear(&mut self) {
        self.categories.clear();
        self.tags.clear();
        self.status = MediaStatusFilter::All;
    }

    pub fn is_active(&self) -> bool {
        !self.categories.is_empty()
            || !self.tags.is_empty()
            || self.status != MediaStatusFilter::All
    }
}

/// System-computed media health. Unlike content categories, these states are
/// fixed by the asset manager and are not derived from uploaded file types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaStatusFilter {
    #[default]
    All,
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
