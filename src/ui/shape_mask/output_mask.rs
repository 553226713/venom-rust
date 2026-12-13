use eframe::egui::{self, Color32, Rect, pos2};
use venom::model::ProjectionShape;

use super::{rasterize, resolution};

#[derive(Default)]
pub struct OutputMask {
    cached: Vec<ProjectionShape>,
    pixels: [usize; 2],
    size: [usize; 2],
    texture: Option<egui::TextureHandle>,
}

impl OutputMask {
    pub fn draw(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        masks: &[ProjectionShape],
        pixels: [usize; 2],
    ) {
        self.draw_at(painter, rect, masks, pixels, resolution(pixels, 2048));
    }

    pub fn draw_at(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        masks: &[ProjectionShape],
        pixels: [usize; 2],
        size: [usize; 2],
    ) {
        let masks: Vec<_> = masks
            .iter()
            .filter(|shape| shape.visible)
            .cloned()
            .collect();
        if masks.is_empty() {
            self.texture = None;
            self.cached.clear();
            return;
        }
        if self.texture.is_none()
            || self.pixels != pixels
            || self.size != size
            || self.cached != masks
        {
            let area = size[0] * size[1];
            let has_keep = masks.iter().any(|shape| shape.keep_inside);
            let mut keep = vec![if has_keep { 0 } else { 255 }; area];
            let mut block = vec![0; area];
            for shape in &masks {
                let layer = rasterize(shape, size, [ProjectionShape::OUTPUT_UNITS; 2], pixels);
                let target = if shape.keep_inside {
                    &mut keep
                } else {
                    &mut block
                };
                for (value, alpha) in target.iter_mut().zip(layer) {
                    *value = alpha.max(*value);
                }
            }
            let image = egui::ColorImage::new(
                size,
                keep.into_iter()
                    .zip(block)
                    .map(|(keep, block)| {
                        let visible = (u16::from(keep) * (255 - u16::from(block)) + 127) / 255;
                        Color32::from_black_alpha(255 - visible as u8)
                    })
                    .collect(),
            );
            if let Some(texture) = &mut self.texture {
                texture.set(image, egui::TextureOptions::LINEAR);
            } else {
                self.texture = Some(painter.ctx().load_texture(
                    "output outline mask",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            self.cached = masks;
            self.pixels = pixels;
            self.size = size;
        }
        if let Some(texture) = &self.texture {
            painter.image(
                texture.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}
