use super::*;
#[derive(Clone)]
pub(crate) struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pipeline: Arc<OnceLock<Pipeline>>,
    pub project: Arc<OnceLock<ComputePipeline>>,
    warp: Arc<OnceLock<crate::warp_map::WarpMap>>,
}
impl Gpu {
    pub fn new(device: Device, queue: Queue) -> Self {
        Self {
            device,
            queue,
            pipeline: Default::default(),
            project: Default::default(),
            warp: Default::default(),
        }
    }
    pub fn warp(&self) -> &crate::warp_map::WarpMap {
        self.warp
            .get_or_init(|| crate::warp_map::WarpMap::new(&self.device))
    }
    pub(super) fn pipeline(&self) -> &Pipeline {
        self.pipeline.get_or_init(|| Pipeline::new(&self.device))
    }
    pub fn texture(&self, size: [u32; 2], format: TextureFormat, usage: TextureUsages) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: Some("scene attachment"),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: usage | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }
    pub fn upload(&self, size: [u32; 2], format: TextureFormat, bytes: &[u8]) -> TextureView {
        let t = self.texture(size, format, TextureUsages::COPY_DST);
        self.queue.write_texture(
            t.as_image_copy(),
            bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: None,
            },
            t.size(),
        );
        t.create_view(&Default::default())
    }
    pub fn buffer(&self, bytes: &[u8], usage: BufferUsages) -> Buffer {
        use util::DeviceExt;
        self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("scene data"),
            contents: bytes,
            usage,
        })
    }
    pub fn bind(&self, layout: &BindGroupLayout, resources: &[BindingResource<'_>]) -> BindGroup {
        let entries: Vec<_> = resources
            .iter()
            .enumerate()
            .map(|(i, r)| BindGroupEntry {
                binding: i as u32,
                resource: r.clone(),
            })
            .collect();
        self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("scene bindings"),
            layout,
            entries: &entries,
        })
    }
}
