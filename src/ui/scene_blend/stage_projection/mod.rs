mod callback;
mod layer;
mod mask_texture;
mod pattern_texture;
mod pipeline;
mod slot;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use eframe::{
    egui::{self, Rect, pos2, vec2},
    egui_wgpu,
};
use venom::{model::StageOutput, producer::PreviewFrame};

use crate::{
    layer_geometry::LayerGeometry,
    scene_blend::{BlendImage, FORMAT_ID},
    scene_geometry::fitted_rect,
};

use callback::{CompositeSlot, ProjectionCallback, ProjectorDraw};
use layer::{ContentLayer, ProjectorLayer};
use slot::ProjectionSlot;

pub(crate) use layer::ProjectorTexture;

#[derive(Default)]
pub(crate) struct StageProjectionRenderer {
    slots: HashMap<String, Arc<Mutex<ProjectionSlot>>>,
    composite: Arc<Mutex<CompositeSlot>>,
}

impl StageProjectionRenderer {
    /// Paints each enabled projector's final output over the rendered stage.
    /// The caller must have prepared projection maps for every listed output.
    pub(crate) fn draw(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        frames: &[PreviewFrame<'_>],
        outputs: &[(StageOutput, ProjectorTexture)],
        world: egui_wgpu::wgpu::TextureView,
        stage_pixels: [usize; 2],
    ) -> bool {
        let visible = rect.intersect(painter.clip_rect());
        if !visible.is_positive() || outputs.is_empty() {
            return false;
        }
        self.slots
            .retain(|id, _| outputs.iter().any(|(output, _)| output.id == *id));
        let scene = [
            (visible.left() - rect.left()) / rect.width(),
            (visible.top() - rect.top()) / rect.height(),
            visible.width() / rect.width(),
            visible.height() / rect.height(),
        ];
        let Some(format) = painter
            .ctx()
            .data(|data| data.get_temp(egui::Id::unique(FORMAT_ID)))
        else {
            return false;
        };
        let mut draws = Vec::new();
        for (output, textures) in outputs {
            let mut layers = Vec::new();
            let canvas = Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(output.width.get() as f32, output.height.get() as f32),
            );
            let mut index = 0;
            while index < frames.len() && layers.len() < 4 {
                let frame = &frames[index];
                if frame.blend_outgoing && index + 1 < frames.len() && layers.len() + 2 <= 4 {
                    if let Some(layer) = layer_for(frame, canvas, &output.id, true) {
                        layers.push(layer);
                    }
                    if let Some(layer) = layer_for(&frames[index + 1], canvas, &output.id, true) {
                        layers.push(layer);
                    }
                    index += 2;
                } else {
                    if let Some(layer) = layer_for(frame, canvas, &output.id, false) {
                        layers.push(layer);
                    }
                    index += 1;
                }
            }
            if layers.is_empty() && output.test_pattern.is_none() {
                continue;
            }
            let projector = output.projector.as_ref();
            let Some(projector) = projector else {
                continue;
            };
            let aspect = output.width.get() as f32 / output.height.get() as f32;
            let layer = ProjectorLayer {
                matrix: projector.matrix(aspect).to_cols_array(),
                layers,
                masks: output.masks.clone(),
                test_pattern: output.test_pattern,
                color: output.color,
                edge_widths: output.edge_blend.widths(),
                edge_gammas: output.edge_blend.gammas(),
                black: output.black_level.channels(),
                feather: output.black_level.feather,
                reduction: output.black_level.overlap_reduction,
                pixels: [output.width.get() as usize, output.height.get() as usize],
            };
            let slot = self.slots.entry(output.id.clone()).or_default().clone();
            draws.push(ProjectorDraw {
                layer,
                warp: textures.warp.clone(),
                weight: textures.weight.clone(),
                slot,
            });
        }
        if draws.is_empty() {
            return false;
        }
        let viewport = [world.texture().width(), world.texture().height()];
        painter.add(egui_wgpu::Callback::new_paint_callback(
            visible,
            ProjectionCallback {
                draws,
                world,
                scene,
                stage_pixels,
                viewport,
                format,
                composite: self.composite.clone(),
            },
        ));
        true
    }
}

fn normalize_rect(rect: Rect, canvas: Rect) -> [f32; 4] {
    [
        (rect.left() - canvas.left()) / canvas.width(),
        (rect.top() - canvas.top()) / canvas.height(),
        rect.width() / canvas.width(),
        rect.height() / canvas.height(),
    ]
}

fn layer_for(
    frame: &PreviewFrame<'_>,
    canvas: Rect,
    output: &str,
    add: bool,
) -> Option<ContentLayer> {
    if frame.output.is_some_and(|target| target.id != output) {
        return None;
    }
    let geometry = LayerGeometry::new(canvas, 1.0, None, frame.placement);
    let image = blend_image(&frame.content);
    let area = if let BlendImage::Media(_) = &image {
        fitted_rect(
            geometry.area,
            vec2(image.size()[0] as f32, image.size()[1] as f32),
            geometry.fit,
        )
    } else {
        geometry.area
    };
    Some(ContentLayer {
        image,
        rect: normalize_rect(area, canvas),
        clip: normalize_rect(geometry.clip, canvas),
        weight: frame.gain * geometry.opacity,
        add,
        surface: frame.surface.cloned(),
    })
}

fn blend_image(content: &venom::producer::PreviewContent) -> BlendImage {
    match content {
        venom::producer::PreviewContent::Pattern => BlendImage::Pattern,
        venom::producer::PreviewContent::Media(frame) => BlendImage::Media(frame.clone()),
        _ => BlendImage::Transparent,
    }
}
