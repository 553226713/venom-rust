use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};

use eframe::egui;
use venom::{
    asset_manager::{AssetImporter, ImportEvent, ImportResult},
    producer::Document,
};

use super::media_import_progress::MediaImportProgress;

/// Background import worker with cancellation and UI progress.
pub struct MediaImportJob {
    events: Receiver<ImportEvent>,
    cancel: Arc<AtomicBool>,
    results: Vec<ImportResult>,
    progress: MediaImportProgress,
}

impl MediaImportJob {
    pub fn start(
        ctx: &egui::Context,
        document: &Document,
        sources: Vec<PathBuf>,
    ) -> io::Result<Self> {
        let importer = AssetImporter::new(document.path(), document.project())?;
        let (sender, events) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("media-import".into())
            .spawn(move || {
                let mut emit = |event| {
                    let _ = sender.send(event);
                    ctx.request_repaint();
                };
                importer.import(sources, &worker_cancel, &mut emit);
            })?;
        Ok(Self {
            events,
            cancel,
            results: Vec::new(),
            progress: MediaImportProgress::default(),
        })
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn progress(&self) -> &MediaImportProgress {
        &self.progress
    }

    /// Returns the accumulated results once the worker has completed.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<io::Result<Vec<ImportResult>>> {
        loop {
            match self.events.try_recv() {
                Ok(ImportEvent::Started {
                    index,
                    total,
                    source,
                }) => {
                    self.progress.current = index + 1;
                    self.progress.total = total;
                    self.progress.source = Some(source);
                    self.progress.copied_bytes = 0;
                    self.progress.total_bytes = 0;
                }
                Ok(ImportEvent::Progress { copied, total, .. }) => {
                    self.progress.copied_bytes = copied;
                    self.progress.total_bytes = total;
                }
                Ok(ImportEvent::Finished { result, .. }) => self.results.push(result),
                Ok(ImportEvent::Completed) => {
                    return Some(Ok(std::mem::take(&mut self.results)));
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    return None;
                }
                Err(TryRecvError::Disconnected) => {
                    return Some(Err(io::Error::other("Media import worker stopped")));
                }
            }
        }
    }
}
