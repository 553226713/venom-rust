use std::path::{Path, PathBuf};

/// One immutable publication of the editable project.
///
/// A publication stores the show, its asset manifest and the reference list
/// only. Media files remain in the project's content store and are never
/// copied or hard-linked into the publication directory.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Publication {
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub created_at: u64,
    pub project_id: String,
    pub manifest_digest: String,
    pub package_digest: String,
    pub asset_count: usize,
    /// Bytes actually stored by this version (show, manifest and metadata).
    pub package_size_bytes: u64,
    /// Bytes of the referenced media. These files are not copied into the
    /// publication and are shared with the project content store.
    pub media_size_bytes: u64,
}

impl Publication {
    pub fn directory(&self, publish_root: &Path) -> PathBuf {
        publish_root.join(format!("revisions/{:06}", self.revision))
    }

    pub fn show_path(&self, publish_root: &Path) -> PathBuf {
        self.directory(publish_root).join("show.json")
    }

    pub fn manifest_path(&self, publish_root: &Path) -> PathBuf {
        self.directory(publish_root).join("manifest.json")
    }

    pub fn publication_path(&self, publish_root: &Path) -> PathBuf {
        self.directory(publish_root).join("publication.json")
    }

    pub fn is_labeled(&self) -> bool {
        self.label
            .as_deref()
            .is_some_and(|label| !label.trim().is_empty())
    }
}
