use std::sync::Arc;

use eframe::egui_wgpu::wgpu::*;

use super::{mask_texture::OutputMaskTexture, pattern_texture::PatternTexture};
use crate::scene_blend::shape_texture::ShapeTexture;

#[derive(Default)]
pub(super) struct ProjectionSlot {
    pub(super) masks: [ShapeTexture; 4],
    pub(super) output_mask: OutputMaskTexture,
    pub(super) pattern: PatternTexture,
    pub(super) frames: Option<[Arc<TextureView>; 4]>,
    pub(super) uniform: Option<Buffer>,
    pub(super) bindings: Option<(Vec<Texture>, BindGroup)>,
    placeholder_warp: Option<Texture>,
    placeholder_pattern: Option<Texture>,
}

impl ProjectionSlot {
    pub(super) fn warp_placeholder(&mut self, device: &Device, queue: &Queue) -> TextureView {
        self.placeholder_warp
            .get_or_insert_with(|| {
                let texture = device.create_texture(&TextureDescriptor {
                    label: Some("projection warp placeholder"),
                    size: Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rg16Float,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    texture.as_image_copy(),
                    &[0, 0, 0, 0],
                    TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4),
                        rows_per_image: None,
                    },
                    Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                texture
            })
            .create_view(&Default::default())
    }

    pub(super) fn pattern_placeholder(&mut self, device: &Device, queue: &Queue) -> TextureView {
        self.placeholder_pattern
            .get_or_insert_with(|| {
                let texture = device.create_texture(&TextureDescriptor {
                    label: Some("test pattern placeholder"),
                    size: Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8Unorm,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    texture.as_image_copy(),
                    &[0, 0, 0, 255],
                    TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4),
                        rows_per_image: None,
                    },
                    Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                texture
            })
            .create_view(&Default::default())
    }
}
