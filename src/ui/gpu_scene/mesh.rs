use super::batch::Batch;
use super::*;
use glam::{Vec3, vec2};
use venom::model::Primitive;
pub(super) struct Mesh {
    pub shape: Primitive,
    pub bytes: u64,
    batches: Vec<Batch>,
    stream: Option<(Buffer, u32)>,
}
impl Mesh {
    pub fn new(gpu: &Gpu, o: &SceneObject, model: Option<&MeshModel>, materials: bool) -> Self {
        let mut parts = std::collections::BTreeMap::<Option<usize>, Vec<[f32; 6]>>::new();
        if let Some(model) = model {
            for (points, uv, tex) in &model.triangles {
                let tex = tex.filter(|_| materials);
                let part = parts.entry(tex).or_default();
                part.extend([0, 1, 2].map(|i| {
                    let p = points[i];
                    [
                        p.x,
                        p.y,
                        p.z,
                        uv[i].x,
                        uv[i].y,
                        if tex.is_some() { 2. } else { 1. },
                    ]
                }));
            }
        } else {
            let mut local = o.clone();
            local.position = Vec3::ZERO;
            local.rotation = Vec3::ZERO;
            local.scale = Vec3::ONE;
            let faces = local.patches();
            let stride = match o.shape {
                Primitive::Cylinder { .. } => 3,
                Primitive::Arc { .. } => 1,
                _ => 0,
            };
            let part = parts.entry(None).or_default();
            for (i, f) in faces.iter().enumerate() {
                let (a, b) = if stride > 0 && i % stride == 0 {
                    (
                        i as f32 / faces.len() as f32,
                        (i + stride) as f32 / faces.len() as f32,
                    )
                } else {
                    (0., 1.)
                };
                let uv = [vec2(a, 1.), vec2(b, 1.), vec2(b, 0.), vec2(a, 0.)];
                part.extend(
                    [0, 1, 2, 0, 2, 3].map(|k| [f[k].x, f[k].y, f[k].z, uv[k].x, uv[k].y, 0.]),
                );
            }
        }
        let bytes = model.map_or_else(
            || parts.values().map(|v| v.len() as u64 * 24).sum(),
            |m| Scene::estimate(m, materials),
        );
        let mut batches = Vec::new();
        let pipeline = gpu.pipeline();
        for (tex, vertices) in parts {
            let view = if let Some(t) = tex.and_then(|i| model?.textures.get(i)) {
                let rgba: Vec<u8> = t.pixels().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
                gpu.upload([t.width(), t.height()], TextureFormat::Rgba8Unorm, &rgba)
            } else {
                gpu.upload([1, 1], TextureFormat::Rgba8Unorm, &[255; 4])
            };
            let group = gpu.bind(
                &pipeline.render.get_bind_group_layout(1),
                &[
                    BindingResource::TextureView(&view),
                    BindingResource::Sampler(&pipeline.sampler),
                ],
            );
            for chunk in vertices.chunks(Batch::LIMIT) {
                batches.push(Batch::new(gpu, chunk, group.clone()));
            }
        }
        Self {
            shape: o.shape.clone(),
            bytes,
            batches,
            stream: None,
        }
    }
    pub fn instances(&mut self, gpu: &Gpu, rows: &[[u32; 17]]) {
        let bytes = bytemuck::cast_slice(rows);
        if let Some((buf, count)) = &mut self.stream
            && buf.size() >= bytes.len() as u64
        {
            gpu.queue.write_buffer(buf, 0, bytes);
            *count = rows.len() as u32;
        } else {
            self.stream = Some((
                gpu.buffer(bytes, BufferUsages::VERTEX | BufferUsages::COPY_DST),
                rows.len() as u32,
            ));
        }
    }
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        let Some((stream, n)) = &self.stream else {
            return;
        };
        pass.set_vertex_buffer(1, stream.slice(..));
        for batch in &self.batches {
            batch.draw(pass, *n);
        }
    }
}
