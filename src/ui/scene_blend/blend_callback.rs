use std::sync::{Arc, Mutex, OnceLock};

use eframe::{
    egui,
    egui_wgpu::{
        CallbackResources, CallbackTrait, ScreenDescriptor,
        wgpu::{self, util::DeviceExt},
    },
};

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
    pub(super) format: wgpu::TextureFormat,
    pub(super) slot: Arc<Mutex<BlendSlot>>,
    bindings: OnceLock<wgpu::BindGroup>,
}

impl BlendCallback {
    pub(super) fn new(
        images: [BlendImage; 2],
        weights: [f32; 2],
        image_rect: [[f32; 4]; 2],
        clip: [[f32; 4]; 2],
        shapes: ShapeInputs,
        format: wgpu::TextureFormat,
        slot: Arc<Mutex<BlendSlot>>,
    ) -> Self {
        Self {
            shapes,
            images,
            weights,
            image_rect,
            clip,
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
        let params = [
            self.image_rect[0],
            self.image_rect[1],
            [
                self.weights[0],
                self.weights[1],
                if self.format.is_srgb() { 1.0 } else { 0.0 },
                0.0,
            ],
            [pattern(0), pattern(1), 0.0, 0.0],
            self.clip[0],
            self.clip[1],
            *stage,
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
