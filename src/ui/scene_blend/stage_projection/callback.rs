use std::sync::{Arc, Mutex};

use eframe::{
    egui,
    egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu},
};

use super::{
    layer::ProjectorLayer,
    pipeline::{CompositePipeline, ProjectionPipeline},
    slot::ProjectionSlot,
};
use crate::scene_blend::{BlendImage, frame_pool::FramePool};

pub(super) struct ProjectorDraw {
    pub(super) layer: ProjectorLayer,
    pub(super) warp: Option<wgpu::TextureView>,
    pub(super) weight: wgpu::TextureView,
    pub(super) slot: Arc<Mutex<ProjectionSlot>>,
}

#[derive(Default)]
pub(super) struct CompositeSlot {
    texture: Option<wgpu::Texture>,
    view: Option<wgpu::TextureView>,
    uniform: Option<wgpu::Buffer>,
    bindings: Option<wgpu::BindGroup>,
}

pub(super) struct ProjectionCallback {
    pub(super) draws: Vec<ProjectorDraw>,
    pub(super) world: wgpu::TextureView,
    pub(super) scene: [f32; 4],
    pub(super) stage_pixels: [usize; 2],
    pub(super) viewport: [u32; 2],
    pub(super) format: wgpu::TextureFormat,
    pub(super) composite: Arc<Mutex<CompositeSlot>>,
}

impl CallbackTrait for ProjectionCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<ProjectionPipeline>().is_none() {
            resources.insert(ProjectionPipeline::new(
                device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
            ));
        }
        if resources.get::<CompositePipeline>().is_none() {
            resources.insert(CompositePipeline::new(device, self.format));
        }
        if resources.get::<FramePool>().is_none() {
            resources.insert(FramePool::default());
        }
        let frames: Vec<[Arc<wgpu::TextureView>; 4]> = {
            let pool = resources.get_mut::<FramePool>().unwrap();
            self.draws
                .iter()
                .map(|draw| {
                    let transparent = pool.acquire(device, queue, &BlendImage::Transparent);
                    let frames = std::array::from_fn(|index| {
                        draw.layer.layers.get(index).map_or_else(
                            || transparent.clone(),
                            |layer| pool.acquire(device, queue, &layer.image),
                        )
                    });
                    draw.slot.lock().unwrap().frames = Some(frames.clone());
                    frames
                })
                .collect()
        };
        let pipeline = resources.get::<ProjectionPipeline>().unwrap();
        let bindings: Vec<wgpu::BindGroup> = self
            .draws
            .iter()
            .zip(frames)
            .filter_map(|(draw, frames)| {
                prepare_draw(
                    device,
                    queue,
                    pipeline,
                    draw,
                    &frames,
                    &self.world,
                    self.stage_pixels,
                )
            })
            .collect();

        let mut composite = self.composite.lock().unwrap();
        let size = wgpu::Extent3d {
            width: self.viewport[0],
            height: self.viewport[1],
            depth_or_array_layers: 1,
        };
        if composite
            .texture
            .as_ref()
            .is_none_or(|texture| texture.size() != size)
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("projected stage composite"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            composite.view = Some(texture.create_view(&Default::default()));
            composite.texture = Some(texture);
            composite.bindings = None;
        }
        if let Some(view) = &composite.view {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("projected stage outputs"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline.pipeline);
            for bindings in &bindings {
                pass.set_bind_group(0, bindings, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        let composite_pipeline = resources.get::<CompositePipeline>().unwrap();
        let uniform = composite
            .uniform
            .get_or_insert_with(|| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("projected stage composite mapping"),
                    size: 32,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .clone();
        let values = [
            self.scene,
            [if self.format.is_srgb() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
        ];
        queue.write_buffer(&uniform, 0, bytemuck::cast_slice(&values));
        let Some(view) = &composite.view else {
            return Vec::new();
        };
        composite.bindings = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("projected stage composite sources"),
            layout: &composite_pipeline.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&composite_pipeline.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(view),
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
        let composite = self.composite.lock().unwrap();
        if let Some(bindings) = &composite.bindings {
            pass.set_pipeline(&resources.get::<CompositePipeline>().unwrap().pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare_draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &ProjectionPipeline,
    draw: &ProjectorDraw,
    frames: &[Arc<wgpu::TextureView>; 4],
    world: &wgpu::TextureView,
    stage_pixels: [usize; 2],
) -> Option<wgpu::BindGroup> {
    let mut slot = draw.slot.lock().unwrap();
    let masks: [wgpu::TextureView; 4] = std::array::from_fn(|index| {
        slot.masks[index].view(
            device,
            queue,
            draw.layer
                .layers
                .get(index)
                .and_then(|layer| layer.surface.as_ref()),
            stage_pixels,
        )
    });
    let output_mask = slot
        .output_mask
        .view(device, queue, &draw.layer.masks, draw.layer.pixels);
    let warp = draw
        .warp
        .clone()
        .unwrap_or_else(|| slot.warp_placeholder(device, queue));
    let pattern = slot
        .pattern
        .view(device, queue, draw.layer.test_pattern, draw.layer.pixels)
        .unwrap_or_else(|| slot.pattern_placeholder(device, queue));

    let mut values = [0.0_f32; 96];
    values[..16].copy_from_slice(&draw.layer.matrix);
    for (index, layer) in draw.layer.layers.iter().take(4).enumerate() {
        values[16 + index * 4..20 + index * 4].copy_from_slice(&layer.rect);
        values[32 + index * 4..36 + index * 4].copy_from_slice(&layer.clip);
        values[48 + index] = layer.weight;
        values[52 + index] = matches!(layer.image, BlendImage::Pattern) as u32 as f32;
        values[56 + index] = layer.add as u32 as f32;
    }
    let [r, g, b] = draw.layer.color.rgb_multiplier();
    values[60..64].copy_from_slice(&[
        draw.layer.color.brightness,
        draw.layer.color.contrast,
        draw.layer.color.gamma,
        if draw.layer.color == venom::model::ColorCorrection::neutral() {
            0.0
        } else {
            1.0
        },
    ]);
    values[64..68].copy_from_slice(&[r, g, b, 0.0]);
    values[68..72].copy_from_slice(&draw.layer.edge_widths);
    values[72..76].copy_from_slice(&draw.layer.edge_gammas);
    values[76..80].copy_from_slice(&[
        draw.layer.black[0],
        draw.layer.black[1],
        draw.layer.black[2],
        0.0,
    ]);
    values[80] = draw.layer.feather;
    values[84..88].copy_from_slice(&draw.layer.reduction);
    values[88..92].copy_from_slice(&[0.0, 0.0, 1.0, 1.0]);
    values[92..96].copy_from_slice(&[
        draw.layer.test_pattern.is_some() as u32 as f32,
        draw.warp.is_some() as u32 as f32,
        (!draw.layer.masks.iter().all(|mask| !mask.visible)) as u32 as f32,
        draw.layer.layers.len().min(4) as f32,
    ]);
    let bytes = bytemuck::cast_slice(&values);
    let uniform = slot
        .uniform
        .get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("projected output parameters"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        })
        .clone();
    queue.write_buffer(&uniform, 0, bytes);

    let textures: Vec<wgpu::Texture> = [
        &frames[0],
        &frames[1],
        &frames[2],
        &frames[3],
        &masks[0],
        &masks[1],
        &masks[2],
        &masks[3],
        &output_mask,
        &warp,
        &draw.weight,
        &pattern,
        world,
    ]
    .into_iter()
    .map(|view| view.texture().clone())
    .collect();
    if let Some((old, bindings)) = &slot.bindings
        && *old == textures
    {
        return Some(bindings.clone());
    }
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("projected output sources"),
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
                resource: wgpu::BindingResource::TextureView(&frames[0]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&frames[1]),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&frames[2]),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&frames[3]),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&masks[0]),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&masks[1]),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::TextureView(&masks[2]),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: wgpu::BindingResource::TextureView(&masks[3]),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::TextureView(&output_mask),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::TextureView(&warp),
            },
            wgpu::BindGroupEntry {
                binding: 12,
                resource: wgpu::BindingResource::TextureView(&draw.weight),
            },
            wgpu::BindGroupEntry {
                binding: 13,
                resource: wgpu::BindingResource::TextureView(&pattern),
            },
            wgpu::BindGroupEntry {
                binding: 14,
                resource: wgpu::BindingResource::TextureView(world),
            },
        ],
    });
    slot.bindings = Some((textures, bindings.clone()));
    Some(bindings)
}
