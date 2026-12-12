use std::path::PathBuf;

/// User-facing state for the active background media import.
#[derive(Debug, Clone, Default)]
pub struct MediaImportProgress {
    pub current: usize,
    pub total: usize,
    pub source: Option<PathBuf>,
    pub copied_bytes: u64,
    pub total_bytes: u64,
}

impl MediaImportProgress {
    pub fn fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.copied_bytes as f64 / self.total_bytes as f64) as f32
        }
    }
}
