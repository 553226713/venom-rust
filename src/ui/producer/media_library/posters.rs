use std::{
    collections::HashMap,
    fs,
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
        poster_path: Option<&Path>,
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
            let poster_path = poster_path.map(Path::to_owned);
            if thread::Builder::new()
                .name("media-poster".into())
                .spawn(move || {
                    let image =
                        load_or_create(&path, &content, poster_path.as_deref()).map(|image| {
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

fn load_or_create(
    media_path: &Path,
    content: &venom::model::AssetRef,
    poster_path: Option<&Path>,
) -> Option<image::RgbaImage> {
    if let Some(poster_path) = poster_path
        && let Ok(image) = image::ImageReader::open(poster_path)
            .and_then(|reader| reader.decode().map_err(std::io::Error::other))
    {
        return Some(image.into_rgba8());
    }
    let image = thumbnail(media_path, content).ok()?;
    if let Some(poster_path) = poster_path
        && let Some(parent) = poster_path.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let temporary = poster_path.with_extension(format!("{}.tmp.png", uuid::Uuid::new_v4()));
        if image.save(&temporary).is_ok() {
            let _ = fs::rename(&temporary, poster_path);
        } else {
            let _ = fs::remove_file(&temporary);
        }
    }
    Some(image)
}
