use std::sync::{Arc, Weak};

use eframe::egui::{self, Color32, Rect, TextureHandle, TextureOptions, pos2, vec2};
use venom::{media::VideoFrame, model::PlacementFit};

use crate::scene_geometry::fitted_rect;

#[derive(Default)]
pub struct FrameTexture {
    source: Weak<VideoFrame>,
    texture: Option<TextureHandle>,
}

impl FrameTexture {
    pub fn draw_fitted(
        &mut self,
        painter: &egui::Painter,
        area: Rect,
        frame: &Arc<VideoFrame>,
        gain: f32,
        fit: PlacementFit,
    ) {
        let source = Arc::downgrade(frame);
        if !self.source.ptr_eq(&source) {
            let image = egui::ColorImage::from_rgba_unmultiplied(frame.size(), frame.rgba());
            if let Some(texture) = &mut self.texture {
                texture.set(image, TextureOptions::LINEAR);
            } else {
                self.texture = Some(painter.ctx().load_texture(
                    "video-frame",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
            self.source = source;
        }

        let texture = self.texture.as_ref().unwrap();
        let image = fitted_rect(area, texture.resolution_vec2(), fit);
        let painter = painter.with_clip_rect(area);
        painter.image(
            texture.id(),
            image,
            Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)),
            Color32::WHITE.gamma_multiply(gain),
        );
    }
}
