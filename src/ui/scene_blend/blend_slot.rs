use std::sync::{Arc, Weak};

use eframe::egui_wgpu::wgpu;
use venom::media::VideoFrame;

use super::BlendImage;

#[derive(Default)]
pub(super) struct BlendSlot {
    pub masks: [super::shape_texture::ShapeTexture; 2],
    textures: [Option<wgpu::Texture>; 2],
    last_frame: [Weak<VideoFrame>; 2],
    last_type: [u8; 2],
}

impl BlendSlot {
    pub(super) fn views(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        images: &[BlendImage; 2],
    ) -> [wgpu::TextureView; 2] {
        std::array::from_fn(|index| self.upload(index, device, queue, &images[index]))
    }

    fn upload(
        &mut self,
        index: usize,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &BlendImage,
    ) -> wgpu::TextureView {
        let tag = match image {
            BlendImage::Transparent => 1,
            BlendImage::Pattern => 2,
            BlendImage::Media(_) => 3,
        };
        let frame = match image {
            BlendImage::Media(frame) => Arc::downgrade(frame),
            _ => Weak::new(),
        };
        let [width, height] = image.size();
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = &mut self.textures[index];
        if texture
            .as_ref()
            .is_none_or(|texture| texture.size() != size)
        {
            *texture = Some(device.create_texture(&wgpu::TextureDescriptor {
                label: Some("scene crossfade source"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            }));
        }
        let texture = texture.as_ref().unwrap();
        if self.last_type[index] != tag || !self.last_frame[index].ptr_eq(&frame) {
            image.with_pixels(|data| {
                queue.write_texture(
                    texture.as_image_copy(),
                    data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 4),
                        rows_per_image: None,
                    },
                    size,
                )
            });
            self.last_frame[index] = frame;
            self.last_type[index] = tag;
        }
        texture.create_view(&Default::default())
    }
}
