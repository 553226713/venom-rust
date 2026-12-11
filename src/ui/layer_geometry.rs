use eframe::egui::{Rect, vec2};
use venom::model::{PlacementFit, StageOutput, VisualPlacement};

use crate::scene_geometry::output_rect;

#[derive(Clone, Copy)]
pub struct LayerGeometry {
    pub area: Rect,
    pub clip: Rect,
    pub fit: PlacementFit,
    pub opacity: f32,
}

impl LayerGeometry {
    pub fn new(
        canvas: Rect,
        scale: f32,
        output: Option<&StageOutput>,
        placement: Option<VisualPlacement>,
    ) -> Self {
        let clip = output.map_or(canvas, |output| output_rect(canvas, scale, output));
        placement.map_or(
            Self {
                area: clip,
                clip,
                fit: PlacementFit::Contain,
                opacity: 1.0,
            },
            |placement| Self {
                area: Rect::from_min_size(
                    canvas.min + vec2(placement.x as f32, placement.y as f32) * scale,
                    vec2(placement.width.get() as f32, placement.height.get() as f32) * scale,
                ),
                clip,
                fit: placement.fit,
                opacity: f32::from(placement.opacity) / 100.0,
            },
        )
    }

    pub fn bounds(self) -> Rect {
        self.area.intersect(self.clip)
    }
}
