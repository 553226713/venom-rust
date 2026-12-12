use std::path::PathBuf;

/// Progress and result notifications emitted while importing media.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportEvent {
    Started {
        index: usize,
        total: usize,
        source: PathBuf,
    },
    Progress {
        index: usize,
        copied: u64,
        total: u64,
    },
    Finished {
        index: usize,
        result: ImportResult,
    },
    Completed,
}

/// The outcome for one requested source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    Imported(Box<crate::model::ProjectAsset>),
    Duplicate {
        asset_id: String,
        content_id: String,
    },
    Failed {
        error: String,
    },
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportResult {
    pub source: PathBuf,
    pub outcome: ImportOutcome,
}
