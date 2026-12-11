mod blend_callback;
mod blend_image;
mod blend_pipeline;
mod blend_slot;
mod shape_texture;

use std::sync::{Arc, Mutex};

use eframe::{
    egui,
    egui_wgpu::{Callback, wgpu},
};

use crate::{layer_geometry::LayerGeometry, scene_geometry::fitted_rect};

use blend_callback::BlendCallback;
pub use blend_image::BlendImage;
use blend_slot::BlendSlot;

const FORMAT_ID: &str = "scene-blend-format";

pub fn install(context: &eframe::CreationContext<'_>) {
    if let Some(render) = &context.wgpu_render_state {
        context
            .egui_ctx
            .data_mut(|data| data.insert_temp(egui::Id::unique(FORMAT_ID), render.target_format));
    }
}

#[derive(Default)]
pub struct SceneBlend {
    slots: Vec<Arc<Mutex<BlendSlot>>>,
}

impl SceneBlend {
    pub fn trim(&mut self, layer_count: usize) {
        self.slots.truncate(layer_count);
    }

    pub fn draw(
        &mut self,
        painter: &egui::Painter,
        geometry: [LayerGeometry; 2],
        index: usize,
        images: [BlendImage; 2],
        weights: [f32; 2],
        masks: (
            [Option<&venom::model::ProjectionShape>; 2],
            egui::Rect,
            [usize; 2],
        ),
    ) {
        let visible = geometry[0]
            .bounds()
            .union(geometry[1].bounds())
            .intersect(painter.clip_rect());
        if !visible.is_positive() {
            return;
        }
        let normalize = |rect: egui::Rect| {
            let origin = (rect.min - visible.min) / visible.size();
            let size = rect.size() / visible.size();
            [origin.x, origin.y, size.x, size.y]
        };
        let image_rect = std::array::from_fn(|index| {
            let area = geometry[index].area;
            let rect = if let BlendImage::Media(_) = &images[index] {
                let [width, height] = images[index].size();
                fitted_rect(
                    area,
                    egui::vec2(width as f32, height as f32),
                    geometry[index].fit,
                )
            } else {
                area
            };
            normalize(rect)
        });
        let clip = geometry.map(|part| normalize(part.bounds()));
        let weights = std::array::from_fn(|index| weights[index] * geometry[index].opacity);
        let format: Option<wgpu::TextureFormat> = painter
            .ctx()
            .data(|data| data.get_temp(egui::Id::unique(FORMAT_ID)));
        if let Some(format) = format {
            if index >= self.slots.len() {
                self.slots.resize_with(index + 1, Default::default);
            }
            painter.add(Callback::new_paint_callback(
                visible,
                BlendCallback::new(
                    images,
                    weights,
                    image_rect,
                    clip,
                    (
                        masks.0.map(|shape| shape.cloned()),
                        normalize(masks.1),
                        masks.2,
                    ),
                    format,
                    self.slots[index].clone(),
                ),
            ));
        }
    }
}
