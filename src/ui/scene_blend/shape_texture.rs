use eframe::egui_wgpu::wgpu;
use venom::model::ProjectionShape;

use crate::shape_mask::{rasterize, resolution};

#[derive(Default)]
pub struct ShapeTexture {
    key: Option<(ProjectionShape, [usize; 2])>,
    texture: Option<wgpu::Texture>,
}

impl ShapeTexture {
    pub fn view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shape: Option<&ProjectionShape>,
        pixels: [usize; 2],
    ) -> wgpu::TextureView {
        let same = match (&self.key, shape) {
            (None, None) => true,
            (Some((old, dimensions)), Some(shape)) => *dimensions == pixels && old == shape,
            _ => false,
        };
        if self.texture.is_none() || !same {
            let (size, alpha) = if let Some(shape) = shape {
                let size = resolution(pixels, 4096);
                (
                    size,
                    rasterize(
                        shape,
                        size,
                        pixels.map(|value| value as f64 * ProjectionShape::STAGE_UNITS_PER_PIXEL),
                        pixels,
                    ),
                )
            } else {
                ([1, 1], vec![255])
            };
            let extent = wgpu::Extent3d {
                width: size[0] as u32,
                height: size[1] as u32,
                depth_or_array_layers: 1,
            };
            if self
                .texture
                .as_ref()
                .is_none_or(|texture| texture.size() != extent)
            {
                self.texture = Some(device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("projection shape"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                }));
            }
            queue.write_texture(
                self.texture.as_ref().unwrap().as_image_copy(),
                &alpha,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(extent.width),
                    rows_per_image: None,
                },
                extent,
            );
            self.key = shape.cloned().map(|shape| (shape, pixels));
        }
        self.texture
            .as_ref()
            .unwrap()
            .create_view(&Default::default())
    }
}
