use super::readback::Readback;
use crate::gpu_scene::{Gpu, Scene, Surface};
use eframe::{
    egui,
    egui_wgpu::{RenderState, wgpu::*},
};
use glam::Mat4;

pub(super) struct Viewport {
    pub surface: Surface,
    pub id: egui::TextureId,
    pub gpu: Gpu,
    state: RenderState,
    pipeline: ComputePipeline,
    group: BindGroup,
    bounds: Buffer,
    selection: Buffer,
    pending: Option<Readback<4>>,
}
impl Drop for Viewport {
    fn drop(&mut self) {
        self.state.renderer.write().free_texture(&self.id);
    }
}
impl Viewport {
    pub fn new(g: Gpu, state: RenderState, size: [u32; 2]) -> Self {
        let surface = Surface::new(&g, size);
        let shader = g.device.create_shader_module(ShaderModuleDescriptor {
            label: Some("selection outline"),
            source: ShaderSource::Wgsl(include_str!("outline.wgsl").into()),
        });
        let pipeline = g
            .device
            .create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some("selection outline"),
                module: &shader,
                layout: None,
                entry_point: Some("outline"),
                compilation_options: Default::default(),
                cache: None,
            });
        let output = g
            .texture(
                size,
                TextureFormat::Rgba8Unorm,
                TextureUsages::STORAGE_BINDING,
            )
            .create_view(&Default::default());
        let bounds = g.buffer(
            &[0; 16],
            BufferUsages::COPY_SRC | BufferUsages::COPY_DST | BufferUsages::STORAGE,
        );
        let selection = g.buffer(&[0; 4], BufferUsages::COPY_DST | BufferUsages::UNIFORM);
        let group = g.bind(
            &pipeline.get_bind_group_layout(0),
            &[
                BindingResource::TextureView(&surface.hits.create_view(&Default::default())),
                BindingResource::TextureView(&surface.color),
                BindingResource::TextureView(&output),
                bounds.as_entire_binding(),
                selection.as_entire_binding(),
            ],
        );
        let id =
            state
                .renderer
                .write()
                .register_native_texture(&g.device, &output, FilterMode::Linear);
        Self {
            surface,
            id,
            gpu: g,
            state,
            pipeline,
            group,
            bounds,
            selection,
            pending: None,
        }
    }
    pub fn draw(
        &mut self,
        scene: &Scene,
        matrix: Mat4,
        selected: Option<usize>,
        checker: bool,
        unfold: bool,
    ) {
        let g = &self.gpu;
        self.surface
            .render(g, scene, matrix, selected, checker, unfold);
        let [w, h] = self.surface.size;
        g.queue
            .write_buffer(&self.bounds, 0, bytemuck::cast_slice(&[w, h, 0, 0]));
        g.queue.write_buffer(
            &self.selection,
            0,
            &selected.map_or(0, |i| i as u32 + 1).to_ne_bytes(),
        );
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        self.pending = if selected.is_some() {
            Some(Readback::submit(g, enc, |e, b| {
                e.copy_buffer_to_buffer(&self.bounds, 0, b, 0, 16)
            }))
        } else {
            g.queue.submit([enc.finish()]);
            None
        };
    }
    pub fn update_bounds(&mut self, ctx: &egui::Context, bounds: &mut Option<egui::Rect>) {
        if let Some(p) = &self.pending
            && let Some([x, y, r, b]) = p.poll(&self.gpu, ctx)
        {
            self.pending = None;
            let [w, h] = self.surface.size;
            let pos = |x: u32, y: u32| egui::pos2(x as f32 / w as f32, y as f32 / h as f32);
            *bounds = (x < r && y < b).then(|| egui::Rect::from_min_max(pos(x, y), pos(r, b)));
        }
    }
    pub fn sample(&self, x: u32, y: u32) -> Readback<2> {
        let mut src = self.surface.hits.as_image_copy();
        src.origin = Origin3d { x, y, z: 0 };
        Readback::submit(
            &self.gpu,
            self.gpu.device.create_command_encoder(&Default::default()),
            |e, b| {
                e.copy_texture_to_buffer(
                    src,
                    TexelCopyBufferInfo {
                        buffer: b,
                        layout: Default::default(),
                    },
                    Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
            },
        )
    }
}
