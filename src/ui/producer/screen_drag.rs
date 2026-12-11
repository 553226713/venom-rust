use std::num::NonZeroU32;

use eframe::egui::Vec2;
use venom::model::{Stage, StageOutput};

use super::crop_handle::CropHandle;

#[cfg(test)]
mod tests;

pub struct ScreenDrag {
    pub original: StageOutput,
    pub handle: CropHandle,
    pub scale: f32,
}

impl ScreenDrag {
    pub fn crop(&self, stage: &Stage, delta: Vec2, snap: bool) -> StageOutput {
        let delta = delta / self.scale;
        let reach = if snap { 7.0 / self.scale } else { 0.0 };
        let mut screen = self.original.clone();
        let other = stage
            .outputs
            .iter()
            .filter(|screen| screen.id != self.original.id);
        let horizontal = other.clone().map(|screen| (screen.x, screen.width));
        let vertical = other.map(|screen| (screen.y, screen.height));
        let moving = self.handle.x == 0 && self.handle.y == 0;
        (screen.x, screen.width) = adjust_axis(
            (screen.x, screen.width, stage.width),
            (self.handle.x, moving, delta.x),
            horizontal,
            reach,
        );
        (screen.y, screen.height) = adjust_axis(
            (screen.y, screen.height, stage.height),
            (self.handle.y, moving, delta.y),
            vertical,
            reach,
        );
        screen
    }
}

fn adjust_axis(
    axis: (u32, NonZeroU32, NonZeroU32),
    motion: (i8, bool, f32),
    others: impl Iterator<Item = (u32, NonZeroU32)>,
    reach: f32,
) -> (u32, NonZeroU32) {
    let (start, size, limit) = axis;
    let (edge, moving, delta) = motion;
    let shift = delta.round() as i64;
    if shift == 0 || (edge == 0 && !moving) {
        return (start, size);
    }
    let start = i64::from(start);
    let end = start + i64::from(size.get());
    let limit = i64::from(limit.get());
    let (min, max, offsets) = match edge {
        -1 => (-start, end - start - 1, [Some(start), None]),
        1 => (start + 1 - end, limit - end, [Some(end), None]),
        _ => (-start, limit - end, [Some(start), Some(end)]),
    };
    let mut shift = shift.clamp(min, max);
    if reach > 0.0 {
        let boundaries = [0, limit]
            .into_iter()
            .chain(others.flat_map(|(start, size)| {
                let start = i64::from(start);
                [start, start + i64::from(size.get())]
            }));
        if let Some(nearest) = boundaries
            .flat_map(|boundary| {
                offsets
                    .into_iter()
                    .flatten()
                    .map(move |offset| boundary - offset)
            })
            .filter(|candidate| {
                (min..=max).contains(candidate) && (*candidate - shift).abs() as f32 <= reach
            })
            .min_by_key(|candidate| (*candidate - shift).abs())
        {
            shift = nearest;
        }
    }
    let left = if edge <= 0 { start + shift } else { start };
    let right = if edge >= 0 { end + shift } else { end };
    (left as u32, NonZeroU32::new((right - left) as u32).unwrap())
}
