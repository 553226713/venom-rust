use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};
use venom::model::{
    CalibrationPoint, MeshInterpolation, ScreenCalibration, ScreenWarpMode, StageOutput,
};

use super::{calibration_handle::CalibrationHandle, output_warp::OutputWarp};

/// Draws corner/mesh handles and the guide lattice on the Layout canvas.
pub fn draw(painter: &egui::Painter, rect: Rect, output: &StageOutput, color: Color32) {
    let Some(calibration) = output.calibration.as_ref() else {
        return;
    };
    let handles: Vec<_> = match calibration.mode {
        ScreenWarpMode::Corners => CalibrationHandle::CORNERS.to_vec(),
        ScreenWarpMode::Mesh => calibration.mesh.as_ref().map_or_else(Vec::new, |mesh| {
            (0..usize::from(mesh.rows))
                .flat_map(|row| {
                    (0..usize::from(mesh.cols)).map(move |col| CalibrationHandle::Mesh { row, col })
                })
                .collect()
        }),
    };
    let points: Vec<_> = handles
        .iter()
        .filter_map(|handle| handle.position(rect, calibration))
        .collect();
    match calibration.mode {
        ScreenWarpMode::Corners => {
            painter.add(egui::Shape::closed_line(
                points.clone(),
                Stroke::new(2.0, color),
            ));
            draw_corner_guides(painter, rect, output, color);
        }
        ScreenWarpMode::Mesh => draw_mesh_grid(painter, rect, calibration, color),
    }
    let (rows, cols) = calibration.mesh.as_ref().map_or((2, 2), |mesh| {
        (usize::from(mesh.rows), usize::from(mesh.cols))
    });
    let dense = rows * cols > 256;
    for (index, handle) in handles.iter().enumerate() {
        let Some(point) = points.get(index).copied() else {
            continue;
        };
        let radius = if handle.is_mesh_corner(rows, cols) {
            5.0
        } else if handle.is_mesh_edge(rows, cols) {
            4.0
        } else {
            3.0
        };
        if dense {
            let size = if handle.is_mesh_corner(rows, cols) {
                4.0
            } else {
                2.5
            };
            painter.rect_filled(Rect::from_center_size(point, vec2(size, size)), 0, color);
        } else {
            painter.circle_filled(point, radius, color);
            painter.circle_stroke(point, radius + 1.5, Stroke::new(1.0, Color32::BLACK));
        }
    }
}

fn draw_corner_guides(painter: &egui::Painter, rect: Rect, output: &StageOutput, color: Color32) {
    let Some(warp) = OutputWarp::new(output, rect) else {
        return;
    };
    for step in 1..4 {
        let fraction = step as f32 / 4.0;
        let vertical = [
            pos2(rect.left() + rect.width() * fraction, rect.top()),
            pos2(rect.left() + rect.width() * fraction, rect.bottom()),
        ];
        let horizontal = [
            pos2(rect.left(), rect.top() + rect.height() * fraction),
            pos2(rect.right(), rect.top() + rect.height() * fraction),
        ];
        for segment in [vertical, horizontal] {
            if let (Some(start), Some(end)) =
                (warp.map_source(segment[0]), warp.map_source(segment[1]))
            {
                painter.line_segment([start, end], Stroke::new(1.0, color.linear_multiply(0.55)));
            }
        }
    }
}

/// Draws the control lattice as it actually renders: straight cell edges for
/// `Linear`, sampled curves for `Smooth`. Seeing the curved guides while
/// dragging keeps operators from mistaking a smooth mesh for a flat one.
fn draw_mesh_grid(
    painter: &egui::Painter,
    rect: Rect,
    calibration: &ScreenCalibration,
    color: Color32,
) {
    let Some(mesh) = calibration.mesh.as_ref() else {
        return;
    };
    let rows = usize::from(mesh.rows);
    let cols = usize::from(mesh.cols);
    let cells = rows.max(cols).saturating_sub(1);
    let per_cell = match mesh.interpolation {
        MeshInterpolation::Bilinear => 1,
        MeshInterpolation::Cubic if cells <= 12 => 8,
        MeshInterpolation::Cubic if cells <= 32 => 4,
        MeshInterpolation::Cubic => 1,
    };
    let stroke = Stroke::new(1.0, color.linear_multiply(0.5));
    for row in 0..rows {
        let v = row as f32 / (rows - 1) as f32;
        let segments = (cols - 1) * per_cell;
        let line: Vec<_> = (0..=segments)
            .filter_map(|step| {
                let u = step as f32 / segments as f32;
                calibration
                    .destination_at(CalibrationPoint::new(u, v))
                    .filter(|point| point.is_finite())
                    .map(|point| rect.min + vec2(point.x * rect.width(), point.y * rect.height()))
            })
            .collect();
        if line.len() == segments + 1 {
            painter.add(egui::Shape::line(line, stroke));
        }
    }
    for col in 0..cols {
        let u = col as f32 / (cols - 1) as f32;
        let segments = (rows - 1) * per_cell;
        let line: Vec<_> = (0..=segments)
            .filter_map(|step| {
                let v = step as f32 / segments as f32;
                calibration
                    .destination_at(CalibrationPoint::new(u, v))
                    .filter(|point| point.is_finite())
                    .map(|point| rect.min + vec2(point.x * rect.width(), point.y * rect.height()))
            })
            .collect();
        if line.len() == segments + 1 {
            painter.add(egui::Shape::line(line, stroke));
        }
    }
}
