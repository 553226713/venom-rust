use std::sync::Arc;

use eframe::egui::{self, Color32};
use venom::{media::VideoFrame, model::PlacementFit};

use super::frame_texture::FrameTexture;

#[derive(Default)]
pub struct VideoPreview {
    texture: FrameTexture,
}

impl VideoPreview {
    pub fn draw(&mut self, ui: &mut egui::Ui, frame: &Arc<VideoFrame>) {
        let (area, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, Color32::BLACK);
        self.texture
            .draw_fitted(&painter, area, frame, 1.0, PlacementFit::Contain);
    }
}
