use super::BlendImage;
use eframe::egui_wgpu::wgpu::*;
use std::sync::{Arc, Weak};
use venom::media::VideoFrame;

/// One upload per shared decoded frame. Only idle textures may be overwritten.
#[derive(Default)]
pub(super) struct FramePool {
    entries: Vec<(u8, Weak<VideoFrame>, Arc<TextureView>)>,
}
impl FramePool {
    pub fn acquire(
        &mut self,
        device: &Device,
        queue: &Queue,
        image: &BlendImage,
    ) -> Arc<TextureView> {
        let (tag, frame) = match image {
            BlendImage::Transparent => (0, Weak::new()),
            BlendImage::Pattern => (1, Weak::new()),
            BlendImage::Media(f) => (2, Arc::downgrade(f)),
        };
        let [width, height] = image.size();
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let mut idle = 64 * 1024 * 1024u64;
        self.entries.retain(|(_, _, view)| {
            if Arc::strong_count(view) > 1 {
                return true;
            }
            let t = view.texture();
            let bytes = u64::from(t.width()) * u64::from(t.height()) * 4;
            if bytes > idle {
                return false;
            }
            idle -= bytes;
            true
        });
        if let Some((_, _, view)) = self
            .entries
            .iter()
            .find(|(kind, key, _)| *kind == tag && key.ptr_eq(&frame))
        {
            return view.clone();
        }
        let view = if let Some(index) = self
            .entries
            .iter()
            .position(|(_, _, v)| Arc::strong_count(v) == 1 && v.texture().size() == size)
        {
            self.entries.swap_remove(index).2
        } else {
            let t = device.create_texture(&TextureDescriptor {
                label: Some("shared video frame"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            });
            Arc::new(t.create_view(&Default::default()))
        };
        image.with_pixels(|pixels| {
            queue.write_texture(
                view.texture().as_image_copy(),
                pixels,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: None,
                },
                size,
            )
        });
        self.entries.push((tag, frame, view.clone()));
        view
    }
}
