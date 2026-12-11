use std::num::NonZeroU32;

use eframe::egui::{Pos2, Vec2};
use venom::model::{Stage, VisualPlacement};

use super::crop_handle::CropHandle;

pub struct PlacementDrag {
    pub id: String,
    pub origin: Pos2,
    pub original: VisualPlacement,
    pub handle: CropHandle,
    pub scale: f32,
    pub draft: VisualPlacement,
}

impl PlacementDrag {
    pub fn update(&mut self, point: Pos2, stage: &Stage, snap: bool) {
        let delta = (point - self.origin) / self.scale;
        let moving = self.handle.x == 0 && self.handle.y == 0;
        let mut draft = self.original;
        (draft.x, draft.width) = axis(
            (draft.x, draft.width, stage.width),
            delta.x,
            self.handle.x,
            moving,
            if snap { 6.0 / self.scale } else { 0.0 },
        );
        (draft.y, draft.height) = axis(
            (draft.y, draft.height, stage.height),
            delta.y,
            self.handle.y,
            moving,
            if snap { 6.0 / self.scale } else { 0.0 },
        );
        self.draft = draft;
    }
}

fn axis(
    (start, size, canvas): (i32, NonZeroU32, NonZeroU32),
    delta: f32,
    edge: i8,
    moving: bool,
    reach: f32,
) -> (i32, NonZeroU32) {
    let start_px = i64::from(start);
    let length = i64::from(size.get());
    let end = start_px + length;
    let travel = i64::from(delta.round() as i32);
    if moving {
        let mut proposed = start_px + travel;
        if reach > 0.0 && travel != 0 {
            let extent = i64::from(canvas.get());
            if let Some(aligned) = [0, extent - length, (extent - length) / 2]
                .into_iter()
                .filter(|anchor| (*anchor - proposed).abs() as f32 <= reach)
                .min_by_key(|anchor| (*anchor - proposed).abs())
            {
                proposed = aligned;
            }
        }
        return (clamp_coordinate(proposed), size);
    }
    let (left, right) = match edge {
        -1 => (
            i64::from(clamp_coordinate((start_px + travel).min(end - 1))),
            end,
        ),
        1 => (start_px, (end + travel).max(start_px + 1)),
        _ => (start_px, end),
    };
    (
        clamp_coordinate(left),
        NonZeroU32::new((right - left).clamp(1, i64::from(u32::MAX)) as u32).unwrap(),
    )
}

fn clamp_coordinate(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn geometry_in_pixels(
    origin: Pos2,
    size: Vec2,
    canvas: Pos2,
    scale: f32,
) -> (i32, i32, NonZeroU32, NonZeroU32) {
    let position = (origin - canvas) / scale;
    let size = size / scale;
    (
        position.x.round() as i32,
        position.y.round() as i32,
        NonZeroU32::new(size.x.round() as u32).unwrap_or(NonZeroU32::MIN),
        NonZeroU32::new(size.y.round() as u32).unwrap_or(NonZeroU32::MIN),
    )
}
