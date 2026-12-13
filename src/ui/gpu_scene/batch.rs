use super::*;

/// Local indices keep UV seams intact. For unshared vertices the linear
/// stream is smaller, so no index buffer is allocated.
pub(super) struct Batch {
    vertices: Buffer,
    indices: Option<Buffer>,
    count: u32,
    material: BindGroup,
}
impl Batch {
    // Whole triangles, 16-bit indices and four-byte aligned index uploads.
    pub const LIMIT: usize = 65532;
    pub fn new(g: &Gpu, stream: &[[f32; 6]], material: BindGroup) -> Self {
        let mut unique = Vec::new();
        let mut indices = Vec::with_capacity(stream.len() + 1);
        let mut lookup = std::collections::HashMap::with_capacity(stream.len() / 2);
        for &v in stream {
            let i = lookup.entry(v.map(f32::to_bits)).or_insert_with(|| {
                unique.push(v);
                (unique.len() - 1) as u16
            });
            indices.push(*i);
        }
        let indexed = unique.len() * 24 + indices.len() * 2 < stream.len() * 24;
        let data = if indexed { unique.as_slice() } else { stream };
        let vertices = g.buffer(bytemuck::cast_slice(data), BufferUsages::VERTEX);
        let indices = indexed.then(|| {
            if indices.len() % 2 == 1 {
                indices.push(0);
            }
            g.buffer(bytemuck::cast_slice(&indices), BufferUsages::INDEX)
        });
        Self {
            vertices,
            indices,
            material,
            count: stream.len() as u32,
        }
    }
    pub fn draw(&self, pass: &mut RenderPass<'_>, instances: u32) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_bind_group(1, &self.material, &[]);
        if let Some(indices) = &self.indices {
            pass.set_index_buffer(indices.slice(..), IndexFormat::Uint16);
            pass.draw_indexed(0..self.count, 0, 0..instances);
        } else {
            pass.draw(0..self.count, 0..instances);
        }
    }
}
