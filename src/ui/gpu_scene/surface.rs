use super::*;
pub struct Surface {
    pub size: [u32; 2],
    pub uv: TextureView,
    /// World-space position of the frontmost fragment. The projected output
    /// compositor reprojects this point through each projector lens.
    pub world: TextureView,
    pub hits: Texture,
    pub color: TextureView,
    depth: TextureView,
    camera: Buffer,
    group: BindGroup,
    world_group: BindGroup,
}
impl Surface {
    pub fn new(g: &Gpu, size: [u32; 2]) -> Self {
        let make = |f| {
            g.texture(size, f, TextureUsages::RENDER_ATTACHMENT)
                .create_view(&Default::default())
        };
        let camera = g.buffer(&[0; 80], BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let group = g.bind(
            &g.pipeline().render.get_bind_group_layout(0),
            &[camera.as_entire_binding()],
        );
        let world_group = g.bind(
            &g.pipeline().world.get_bind_group_layout(0),
            &[camera.as_entire_binding()],
        );
        Self {
            size,
            uv: make(TextureFormat::Rgba16Float),
            world: make(TextureFormat::Rgba32Float),
            hits: g.texture(
                size,
                TextureFormat::Rg32Uint,
                TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            ),
            color: make(TextureFormat::Rgba8Unorm),
            depth: make(TextureFormat::Depth32Float),
            camera,
            group,
            world_group,
        }
    }
    pub fn render(
        &self,
        g: &Gpu,
        scene: &Scene,
        matrix: glam::Mat4,
        selected: Option<usize>,
        checker: bool,
        unfold: bool,
    ) {
        let mut data = [0u32; 20];
        data[..16].copy_from_slice(&matrix.to_cols_array().map(f32::to_bits));
        data[16] = selected.map_or(0, |i| i as u32 + 1);
        data[17] = checker as u32;
        data[18] = unfold as u32;
        g.queue
            .write_buffer(&self.camera, 0, bytemuck::cast_slice(&data));
        let mut enc = g.device.create_command_encoder(&Default::default());
        let hit = self.hits.create_view(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("3D geometry"),
                color_attachments: &[&self.uv, &hit, &self.color].map(|view| {
                    Some(RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color::TRANSPARENT),
                            store: StoreOp::Store,
                        },
                    })
                }),
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&g.pipeline().render);
            pass.set_bind_group(0, &self.group, &[]);
            for m in &scene.meshes {
                m.draw(&mut pass);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("3D world position"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.world,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&g.pipeline().world);
            pass.set_bind_group(0, &self.world_group, &[]);
            for m in &scene.meshes {
                m.draw(&mut pass);
            }
        }
        g.queue.submit([enc.finish()]);
    }
}
