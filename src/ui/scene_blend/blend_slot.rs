use std::sync::Arc;

use eframe::egui_wgpu::wgpu;

use venom::model::{MeshInterpolation, ScreenCalibration, ScreenWarpMode};

use crate::{
    output_warp::OutputWarp,
    warp_map::{WARP_MAP_SIZE, WarpMap},
};

#[derive(Default)]
pub(super) struct BlendSlot {
    pub masks: [super::shape_texture::ShapeTexture; 2],
    pub frames: Option<[Arc<wgpu::TextureView>; 2]>,
    pub uniform: Option<wgpu::Buffer>,
    pub bindings: Option<([wgpu::Texture; 5], wgpu::BindGroup)>,
    warp_texture: Option<wgpu::TextureView>,
    warp_key: Option<WarpKey>,
    placeholder: Option<wgpu::Texture>,
}

#[derive(Clone, Copy, PartialEq)]
struct WarpKey {
    calibration: Option<u64>,
    rotation: venom::model::OutputRotation,
}

impl BlendSlot {
    pub(super) fn warp_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &std::sync::OnceLock<WarpMap>,
        warp: Option<&OutputWarp>,
    ) -> wgpu::TextureView {
        let Some(warp) = warp else {
            return self
                .placeholder(device, queue)
                .create_view(&Default::default());
        };
        if let Some(view) = &warp.projection {
            return view.clone();
        }
        let key = WarpKey {
            calibration: calibration_key(warp.calibration()),
            rotation: warp.rotation(),
        };
        if self.warp_key.as_ref() != Some(&key) || self.warp_texture.is_none() {
            let size = [WARP_MAP_SIZE, WARP_MAP_SIZE];
            self.warp_texture = Some(
                pipeline
                    .get_or_init(|| WarpMap::new(device))
                    .generate(device, encoder, warp, size),
            );
            self.warp_key = Some(key);
        }
        self.warp_texture.as_ref().unwrap().clone()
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
            MeshInterpolation::Bezier => 2,
        });
        for axis in &mesh.source_axes {
            mix(axis.len() as u64);
            for value in axis {
                mix(value.to_bits() as u64);
            }
        }
        for pair in &mesh.tangents {
            mix(pair.is_some() as u64);
            for p in pair.iter().flatten() {
                mix(p.x.to_bits() as u64);
                mix(p.y.to_bits() as u64);
            }
        }
        for point in &mesh.points {
            mix(u64::from(point.x.to_bits()));
            mix(u64::from(point.y.to_bits()));
        }
    }
    Some(hash)
}
