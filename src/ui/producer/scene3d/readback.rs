use crate::gpu_scene::Gpu;
use eframe::{egui, egui_wgpu::wgpu::*};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// At most one small asynchronous transfer per interaction or selection update.
pub(super) struct Readback<const N: usize>(Receiver<[u32; N]>);
impl<const N: usize> Readback<N> {
    pub fn submit(
        g: &Gpu,
        mut encoder: CommandEncoder,
        copy: impl FnOnce(&mut CommandEncoder, &Buffer),
    ) -> Self {
        let buffer = g.device.create_buffer(&BufferDescriptor {
            label: Some("scene readback"),
            size: N as u64 * 4,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        copy(&mut encoder, &buffer);
        g.queue.submit([encoder.finish()]);
        let (tx, rx) = mpsc::channel();
        let result = buffer.clone();
        buffer.slice(..).map_async(MapMode::Read, move |ok| {
            if ok.is_ok()
                && let Ok(bytes) = result.slice(..).get_mapped_range()
            {
                let mut words = [0; N];
                bytemuck::cast_slice_mut(&mut words).copy_from_slice(&bytes);
                let _ = tx.send(words);
            }
        });
        Self(rx)
    }
    pub fn poll(&self, g: &Gpu, ctx: &egui::Context) -> Option<[u32; N]> {
        let _ = g.device.poll(PollType::Poll);
        match self.0.try_recv() {
            Ok(words) => Some(words),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint();
                None
            }
            Err(TryRecvError::Disconnected) => Some([0; N]),
        }
    }
}
