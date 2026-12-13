use crate::{
    gpu_scene::{Gpu, Scene, Surface},
    output_warp::OutputWarp,
};
use eframe::{egui, egui_wgpu::wgpu::*};
use glam::Mat4;
use venom::{localization::tr, model::StageOutput};

pub(super) struct View {
    matrix: Mat4,
    hits: TextureView,
    uv: TextureView,
    blend: bool,
    size: [u32; 2],
}
impl View {
    pub fn build(
        g: &Gpu,
        scene: &Scene,
        outputs: &[StageOutput],
    ) -> Result<(super::Maps, super::Warps), String> {
        let limits = g.device.limits();
        let mut pixels = 0u64;
        let mut largest = 0;
        for o in outputs {
            let w = o.width.get();
            let h = o.height.get();
            let n = u64::from(w) * u64::from(h);
            pixels = pixels.saturating_add(n);
            largest = largest.max(n);
            // Retained UV, visibility and final maps, plus the largest temporary pass.
            if w.max(h) > limits.max_texture_dimension_2d
                || n > limits.max_storage_buffer_binding_size / 4
                || pixels
                    .saturating_mul(24)
                    .saturating_add(largest.saturating_mul(12))
                    > 1024 * 1024 * 1024
            {
                return Err(tr("3D output exceeds the GPU memory budget").to_owned());
            }
        }
        let views: Vec<_> = outputs
            .iter()
            .map(|o| {
                let p = o.projector.as_ref().unwrap();
                let size = [o.width.get(), o.height.get()];
                let matrix = p.matrix(size[0] as f32 / size[1] as f32);
                let surface = Surface::new(g, size);
                surface.render(g, scene, matrix, None, true, false);
                Self {
                    matrix,
                    hits: surface.hits.create_view(&Default::default()),
                    uv: surface.uv,
                    blend: p.auto_blend,
                    size: surface.size,
                }
            })
            .collect();
        let pipeline = g.project.get_or_init(|| {
            let shader = g.device.create_shader_module(ShaderModuleDescriptor {
                label: Some("projector overlap"),
                source: ShaderSource::Wgsl(include_str!("project.wgsl").into()),
            });
            g.device
                .create_compute_pipeline(&ComputePipelineDescriptor {
                    label: Some("projector overlap"),
                    module: &shader,
                    layout: None,
                    entry_point: Some("project"),
                    compilation_options: Default::default(),
                    cache: None,
                })
        });
        let mut maps = super::Maps::new();
        let mut warps = super::Warps::new();
        for (o, v) in outputs.iter().zip(&views) {
            let (map, warp) = v.finish(g, o, &views, pipeline);
            maps.insert(o.id.clone(), map);
            if let Some(warp) = warp {
                warps.insert(o.id.clone(), warp);
            }
        }
        Ok((maps, warps))
    }
    fn finish(
        &self,
        g: &Gpu,
        o: &StageOutput,
        views: &[Self],
        pipeline: &ComputePipeline,
    ) -> (TextureView, Option<TextureView>) {
        let [w, h] = self.size;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let mut encoder = g.device.create_command_encoder(&Default::default());
        let lookup = OutputWarp::new(o, rect)
            .map(|warp| g.warp().generate(&g.device, &mut encoder, &warp, self.size));
        let output = g
            .texture(
                self.size,
                TextureFormat::Rgba16Float,
                TextureUsages::STORAGE_BINDING
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_SRC,
            )
            .create_view(&Default::default());
        let sum = g.device.create_buffer(&BufferDescriptor {
            label: Some("overlap weights"),
            size: u64::from(w) * u64::from(h) * 4,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });

        // Accumulate one peer per dispatch, independent of the number of texture slots.
        for peer in views
            .iter()
            .filter(|p| self.blend && p.blend && !std::ptr::eq(*p, self))
            .chain(std::iter::once(self))
        {
            let mut params = [0u32; 36];
            params[..16].copy_from_slice(&self.matrix.inverse().to_cols_array().map(f32::to_bits));
            params[16..32].copy_from_slice(&peer.matrix.to_cols_array().map(f32::to_bits));
            params[32] = lookup.is_some() as u32;
            params[33] = std::ptr::eq(peer, self) as u32;
            let uniform = g.buffer(bytemuck::cast_slice(&params), BufferUsages::UNIFORM);
            let group = g.bind(
                &pipeline.get_bind_group_layout(0),
                &[
                    uniform.as_entire_binding(),
                    BindingResource::TextureView(&self.hits),
                    BindingResource::TextureView(&self.uv),
                    BindingResource::TextureView(&peer.hits),
                    BindingResource::TextureView(lookup.as_ref().unwrap_or(&self.uv)),
                    sum.as_entire_binding(),
                    BindingResource::TextureView(&output),
                ],
            );
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        g.queue.submit([encoder.finish()]);
        (output, lookup)
    }
}
#[test]
fn projection_uses_nearest_visible_surface_and_normalizes_overlap() {
    use crate::gpu_scene::tests::{gpu, sample};
    use venom::model::SceneObject;
    let Some(g) = gpu() else { return };
    use venom::{
        model::{Primitive, Projector, Stage},
        producer::ScreenEdit,
    };
    let mut output = ScreenEdit::new_projector(&Stage::default());
    output.width = 65u32.try_into().unwrap();
    output.height = output.width;
    output.projector = Some(Projector {
        enabled: true,
        auto_blend: true,
        ..Default::default()
    });
    let mut peer = output.clone();
    peer.id = "right".into();
    let mut near = SceneObject::new(Primitive::TEMPLATES[1].clone(), "near".into());
    let far = near.clone();
    near.position.z = 2.;
    let objects = [near, far];
    let mut scene = Scene::default();
    scene.update(&g, &objects, |_| None, false).unwrap();
    let (maps, _) = View::build(&g, &scene, &[output.clone(), peer]).unwrap();
    let map = maps[&output.id].texture();
    let center = sample(&g, map, 32, 32);
    for offset in [0, 2, 4] {
        assert!(
            (half::f16::from_le_bytes([center[offset], center[offset + 1]]).to_f32() - 0.5).abs()
                < 0.001
        );
    }
    assert_eq!(sample(&g, map, 0, 0), [0; 8]);
}
