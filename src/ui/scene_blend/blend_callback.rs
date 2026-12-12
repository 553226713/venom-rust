use std::sync::{Arc, Mutex, OnceLock};

use eframe::{
    egui,
    egui_wgpu::{
        CallbackResources, CallbackTrait, ScreenDescriptor,
        wgpu::{self, util::DeviceExt},
    },
};

use venom::model::ColorCorrection;

use crate::output_warp::OutputWarp;

use super::{BlendImage, blend_pipeline::BlendPipeline, blend_slot::BlendSlot};

type ShapeInputs = (
    [Option<venom::model::ProjectionShape>; 2],
    [f32; 4],
    [usize; 2],
);

pub(super) struct BlendCallback {
    shapes: ShapeInputs,
    pub(super) images: [BlendImage; 2],
    pub(super) weights: [f32; 2],
    image_rect: [[f32; 4]; 2],
    clip: [[f32; 4]; 2],
    warp: Option<(OutputWarp, [f32; 4])>,
    color: ColorCorrection,
    pub(super) format: wgpu::TextureFormat,
    pub(super) slot: Arc<Mutex<BlendSlot>>,
    bindings: OnceLock<wgpu::BindGroup>,
}

impl BlendCallback {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        images: [BlendImage; 2],
        weights: [f32; 2],
        image_rect: [[f32; 4]; 2],
        clip: [[f32; 4]; 2],
        shapes: ShapeInputs,
        warp: Option<(OutputWarp, [f32; 4])>,
        color: ColorCorrection,
        format: wgpu::TextureFormat,
        slot: Arc<Mutex<BlendSlot>>,
    ) -> Self {
        Self {
            shapes,
            images,
            weights,
            image_rect,
            clip,
            warp,
            color,
            format,
            slot,
            bindings: OnceLock::new(),
        }
    }
}

impl CallbackTrait for BlendCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<BlendPipeline>().is_none() {
            resources.insert(BlendPipeline::new(device, self.format));
        }
        let pipeline = resources.get::<BlendPipeline>().unwrap();
        let mut slot = self.slot.lock().unwrap();
        let views = slot.views(device, queue, &self.images);
        let warp_view = slot.warp_view(device, queue, self.warp.as_ref().map(|(warp, _)| warp));
        let (shapes, stage, pixels) = &self.shapes;
        let masks: [_; 2] = std::array::from_fn(|index| {
            slot.masks[index].view(device, queue, shapes[index].as_ref(), *pixels)
        });
        let pattern = |index: usize| {
            if matches!(self.images[index], BlendImage::Pattern) {
                1.0
            } else {
                0.0
            }
        };
        let (warp, rect, enabled) = self
            .warp
            .as_ref()
            .map_or(([0.0; 9], [0.0, 0.0, 1.0, 1.0], 0.0), |(_, rect)| {
                ([0.0; 9], *rect, 1.0)
            });
        let params = [
            self.image_rect[0],
            self.image_rect[1],
            [
                self.weights[0],
                self.weights[1],
                if self.format.is_srgb() { 1.0 } else { 0.0 },
                0.0,
            ],
            [pattern(0), pattern(1), enabled, 0.0],
            self.clip[0],
            self.clip[1],
            *stage,
            [warp[0], warp[1], warp[2], 0.0],
            [warp[3], warp[4], warp[5], 0.0],
            [warp[6], warp[7], warp[8], 0.0],
            rect,
            [
                self.color.brightness,
                self.color.contrast,
                self.color.gamma,
                if self.color == ColorCorrection::neutral() {
                    0.0
                } else {
                    1.0
                },
            ],
        ];
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene crossfade parameters"),
            contents: &params
                .as_flattened()
                .iter()
                .flat_map(|value| value.to_ne_bytes())
                .collect::<Vec<_>>(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let _ = self
            .bindings
            .set(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene crossfade sources"),
                layout: &pipeline.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&pipeline.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&masks[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&masks[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::TextureView(&warp_view),
                    },
                ],
            }));
        Vec::new()
    }

    fn paint(
        &self,
        _: egui::epaint::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(bindings) = self.bindings.get() {
            pass.set_pipeline(&resources.get::<BlendPipeline>().unwrap().pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
