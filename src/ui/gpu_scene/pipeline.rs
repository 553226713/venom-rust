use super::*;
pub(super) struct Pipeline {
    pub render: RenderPipeline,
    pub world: RenderPipeline,
    pub sampler: Sampler,
}
impl Pipeline {
    pub fn new(d: &Device) -> Self {
        let shader = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("scene geometry"),
            source: ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let world_shader = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("scene world position"),
            source: ShaderSource::Wgsl(include_str!("world.wgsl").into()),
        });
        let vertex = vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Float32];
        let instance =
            vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Uint32];
        let render = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("scene geometry"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(VertexBufferLayout {
                        array_stride: 24,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &vertex,
                    }),
                    Some(VertexBufferLayout {
                        array_stride: 68,
                        step_mode: VertexStepMode::Instance,
                        attributes: &instance,
                    }),
                ],
            },
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[
                    TextureFormat::Rgba16Float,
                    TextureFormat::Rg32Uint,
                    TextureFormat::Rgba8Unorm,
                ]
                .map(|format| Some(format.into())),
            }),
            multiview_mask: None,
            cache: None,
        });
        let world = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("scene world position"),
            layout: None,
            vertex: VertexState {
                module: &world_shader,
                entry_point: Some("vertex"),
                buffers: &[
                    Some(VertexBufferLayout {
                        array_stride: 24,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &vertex,
                    }),
                    Some(VertexBufferLayout {
                        array_stride: 68,
                        step_mode: VertexStepMode::Instance,
                        attributes: &instance,
                    }),
                ],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            fragment: Some(FragmentState {
                module: &world_shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(TextureFormat::Rgba32Float.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self {
            render,
            world,
            sampler,
        }
    }
}
