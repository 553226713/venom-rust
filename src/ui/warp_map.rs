use venom::model::{CalibrationPoint, MeshInterpolation};

use crate::output_warp::OutputWarp;

pub const WARP_MAP_SIZE: u32 = 512;

pub struct WarpMap {
    pub size: [u32; 2],
    pub data: Vec<u8>,
}

impl WarpMap {
    pub fn generate(warp: &OutputWarp, size: [u32; 2]) -> Self {
        let width = size[0].max(1);
        let height = size[1].max(1);
        let mut data = vec![0_u8; width as usize * height as usize * 4];
        if warp.is_mesh() {
            generate_mesh(warp, width, height, &mut data);
        } else {
            generate_corners(warp, width, height, &mut data);
        }
        Self { size, data }
    }
}

fn write_sample(data: &mut [u8], offset: usize, source: CalibrationPoint) {
    let (x, y) = if source.is_finite() {
        (source.x, source.y)
    } else {
        (-1.0, -1.0)
    };
    data[offset..offset + 2].copy_from_slice(&f32_to_f16(x).to_le_bytes());
    data[offset + 2..offset + 4].copy_from_slice(&f32_to_f16(y).to_le_bytes());
}

fn generate_corners(warp: &OutputWarp, width: u32, height: u32, data: &mut [u8]) {
    for y in 0..height {
        for x in 0..width {
            let destination = CalibrationPoint::new(
                (x as f32 + 0.5) / width as f32,
                (y as f32 + 0.5) / height as f32,
            );
            let source = warp
                .source(destination)
                .unwrap_or(CalibrationPoint::new(-1.0, -1.0));
            let offset = (y as usize * width as usize + x as usize) * 4;
            write_sample(data, offset, source);
        }
    }
}

fn generate_mesh(warp: &OutputWarp, width: u32, height: u32, data: &mut [u8]) {
    for offset in (0..data.len()).step_by(4) {
        write_sample(data, offset, CalibrationPoint::new(-1.0, -1.0));
    }
    let Some(mesh) = warp
        .calibration()
        .and_then(|calibration| calibration.mesh.as_ref())
    else {
        return;
    };
    let per_cell = match mesh.interpolation {
        MeshInterpolation::Bilinear => 12,
        MeshInterpolation::Cubic => 24,
    };
    let steps = (usize::from(mesh.rows.max(mesh.cols)) - 1) * per_cell;
    let steps = steps.clamp(48, 160);
    let stride = steps + 1;
    let source_at = |row: usize, col: usize| {
        CalibrationPoint::new(col as f32 / steps as f32, row as f32 / steps as f32)
    };
    let mut destinations = vec![None; stride * stride];
    for row in 0..stride {
        for col in 0..stride {
            destinations[row * stride + col] = warp.destination_point(source_at(row, col));
        }
    }
    for row in 0..steps {
        for col in 0..steps {
            let top_left = row * stride + col;
            let top_right = top_left + 1;
            let bottom_left = (row + 1) * stride + col;
            let bottom_right = bottom_left + 1;
            let [Some(d00), Some(d10), Some(d01), Some(d11)] = [
                destinations[top_left],
                destinations[top_right],
                destinations[bottom_left],
                destinations[bottom_right],
            ] else {
                continue;
            };
            rasterize_triangle(
                [d00, d10, d11],
                [
                    source_at(row, col),
                    source_at(row, col + 1),
                    source_at(row + 1, col + 1),
                ],
                width,
                height,
                data,
            );
            rasterize_triangle(
                [d00, d11, d01],
                [
                    source_at(row, col),
                    source_at(row + 1, col + 1),
                    source_at(row + 1, col),
                ],
                width,
                height,
                data,
            );
        }
    }
}

fn rasterize_triangle(
    destination: [CalibrationPoint; 3],
    source: [CalibrationPoint; 3],
    width: u32,
    height: u32,
    data: &mut [u8],
) {
    let points = destination.map(|point| {
        (
            f64::from(point.x) * f64::from(width) - 0.5,
            f64::from(point.y) * f64::from(height) - 0.5,
        )
    });
    let min_x = points
        .iter()
        .map(|point| point.0)
        .fold(f64::INFINITY, f64::min)
        .floor()
        .max(0.0) as i32;
    let max_x = points
        .iter()
        .map(|point| point.0)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil()
        .min(f64::from(width - 1)) as i32;
    let min_y = points
        .iter()
        .map(|point| point.1)
        .fold(f64::INFINITY, f64::min)
        .floor()
        .max(0.0) as i32;
    let max_y = points
        .iter()
        .map(|point| point.1)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil()
        .min(f64::from(height - 1)) as i32;
    let denominator = (points[1].1 - points[2].1) * (points[0].0 - points[2].0)
        + (points[2].0 - points[1].0) * (points[0].1 - points[2].1);
    if denominator.abs() < 1.0e-9 {
        return;
    }
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = f64::from(x);
            let py = f64::from(y);
            let u = ((points[1].1 - points[2].1) * (px - points[2].0)
                + (points[2].0 - points[1].0) * (py - points[2].1))
                / denominator;
            let v = ((points[2].1 - points[0].1) * (px - points[2].0)
                + (points[0].0 - points[2].0) * (py - points[2].1))
                / denominator;
            let w = 1.0 - u - v;
            let tolerance = -1.0e-4;
            if u < tolerance || v < tolerance || w < tolerance {
                continue;
            }
            let source_point = CalibrationPoint::new(
                (u * f64::from(source[0].x)
                    + v * f64::from(source[1].x)
                    + w * f64::from(source[2].x)) as f32,
                (u * f64::from(source[0].y)
                    + v * f64::from(source[1].y)
                    + w * f64::from(source[2].y)) as f32,
            );
            let offset = (y as usize * width as usize + x as usize) * 4;
            write_sample(data, offset, source_point);
        }
    }
}

fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    if exponent <= 0 {
        if exponent < -10 {
            return sign;
        }
        let mantissa = (mantissa | 0x80_0000) >> (1 - exponent);
        return sign | ((mantissa + 0x1000) >> 13) as u16;
    }
    if exponent >= 31 {
        return sign | 0x7c00;
    }
    sign | ((exponent as u16) << 10) | ((mantissa >> 13) as u16)
}
