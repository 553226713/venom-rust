use std::sync::{Arc, Weak};

use eframe::egui_wgpu::wgpu;
use venom::media::VideoFrame;
use venom::model::{MeshInterpolation, ScreenCalibration, ScreenWarpMode};

use crate::{
    output_warp::OutputWarp,
    warp_map::{WARP_MAP_SIZE, WarpMap},
};

use super::BlendImage;

#[derive(Default)]
pub(super) struct BlendSlot {
    pub masks: [super::shape_texture::ShapeTexture; 2],
    textures: [Option<wgpu::Texture>; 2],
    last_frame: [Weak<VideoFrame>; 2],
    last_type: [u8; 2],
    warp_texture: Option<wgpu::Texture>,
    warp_key: Option<WarpKey>,
    placeholder: Option<wgpu::Texture>,
}

#[derive(Clone, Copy, PartialEq)]
struct WarpKey {
    calibration: Option<u64>,
    rotation: venom::model::OutputRotation,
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

    pub(super) fn warp_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        warp: Option<&OutputWarp>,
    ) -> wgpu::TextureView {
        let Some(warp) = warp else {
            return self
                .placeholder(device, queue)
                .create_view(&Default::default());
        };
        let key = WarpKey {
            calibration: calibration_key(warp.calibration()),
            rotation: warp.rotation(),
        };
        if self.warp_key.as_ref() != Some(&key) || self.warp_texture.is_none() {
            let size = [WARP_MAP_SIZE, WARP_MAP_SIZE];
            let map = WarpMap::generate(warp, size);
            let size = map.size;
            let texture = self.warp_texture.get_or_insert_with(|| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("output warp lookup"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rg16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            });
            queue.write_texture(
                texture.as_image_copy(),
                &map.data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size[0] * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
            );
            self.warp_key = Some(key);
        }
        self.warp_texture
            .as_ref()
            .unwrap()
            .create_view(&Default::default())
    }

    fn placeholder(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> &wgpu::Texture {
        self.placeholder.get_or_insert_with(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("output warp placeholder"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                texture.as_image_copy(),
                &[0, 0, 0, 0],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            texture
        })
    }
}

/// Stable, allocation-free fingerprint of a calibration. The warp lookup
/// texture only needs to be rebuilt when this value changes; cloning the full
/// lattice every frame is expensive for custom 64 × 64 grids.
fn calibration_key(calibration: Option<&ScreenCalibration>) -> Option<u64> {
    let calibration = calibration?;
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |value: u64| {
        hash ^= value;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(match calibration.mode {
        ScreenWarpMode::Corners => 0,
        ScreenWarpMode::Mesh => 1,
    });
    for point in &calibration.corners {
        mix(u64::from(point.x.to_bits()));
        mix(u64::from(point.y.to_bits()));
    }
    if let Some(mesh) = &calibration.mesh {
        mix(u64::from(mesh.rows));
        mix(u64::from(mesh.cols));
        mix(match mesh.interpolation {
            MeshInterpolation::Bilinear => 0,
            MeshInterpolation::Cubic => 1,
        });
        for point in &mesh.points {
            mix(u64::from(point.x.to_bits()));
            mix(u64::from(point.y.to_bits()));
        }
    }
    Some(hash)
}
