use eframe::egui::{self, Color32, Rect, TextureHandle, TextureOptions};
use venom::model::{ColorCorrection, OutputTestPattern};

use crate::{output_warp::OutputWarp, scene_geometry::warped_texture_mesh};

const MAX_DIMENSION: usize = 1024;

#[derive(Default)]
pub struct TestPatternTexture {
    key: Option<(OutputTestPattern, [usize; 2], ColorCorrection)>,
    texture: Option<TextureHandle>,
}

impl TestPatternTexture {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        pattern: OutputTestPattern,
        warp: Option<&OutputWarp>,
        pixels: [usize; 2],
        gain: f32,
        color: ColorCorrection,
    ) {
        if !rect.is_positive() {
            return;
        }
        let size = target_size(pixels);
        let key = (pattern, size, color);
        if self.key != Some(key) || self.texture.is_none() {
            let image = generate(pattern, size, color);
            if let Some(texture) = &mut self.texture {
                texture.set(image, TextureOptions::LINEAR);
            } else {
                self.texture = Some(painter.ctx().load_texture(
                    "output test pattern",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
            self.key = Some(key);
        }
        let Some(texture) = &self.texture else {
            return;
        };
        let clip = painter.clip_rect().intersect(rect);
        if !clip.is_positive() {
            return;
        }
        let painter = painter.with_clip_rect(clip);
        let tint = Color32::WHITE.gamma_multiply(gain);
        if let Some(warp) = warp
            && let Some(mesh) = warped_texture_mesh(texture.id(), rect, tint, warp)
        {
            painter.add(mesh);
            return;
        }
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            tint,
        );
    }
}

pub(crate) fn target_size(pixels: [usize; 2]) -> [usize; 2] {
    let width = pixels[0].max(1);
    let height = pixels[1].max(1);
    if width.max(height) <= MAX_DIMENSION {
        return [width, height];
    }
    let scale = MAX_DIMENSION as f32 / width.max(height) as f32;
    [
        (width as f32 * scale).round().max(16.0) as usize,
        (height as f32 * scale).round().max(16.0) as usize,
    ]
}

pub(crate) fn generate(
    pattern: OutputTestPattern,
    size: [usize; 2],
    color: ColorCorrection,
) -> egui::ColorImage {
    let mut canvas = Canvas::new(size);
    canvas.fill(Color32::BLACK);
    match pattern {
        OutputTestPattern::Grid => grid(&mut canvas),
        OutputTestPattern::Crosshair => crosshair(&mut canvas),
        OutputTestPattern::ColorBars => color_bars(&mut canvas),
        OutputTestPattern::Black => canvas.fill(Color32::BLACK),
        OutputTestPattern::White => canvas.fill(Color32::WHITE),
        OutputTestPattern::GraySteps => gray_steps(&mut canvas),
        OutputTestPattern::GrayGradient => gray_gradient(&mut canvas),
        OutputTestPattern::Checkerboard => checkerboard(&mut canvas),
    }
    canvas.into_image(color)
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<Color32>,
}

impl Canvas {
    fn new([width, height]: [usize; 2]) -> Self {
        Self {
            width,
            height,
            pixels: vec![Color32::BLACK; width * height],
        }
    }

    fn fill(&mut self, color: Color32) {
        self.pixels.fill(color);
    }

    fn set(&mut self, x: i32, y: i32, color: Color32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        self.pixels[y as usize * self.width + x as usize] = color;
    }

    fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color32) {
        let left = x.round().max(0.0) as i32;
        let top = y.round().max(0.0) as i32;
        let right = (x + width).round().min(self.width as f32) as i32;
        let bottom = (y + height).round().min(self.height as f32) as i32;
        for py in top..bottom {
            for px in left..right {
                self.set(px, py, color);
            }
        }
    }

    fn line(&mut self, from: egui::Pos2, to: egui::Pos2, thickness: f32, color: Color32) {
        let dx = to.x - from.x;
        let dy = to.y - from.y;
        let length = (dx * dx + dy * dy).sqrt();
        let steps = length.ceil().max(1.0) as i32;
        let radius = (thickness * 0.5).max(0.5);
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let x = from.x + dx * t;
            let y = from.y + dy * t;
            let reach = radius.ceil() as i32;
            for oy in -reach..=reach {
                for ox in -reach..=reach {
                    if (ox * ox + oy * oy) as f32 <= radius * radius + 0.5 {
                        self.set(x as i32 + ox, y as i32 + oy, color);
                    }
                }
            }
        }
    }

    fn circle(&mut self, center: egui::Pos2, radius: f32, thickness: f32, color: Color32) {
        let steps = (radius * 8.0).ceil().max(24.0) as usize;
        let mut previous = egui::pos2(center.x + radius, center.y);
        for step in 1..=steps {
            let angle = std::f32::consts::TAU * step as f32 / steps as f32;
            let next = egui::pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            );
            self.line(previous, next, thickness, color);
            previous = next;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn dashed_rect(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        dash: f32,
        gap: f32,
        thickness: f32,
        color: Color32,
    ) {
        let mut offset = 0.0;
        while offset < width {
            let end = (offset + dash).min(width);
            self.line(
                egui::pos2(x + offset, y),
                egui::pos2(x + end, y),
                thickness,
                color,
            );
            self.line(
                egui::pos2(x + offset, y + height),
                egui::pos2(x + end, y + height),
                thickness,
                color,
            );
            offset += dash + gap;
        }
        let mut offset = 0.0;
        while offset < height {
            let end = (offset + dash).min(height);
            self.line(
                egui::pos2(x, y + offset),
                egui::pos2(x, y + end),
                thickness,
                color,
            );
            self.line(
                egui::pos2(x + width, y + offset),
                egui::pos2(x + width, y + end),
                thickness,
                color,
            );
            offset += dash + gap;
        }
    }

    fn into_image(self, color: ColorCorrection) -> egui::ColorImage {
        let lut = color.channel_lut();
        let pixels = if color == ColorCorrection::neutral() {
            self.pixels
        } else {
            self.pixels
                .into_iter()
                .map(|pixel| {
                    if pixel.a() == 0 {
                        pixel
                    } else {
                        Color32::from_rgba_premultiplied(
                            lut[0][usize::from(pixel.r())],
                            lut[1][usize::from(pixel.g())],
                            lut[2][usize::from(pixel.b())],
                            pixel.a(),
                        )
                    }
                })
                .collect()
        };
        egui::ColorImage::new([self.width, self.height], pixels)
    }
}

fn grid(canvas: &mut Canvas) {
    let width = canvas.width as f32;
    let height = canvas.height as f32;
    let grid_step = width.max(height) / 16.0;
    let dark = Color32::from_rgb(80, 80, 80);
    let mut x = grid_step;
    while x < width {
        canvas.line(egui::pos2(x, 0.0), egui::pos2(x, height), 2.0, dark);
        x += grid_step;
    }
    let mut y = grid_step;
    while y < height {
        canvas.line(egui::pos2(0.0, y), egui::pos2(width, y), 2.0, dark);
        y += grid_step;
    }
    for border in [0.0, 1.0] {
        canvas.line(
            egui::pos2(border, 0.0),
            egui::pos2(border, height),
            1.0,
            Color32::WHITE,
        );
        canvas.line(
            egui::pos2(width - border, 0.0),
            egui::pos2(width - border, height),
            1.0,
            Color32::WHITE,
        );
        canvas.line(
            egui::pos2(0.0, border),
            egui::pos2(width, border),
            1.0,
            Color32::WHITE,
        );
        canvas.line(
            egui::pos2(0.0, height - border),
            egui::pos2(width, height - border),
            1.0,
            Color32::WHITE,
        );
    }
    let center = egui::pos2(width * 0.5, height * 0.5);
    canvas.line(
        egui::pos2(center.x, 0.0),
        egui::pos2(center.x, height),
        1.0,
        Color32::RED,
    );
    canvas.line(
        egui::pos2(0.0, center.y),
        egui::pos2(width, center.y),
        1.0,
        Color32::RED,
    );
    canvas.circle(center, width.min(height) / 8.0, 1.5, Color32::WHITE);
    let marker = grid_step * 2.0;
    let green = Color32::GREEN;
    for (x, y, sx, sy) in [
        (0.0, 0.0, 1.0, 1.0),
        (width, 0.0, -1.0, 1.0),
        (0.0, height, 1.0, -1.0),
        (width, height, -1.0, -1.0),
    ] {
        canvas.line(egui::pos2(x, y), egui::pos2(x + sx * marker, y), 2.0, green);
        canvas.line(egui::pos2(x, y), egui::pos2(x, y + sy * marker), 2.0, green);
    }
    canvas.dashed_rect(
        width * 0.05,
        height * 0.05,
        width * 0.9,
        height * 0.9,
        width / 80.0,
        width / 160.0,
        1.0,
        Color32::from_rgb(0, 128, 255),
    );
}

fn crosshair(canvas: &mut Canvas) {
    let width = canvas.width as f32;
    let height = canvas.height as f32;
    let center = egui::pos2(width * 0.5, height * 0.5);
    let gray = Color32::from_rgb(120, 120, 120);
    canvas.line(
        egui::pos2(center.x, 0.0),
        egui::pos2(center.x, height),
        1.0,
        Color32::WHITE,
    );
    canvas.line(
        egui::pos2(0.0, center.y),
        egui::pos2(width, center.y),
        1.0,
        Color32::WHITE,
    );
    let radius = width.min(height) * 0.35;
    for step in 1..=5 {
        canvas.circle(center, radius * step as f32 / 5.0, 1.0, gray);
    }
    canvas.circle(center, 4.0, 3.0, Color32::RED);
    for border in [0.0, 1.0] {
        canvas.line(
            egui::pos2(border, 0.0),
            egui::pos2(border, height),
            1.0,
            Color32::WHITE,
        );
        canvas.line(
            egui::pos2(width - border, 0.0),
            egui::pos2(width - border, height),
            1.0,
            Color32::WHITE,
        );
        canvas.line(
            egui::pos2(0.0, border),
            egui::pos2(width, border),
            1.0,
            Color32::WHITE,
        );
        canvas.line(
            egui::pos2(0.0, height - border),
            egui::pos2(width, height - border),
            1.0,
            Color32::WHITE,
        );
    }
}

fn color_bars(canvas: &mut Canvas) {
    let width = canvas.width as f32;
    let height = canvas.height as f32;
    let colors = [
        Color32::WHITE,
        Color32::YELLOW,
        Color32::CYAN,
        Color32::GREEN,
        Color32::MAGENTA,
        Color32::RED,
        Color32::BLUE,
        Color32::BLACK,
    ];
    let bar = width / colors.len() as f32;
    let top_height = height * 0.67;
    for (index, color) in colors.into_iter().enumerate() {
        canvas.rect(index as f32 * bar, 0.0, bar + 1.0, top_height, color);
    }
    let middle = [
        Color32::BLUE,
        Color32::BLACK,
        Color32::MAGENTA,
        Color32::BLACK,
        Color32::CYAN,
        Color32::BLACK,
        Color32::WHITE,
    ];
    let middle_bar = width / middle.len() as f32;
    let middle_height = height * 0.08;
    for (index, color) in middle.into_iter().enumerate() {
        canvas.rect(
            index as f32 * middle_bar,
            top_height,
            middle_bar + 1.0,
            middle_height,
            color,
        );
    }
    let bottom_top = top_height + middle_height;
    for x in 0..canvas.width {
        let value = (x as f32 / width * 255.0).round() as u8;
        canvas.rect(
            x as f32,
            bottom_top,
            1.0,
            height - bottom_top,
            Color32::from_gray(value),
        );
    }
}

fn gray_steps(canvas: &mut Canvas) {
    let steps = 16;
    let bar = canvas.width as f32 / steps as f32;
    for step in 0..steps {
        let value = (step as f32 / (steps - 1) as f32 * 255.0).round() as u8;
        canvas.rect(
            step as f32 * bar,
            0.0,
            bar + 1.0,
            canvas.height as f32,
            Color32::from_gray(value),
        );
    }
}

fn gray_gradient(canvas: &mut Canvas) {
    for x in 0..canvas.width {
        let value = (x as f32 / canvas.width.max(1) as f32 * 255.0).round() as u8;
        canvas.rect(
            x as f32,
            0.0,
            1.0,
            canvas.height as f32,
            Color32::from_gray(value),
        );
    }
}

fn checkerboard(canvas: &mut Canvas) {
    let cell = (canvas.width.max(canvas.height) / 16).max(8);
    for y in (0..canvas.height).step_by(cell) {
        for x in (0..canvas.width).step_by(cell) {
            let white = (x / cell + y / cell).is_multiple_of(2);
            canvas.rect(
                x as f32,
                y as f32,
                cell as f32,
                cell as f32,
                if white {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_calibration_pattern_is_an_opaque_replacement() {
        for pattern in [
            OutputTestPattern::Grid,
            OutputTestPattern::Crosshair,
            OutputTestPattern::ColorBars,
            OutputTestPattern::White,
            OutputTestPattern::Black,
            OutputTestPattern::GraySteps,
            OutputTestPattern::GrayGradient,
            OutputTestPattern::Checkerboard,
        ] {
            let image = generate(pattern, [64, 48], ColorCorrection::neutral());
            assert!(
                image.pixels().iter().all(|pixel| pixel.a() == 255),
                "{pattern:?}"
            );
        }
    }
}
