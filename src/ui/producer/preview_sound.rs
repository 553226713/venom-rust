use std::{
    io,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};
use venom::localization::tr;

use eframe::egui;
use venom::{
    model::AssetRef,
    producer::{Document, PreviewAudio, PreviewTransport},
};

use crate::audio_device::AudioDevice;

#[derive(Default)]
pub struct PreviewSound {
    enabled: bool,
    output: Option<(cpal::Stream, PreviewAudio)>,
    loading: Option<Receiver<io::Result<PreviewAudio>>>,
    device: Option<AudioDevice>,
    sources: Vec<(AssetRef, PathBuf)>,
    error: Option<String>,
}

impl PreviewSound {
    pub fn button(&mut self, ui: &mut egui::Ui) {
        let label = if self.enabled {
            tr("Audio on")
        } else {
            tr("Audio off")
        };
        if ui
            .toggle_value(&mut self.enabled, label)
            .on_hover_text(tr("Play the programme audio in the stage preview"))
            .changed()
        {
            self.output = None;
            self.loading = None;
            self.device = None;
            self.sources.clear();
            self.error = None;
        }
        if self.loading.is_some() {
            ui.spinner().on_hover_text(tr("Preparing preview audio"));
        }
        if let Some(error) = &self.error {
            ui.colored_label(super::theme::ERROR, tr("Audio unavailable"))
                .on_hover_text(error);
        }
    }

    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        document: Option<&Document>,
        clock: &PreviewTransport,
        solo: Option<&str>,
    ) {
        if !self.enabled {
            return;
        }
        let sources = document.map(PreviewAudio::sources).unwrap_or_default();
        if sources != self.sources {
            self.loading = None;
            self.output = None;
            self.device = None;
            self.error = None;
            self.sources = sources;
            if let Some(document) = document
                && !self.sources.is_empty()
                && let Err(error) = self.prepare(document.clone())
            {
                self.error = Some(error.to_string());
            }
        }
        if let Some(job) = &self.loading {
            match job.try_recv() {
                Ok(result) => {
                    self.loading = None;
                    if let Some(device) = self.device.take() {
                        match result.and_then(|audio| {
                            device.start(audio.clone()).map(|stream| (stream, audio))
                        }) {
                            Ok(output) => self.output = Some(output),
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(40)),
                Err(TryRecvError::Disconnected) => {
                    self.loading = None;
                    self.device = None;
                    self.error = Some(tr("Preview audio preparation was interrupted").into());
                }
            }
        }
        if let Some((_, audio)) = &self.output
            && let Some(document) = document
        {
            audio.sync(document.project(), clock, solo);
        }
    }

    fn prepare(&mut self, document: Document) -> io::Result<()> {
        let device = AudioDevice::open()?;
        let rate = device.rate();
        let (send, receive) = mpsc::channel();
        thread::Builder::new()
            .name("preview-audio".into())
            .spawn(move || {
                let _ = send.send(PreviewAudio::load(&document, rate));
            })?;
        self.device = Some(device);
        self.loading = Some(receive);
        Ok(())
    }
}
