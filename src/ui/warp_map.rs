use crate::output_warp::OutputWarp;
use eframe::egui_wgpu::wgpu::{util::DeviceExt, *};
use venom::model::{CalibrationPoint, MeshInterpolation};

pub const WARP_MAP_SIZE: u32 = 512;

pub struct WarpMap(RenderPipeline);
impl WarpMap {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("warp grid"),
            source: ShaderSource::Wgsl(include_str!("warp.wgsl").into()),
        });
        let attrs = vertex_attr_array![0=>Float32x3,1=>Float32x2];
        Self(device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("warp grid"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: 20,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
            },
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: None,
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(TextureFormat::Rg16Float.into())],
            }),
            multiview_mask: None,
            cache: None,
        }))
    }

    fn grid(warp: &OutputWarp) -> (Vec<[f32; 5]>, Vec<u32>) {
        let axes = if let Some(mesh) = warp
            .calibration()
            .filter(|_| warp.is_mesh())
            .and_then(|c| c.mesh.as_ref())
        {
            let per_cell = match mesh.interpolation {
                MeshInterpolation::Bilinear => 12,
                MeshInterpolation::Cubic | MeshInterpolation::Bezier => 24,
            };
            let steps = (usize::from(mesh.rows.max(mesh.cols)) - 1) * per_cell;
            warp.sample_grid(warp.view(), steps.clamp(48, 160))
        } else {
            [vec![0., 1.], vec![0., 1.]]
        };
        let [xs, ys] = axes;
        let matrix = warp
            .calibration()
            .filter(|_| !warp.is_mesh())
            .and_then(|c| c.homography().ok())
            .map(|h| h.matrix_f32());
        let stride = xs.len() as u32;
        let mut vertices = Vec::with_capacity(xs.len() * ys.len());
        let mut indices = Vec::with_capacity(xs.len() * ys.len() * 6);
        for (row, &y) in ys.iter().enumerate() {
            for (col, &x) in xs.iter().enumerate() {
                let source = CalibrationPoint::new(x, y);
                let weight = matrix.map_or(1., |m| {
                    let q = warp.rotation().source_to_output(source);
                    m[6] * q.x + m[7] * q.y + m[8]
                });
                let point = warp
                    .destination_point(source)
                    .map_or([0.; 5], |p| [p.x, p.y, weight, x, y]);
                let i = vertices.len() as u32;
                vertices.push(point);
                if row > 0 && col > 0 {
                    let quad = [i - stride - 1, i - stride, i, i - 1];
                    if quad.iter().all(|&k| vertices[k as usize][2] > 0.) {
                        let [a, b, c, d] = quad;
                        indices.extend([a, b, c, a, c, d]);
                    }
                }
            }
        }
        (vertices, indices)
    }

    pub fn generate(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        warp: &OutputWarp,
        size: [u32; 2],
    ) -> TextureView {
        let view = device
            .create_texture(&TextureDescriptor {
                label: Some("warp UV"),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rg16Float,
                usage: TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_SRC,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let (vertices, indices) = Self::grid(warp);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("warp UV"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color {
                        r: -1.,
                        g: -1.,
                        b: 0.,
                        a: 0.,
                    }),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if !indices.is_empty() {
            let buffer = |usage, contents: &[u8]| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("warp grid"),
                    usage,
                    contents,
                })
            };
            let points = buffer(BufferUsages::VERTEX, bytemuck::cast_slice(&vertices));
            let triangles = buffer(BufferUsages::INDEX, bytemuck::cast_slice(&indices));
            pass.set_pipeline(&self.0);
            pass.set_vertex_buffer(0, points.slice(..));
            pass.set_index_buffer(triangles.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..indices.len() as u32, 0, 0..1);
        }
        drop(pass);
        view
    }
}
