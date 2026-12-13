use std::sync::{Arc, Mutex, OnceLock};

use eframe::{
    egui,
    egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu},
};

use venom::model::ColorCorrection;

use crate::output_warp::OutputWarp;

use super::{
    BlendImage, blend_pipeline::BlendPipeline, blend_slot::BlendSlot, frame_pool::FramePool,
};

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
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<BlendPipeline>().is_none() {
            resources.insert(BlendPipeline::new(device, self.format));
        }
        if resources.get::<FramePool>().is_none() {
            resources.insert(FramePool::default());
        }
        let mut slot = self.slot.lock().unwrap();
        slot.frames = None;
        let pool = resources.get_mut::<FramePool>().unwrap();
        let views = self
            .images
            .each_ref()
            .map(|image| pool.acquire(device, queue, image));
        slot.frames = Some(views.clone());
        let pipeline = resources.get::<BlendPipeline>().unwrap();
        let warp_view = slot.warp_view(
            device,
            queue,
            encoder,
            &pipeline.warp,
            self.warp.as_ref().map(|(warp, _)| warp),
        );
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
        let (rect, enabled) = self
            .warp
            .as_ref()
            .map_or(([0., 0., 1., 1.], 0.), |(warp, rect)| {
                (*rect, if warp.projection.is_some() { 2. } else { 1. })
            });
        let [r, g, b] = self.color.rgb_multiplier();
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
            [r, g, b, 0.0],
        ];
        let bytes = bytemuck::cast_slice(params.as_flattened());
        let uniform = slot
            .uniform
            .get_or_insert_with(|| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("scene crossfade parameters"),
                    size: bytes.len() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .clone();
        queue.write_buffer(&uniform, 0, bytes);
        let textures = [
            views[0].texture(),
            views[1].texture(),
            masks[0].texture(),
            masks[1].texture(),
            warp_view.texture(),
        ]
        .map(Clone::clone);
        if let Some((old, bindings)) = &slot.bindings
            && old == &textures
        {
            let _ = self.bindings.set(bindings.clone());
            return Vec::new();
        }
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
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
        });
        slot.bindings = Some((textures, bindings.clone()));
        let _ = self.bindings.set(bindings);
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

#[test]
fn projected_content_samples_the_resident_map_and_reuses_bindings() {
    use crate::gpu_scene::{
        Scene, Surface,
        tests::{gpu, sample},
    };
    use venom::model::{Primitive, SceneObject};
    let Some(g) = gpu() else { return };
    let mut scene = Scene::default();
    let mut plane = SceneObject::new(Primitive::TEMPLATES[1].clone(), "Plane".into());
    plane.position.z = -1.;
    scene.update(&g, &[plane], |_| None, true).unwrap();
    let size = [64, 64];
    let surface = Surface::new(&g, size);
    surface.render(
        &g,
        &scene,
        glam::Mat4::orthographic_rh(-4., 4., -2., 5., 0., 10.),
        None,
        false,
        false,
    );
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let output = g.texture(
        size,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let view = output.create_view(&Default::default());
    let rect = [0., 0., 1., 1.];
    let screen = ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: 1.,
    };
    let mut resources = CallbackResources::default();
    let slot = Arc::new(Mutex::new(BlendSlot::default()));
    let mut previous = None;
    for _ in 0..2 {
        let callback = BlendCallback::new(
            [BlendImage::Pattern, BlendImage::Transparent],
            [1., 0.],
            [rect; 2],
            [rect; 2],
            ([None, None], rect, [64, 64]),
            Some((
                OutputWarp::projected(egui::Rect::EVERYTHING, surface.uv.clone()),
                rect,
            )),
            ColorCorrection::neutral(),
            format,
            slot.clone(),
        );
        let mut encoder = g.device.create_command_encoder(&Default::default());
        callback.prepare(&g.device, &g.queue, &screen, &mut encoder, &mut resources);
        let bindings = callback.bindings.get().unwrap();
        if let Some(old) = previous {
            assert_eq!(&old, bindings);
        }
        previous = Some(bindings.clone());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&resources.get::<BlendPipeline>().unwrap().pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        g.queue.submit([encoder.finish()]);
        assert_eq!(sample(&g, &output, 32, 32)[3], 255);
        assert_eq!(sample(&g, &output, 0, 0)[3], 0);
    }
}
