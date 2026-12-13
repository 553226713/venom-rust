use eframe::egui_wgpu::wgpu::*;
use venom::model::ProjectionShape;

use crate::shape_mask::{rasterize, resolution};

/// Combined alpha of one output's projection masks, resolved in output space.
#[derive(Default)]
pub(super) struct OutputMaskTexture {
    key: Option<(Vec<ProjectionShape>, [usize; 2])>,
    texture: Option<Texture>,
}

impl OutputMaskTexture {
    pub(super) fn view(
        &mut self,
        device: &Device,
        queue: &Queue,
        masks: &[ProjectionShape],
        pixels: [usize; 2],
    ) -> TextureView {
        let masks: Vec<_> = masks
            .iter()
            .filter(|shape| shape.visible)
            .cloned()
            .collect();
        let same = self
            .key
            .as_ref()
            .is_some_and(|(old, size)| *size == pixels && *old == masks);
        if self.texture.is_none() || !same {
            let (size, alpha) = if masks.is_empty() {
                ([1, 1], vec![255])
            } else {
                let size = resolution(pixels, 4096);
                (size, resolve(&masks, size, pixels))
            };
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
                    label: Some("projected output mask"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::R8Unorm,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                }));
            }
            queue.write_texture(
                self.texture.as_ref().unwrap().as_image_copy(),
                &alpha,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(extent.width),
                    rows_per_image: None,
                },
                extent,
            );
            self.key = Some((masks, pixels));
        }
        self.texture
            .as_ref()
            .unwrap()
            .create_view(&Default::default())
    }
}

fn resolve(masks: &[ProjectionShape], size: [usize; 2], pixels: [usize; 2]) -> Vec<u8> {
    let area = size[0] * size[1];
    let has_keep = masks.iter().any(|shape| shape.keep_inside);
    let mut keep = vec![if has_keep { 0 } else { 255 }; area];
    let mut block = vec![0; area];
    for shape in masks {
        let layer = rasterize(shape, size, [ProjectionShape::OUTPUT_UNITS; 2], pixels);
        let target = if shape.keep_inside {
            &mut keep
        } else {
            &mut block
        };
        for (value, alpha) in target.iter_mut().zip(layer) {
            *value = alpha.max(*value);
        }
    }
    keep.into_iter()
        .zip(block)
        .map(|(keep, block)| ((u16::from(keep) * (255 - u16::from(block)) + 127) / 255) as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use venom::model::{BezierNode, Outline};

    fn band(start: i32, end: i32, keep_inside: bool) -> ProjectionShape {
        let contour = [[start, 0], [end, 0], [end, 10000], [start, 10000]]
            .into_iter()
            .map(BezierNode::corner)
            .collect();
        ProjectionShape {
            id: "mask".into(),
            name: "Mask".into(),
            outline: Outline {
                contours: vec![contour],
            },
            feather: 0,
            locked: false,
            keep_inside,
            visible: true,
        }
    }

    #[test]
    fn keep_and_block_masks_combine_in_output_space() {
        let size = [8, 8];
        let keep = resolve(&[band(0, 5000, true)], size, size);
        assert_eq!(keep[4 * 8 + 1], 255);
        assert_eq!(keep[4 * 8 + 6], 0);
        let block = resolve(&[band(0, 5000, false)], size, size);
        assert_eq!(block[4 * 8 + 1], 0);
        assert_eq!(block[4 * 8 + 6], 255);
        let both = resolve(&[band(0, 5000, true), band(2500, 3750, false)], size, size);
        assert_eq!(both[4 * 8 + 1], 255);
        assert_eq!(both[4 * 8 + 2], 0);
        assert_eq!(both[4 * 8 + 6], 0);
    }
}
