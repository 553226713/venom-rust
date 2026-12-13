use eframe::egui_wgpu::wgpu::*;
use venom::model::{ColorCorrection, OutputTestPattern};

use crate::test_pattern::{generate, target_size};

#[derive(Default)]
pub(super) struct PatternTexture {
    key: Option<(OutputTestPattern, [usize; 2])>,
    texture: Option<Texture>,
}

impl PatternTexture {
    pub(super) fn view(
        &mut self,
        device: &Device,
        queue: &Queue,
        pattern: Option<OutputTestPattern>,
        pixels: [usize; 2],
    ) -> Option<TextureView> {
        let pattern = pattern?;
        let size = target_size(pixels);
        if self.key != Some((pattern, size)) || self.texture.is_none() {
            let image = generate(pattern, size, ColorCorrection::neutral());
            let bytes: Vec<u8> = image
                .pixels()
                .iter()
                .flat_map(|pixel| pixel.to_array())
                .collect();
            let extent = Extent3d {
                width: size[0] as u32,
                height: size[1] as u32,
                depth_or_array_layers: 1,
            };
            if self
                .texture
                .as_ref()
                .is_none_or(|texture| texture.size() != extent)
            {
                self.texture = Some(device.create_texture(&TextureDescriptor {
                    label: Some("projected test pattern"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8Unorm,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                }));
            }
            queue.write_texture(
                self.texture.as_ref().unwrap().as_image_copy(),
                &bytes,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(extent.width * 4),
                    rows_per_image: None,
                },
                extent,
            );
            self.key = Some((pattern, size));
        }
        Some(
            self.texture
                .as_ref()
                .unwrap()
                .create_view(&Default::default()),
        )
    }
}
