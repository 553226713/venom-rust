use std::sync::{Arc, Weak};

use eframe::egui::{self, Color32, Rect, TextureHandle, TextureOptions, pos2, vec2};
use venom::{
    media::VideoFrame,
    model::{ColorCorrection, PlacementFit},
};

use crate::scene_geometry::{fitted_rect, warped_texture_mesh};

use crate::output_warp::OutputWarp;

#[derive(Default)]
pub struct FrameTexture {
    source: Weak<VideoFrame>,
    color: ColorCorrection,
    texture: Option<TextureHandle>,
}

impl FrameTexture {
    #[allow(dead_code)]
    pub fn draw_fitted(
        &mut self,
        painter: &egui::Painter,
        area: Rect,
        frame: &Arc<VideoFrame>,
        gain: f32,
        fit: PlacementFit,
    ) {
        self.draw_fitted_warped(
            painter,
            area,
            frame,
            gain,
            fit,
            ColorCorrection::neutral(),
            None,
        );
    }

    /// Draws a fitted frame through the shared four-corner homography. The
    /// mesh subdivides the image so the projective mapping stays smooth while
    /// keeping the original texture and placement fit.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_fitted_warped(
        &mut self,
        painter: &egui::Painter,
        area: Rect,
        frame: &Arc<VideoFrame>,
        gain: f32,
        fit: PlacementFit,
        color: ColorCorrection,
        warp: Option<&OutputWarp>,
    ) {
        let source = Arc::downgrade(frame);
        if !self.source.ptr_eq(&source) || self.color != color {
            let mut pixels = frame.rgba().to_vec();
            if color != ColorCorrection::neutral() {
                apply_color(&mut pixels, color.channel_lut());
            }
            let image = egui::ColorImage::from_rgba_unmultiplied(frame.size(), &pixels);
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
            self.color = color;
        }

        let texture = self.texture.as_ref().unwrap();
        let image = fitted_rect(area, texture.resolution_vec2(), fit);
        let painter = painter.with_clip_rect(area);
        let color = Color32::WHITE.gamma_multiply(gain);
        if let Some(warp) = warp {
            if let Some(mesh) = warped_texture_mesh(texture.id(), image, color, warp) {
                painter.add(mesh);
            } else {
                painter.image(
                    texture.id(),
                    image,
                    Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)),
                    color,
                );
            }
        } else {
            painter.image(
                texture.id(),
                image,
                Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)),
                color,
            );
        }
    }
}

fn apply_color(pixels: &mut [u8], lut: [[u8; 256]; 3]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[0] = lut[0][usize::from(pixel[0])];
        pixel[1] = lut[1][usize::from(pixel[1])];
        pixel[2] = lut[2][usize::from(pixel[2])];
    }
}
