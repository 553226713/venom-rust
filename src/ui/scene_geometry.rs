use eframe::egui::{self, Align2, Color32, Rect, Vec2, pos2, vec2};
use venom::model::{PlacementFit, Stage, StageOutput};

pub fn output_rect(canvas: Rect, scale: f32, output: &StageOutput) -> Rect {
    Rect::from_min_size(
        canvas.min + vec2(output.x as f32, output.y as f32) * scale,
        vec2(output.width.get() as f32, output.height.get() as f32) * scale,
    )
}

pub fn fit_stage(viewport: Rect, stage: &Stage, output: Option<&StageOutput>) -> (Rect, Rect, f32) {
    let stage_size = vec2(stage.width.get() as f32, stage.height.get() as f32);
    let size = output.map_or(stage_size, |output| {
        vec2(output.width.get() as f32, output.height.get() as f32)
    });
    let scale = (viewport.width() / size.x).min(viewport.height() / size.y);
    let view = Rect::from_center_size(viewport.center(), size * scale);
    let offset = output.map_or(egui::Vec2::ZERO, |output| {
        vec2(output.x as f32, output.y as f32) * scale
    });
    let canvas = Rect::from_min_size(view.min - offset, stage_size * scale);
    (canvas, view, scale)
}

pub fn fitted_rect(area: Rect, source: Vec2, fit: PlacementFit) -> Rect {
    let ratios = area.size() / source;
    let factor = match fit {
        PlacementFit::Contain => ratios.x.min(ratios.y),
        PlacementFit::Cover => ratios.x.max(ratios.y),
        PlacementFit::Stretch => return area,
    };
    Align2::CENTER_CENTER.align_size_within_rect(source * factor, area)
}

pub const PATTERN_COLORS: [Color32; 8] = [
    Color32::WHITE,
    Color32::YELLOW,
    Color32::from_rgb(0, 255, 255),
    Color32::GREEN,
    Color32::from_rgb(255, 0, 255),
    Color32::RED,
    Color32::BLUE,
    Color32::BLACK,
];

#[allow(dead_code)]
pub fn draw_pattern(painter: &egui::Painter, rect: Rect, gain: f32) {
    for (index, color) in PATTERN_COLORS.into_iter().enumerate() {
        let width = rect.width() / PATTERN_COLORS.len() as f32;
        let bar = Rect::from_min_size(
            pos2(rect.left() + index as f32 * width, rect.top()),
            vec2(width, rect.height()),
        );
        painter.rect_filled(bar, 0, color.gamma_multiply(gain));
    }
}

pub fn warped_texture_mesh(
    texture: egui::TextureId,
    image: Rect,
    color: Color32,
    warp: &crate::output_warp::OutputWarp,
) -> Option<egui::Mesh> {
    if !image.is_positive() {
        return None;
    }
    let steps = ((image.width().max(image.height()) / 32.0).ceil() as usize)
        .max(warp.subdivision_hint())
        .clamp(8, 96);
    let [xs, ys] = warp.sample_grid(image, steps);
    if xs.len() < 2 || ys.len() < 2 {
        return Some(egui::Mesh::with_texture(texture));
    }
    let mut points = Vec::with_capacity(xs.len() * ys.len());
    for &y in &ys {
        for &x in &xs {
            let uv = vec2(x, y);
            let source = pos2(
                image.left() + uv.x * image.width(),
                image.top() + uv.y * image.height(),
            );
            points.push((warp.map_source(source)?, uv));
        }
    }
    let mut mesh = egui::Mesh::with_texture(texture);
    for (position, uv) in points {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: position,
            uv: pos2(uv.x, uv.y),
            color,
        });
    }
    let width = xs.len();
    for row in 0..ys.len() - 1 {
        for column in 0..width - 1 {
            let top_left = (row * width + column) as u32;
            let top_right = top_left + 1;
            let bottom_left = ((row + 1) * width + column) as u32;
            let bottom_right = bottom_left + 1;
            mesh.indices
                .extend_from_slice(&[top_left, top_right, bottom_right]);
            mesh.indices
                .extend_from_slice(&[top_left, bottom_right, bottom_left]);
        }
    }
    Some(mesh)
}
