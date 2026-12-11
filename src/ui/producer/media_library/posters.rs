use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use venom::{media::thumbnail, model::ProjectAsset};

const MAX_POSTERS: usize = 128;

type PosterResult = (String, PathBuf, Option<ColorImage>);

#[derive(Default)]
pub(super) struct Posters {
    textures: HashMap<String, (PathBuf, Option<TextureHandle>)>,
    loading: Option<Receiver<PosterResult>>,
}

impl Posters {
    pub fn collect(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.loading else {
            return;
        };
        match worker.try_recv() {
            Ok((id, path, image)) => {
                if self.textures.len() >= MAX_POSTERS {
                    self.textures.clear();
                }
                let texture = image.map(|image| {
                    ctx.load_texture(format!("media-library-{id}"), image, TextureOptions::LINEAR)
                });
                self.textures.insert(id, (path, texture));
                self.loading = None;
            }
            Err(TryRecvError::Disconnected) => self.loading = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        asset: &ProjectAsset,
        path: &Path,
    ) -> Option<&TextureHandle> {
        if self
            .textures
            .get(&asset.id)
            .is_some_and(|(source, _)| source == path)
        {
            return self
                .textures
                .get(&asset.id)
                .and_then(|(_, texture)| texture.as_ref());
        }
        if self.loading.is_none() {
            let (send, receive) = mpsc::channel();
            let ctx = ctx.clone();
            let path = path.to_owned();
            let id = asset.id.clone();
            let content = asset.content.clone();
            if thread::Builder::new()
                .name("media-poster".into())
                .spawn(move || {
                    let image = thumbnail(&path, &content).ok().map(|image| {
                        ColorImage::from_rgba_unmultiplied(
                            [image.width() as usize, image.height() as usize],
                            image.as_raw(),
                        )
                    });
                    let _ = send.send((id, path, image));
                    ctx.request_repaint();
                })
                .is_ok()
            {
                self.loading = Some(receive);
            }
        }
        None
    }
}
