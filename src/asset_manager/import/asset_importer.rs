use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::{
    asset_manager::ProjectAssetStore,
    model::{Project, ProjectAsset},
};

use super::{ImportEvent, ImportOutcome, ImportResult};

/// Imports source files into a project's immutable content store.
pub struct AssetImporter {
    store: ProjectAssetStore,
    known: BTreeMap<String, String>,
}

impl AssetImporter {
    pub fn new(project_path: &Path, project: &Project) -> io::Result<Self> {
        Ok(Self {
            store: ProjectAssetStore::new(project_path)?,
            known: project
                .assets
                .iter()
                .filter_map(|asset| {
                    asset
                        .content
                        .content_id()
                        .map(|id| (id.to_owned(), asset.id.clone()))
                })
                .collect(),
        })
    }

    pub fn import(
        mut self,
        sources: Vec<PathBuf>,
        cancel: &AtomicBool,
        emit: &mut dyn FnMut(ImportEvent),
    ) -> Vec<ImportResult> {
        let total = sources.len();
        let mut results = Vec::with_capacity(total);
        for (index, source) in sources.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                let result = ImportResult {
                    source,
                    outcome: ImportOutcome::Cancelled,
                };
                emit(ImportEvent::Finished {
                    index,
                    result: result.clone(),
                });
                results.push(result);
                break;
            }
            emit(ImportEvent::Started {
                index,
                total,
                source: source.clone(),
            });
            let outcome = self.import_one(index, &source, cancel, emit);
            let result = ImportResult { source, outcome };
            emit(ImportEvent::Finished {
                index,
                result: result.clone(),
            });
            let cancelled = matches!(&result.outcome, ImportOutcome::Cancelled);
            results.push(result);
            if cancelled {
                break;
            }
        }
        emit(ImportEvent::Completed);
        results
    }

    fn import_one(
        &mut self,
        index: usize,
        source: &Path,
        cancel: &AtomicBool,
        emit: &mut dyn FnMut(ImportEvent),
    ) -> ImportOutcome {
        let stored = self.store.ingest(source, cancel, &mut |copied, total| {
            emit(ImportEvent::Progress {
                index,
                copied,
                total,
            });
        });
        let stored = match stored {
            Ok(stored) => stored,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                return ImportOutcome::Cancelled;
            }
            Err(error) => {
                return ImportOutcome::Failed {
                    error: error.to_string(),
                };
            }
        };
        let content_id = stored
            .content
            .content_id()
            .expect("stored media has content")
            .to_owned();
        if let Some(asset_id) = self.known.get(&content_id) {
            return ImportOutcome::Duplicate {
                asset_id: asset_id.clone(),
                content_id,
            };
        }
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| content_id.clone());
        let asset = ProjectAsset {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            source: stored.source,
            content: stored.content,
            managed: true,
            size_bytes: Some(stored.size_bytes),
            metadata: stored.metadata,
            folder_id: None,
            tags: Default::default(),
        };
        self.known.insert(content_id, asset.id.clone());
        ImportOutcome::Imported(Box::new(asset))
    }
}
