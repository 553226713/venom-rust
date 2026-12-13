use serde::{Deserialize, Serialize};

use super::{CalibrationError, CalibrationPoint, MeshInterpolation};

pub const MIN_GRID_SIZE: u8 = 2;
pub const MAX_GRID_SIZE: u8 = 64;
pub const PRESET_GRID_SIZE: u8 = 12;
const AREA_EPSILON: f64 = 1.0e-7;

mod bezier;
mod source_grid;

fn uniform(axes: &[Vec<f32>; 2]) -> bool {
    axes.iter().all(Vec::is_empty)
}

/// A control lattice for 2D mesh warping.
///
/// `points` is row-major and stores destination positions in normalized
/// output coordinates. Empty source axes imply even spacing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshWarp {
    pub rows: u8,
    pub cols: u8,
    #[serde(default)]
    pub interpolation: MeshInterpolation,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tangents: Vec<Option<[CalibrationPoint; 2]>>,
    #[serde(default, skip_serializing_if = "uniform")]
    pub source_axes: [Vec<f32>; 2],
    pub points: Vec<CalibrationPoint>,
}

impl MeshWarp {
    pub fn identity(rows: u8, cols: u8) -> Self {
        let rows = rows.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE);
        let cols = cols.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE);
        let mut points = Vec::with_capacity(usize::from(rows) * usize::from(cols));
        for row in 0..rows {
            for col in 0..cols {
                points.push(CalibrationPoint::new(
                    f32::from(col) / f32::from(cols - 1),
                    f32::from(row) / f32::from(rows - 1),
                ));
            }
        }
        Self {
            rows,
            cols,
            interpolation: MeshInterpolation::Bilinear,
            tangents: Vec::new(),
            source_axes: Default::default(),
            points,
        }
    }

    /// Builds a regular lattice from a four-corner quadrilateral so switching
    /// from `Corners` to `Mesh` keeps the operator's current shape.
    pub fn from_corners(corners: [CalibrationPoint; 4], rows: u8, cols: u8) -> Self {
        let rows = rows.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE);
        let cols = cols.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE);
        let [top_left, top_right, bottom_right, bottom_left] = corners;
        let mut points = Vec::with_capacity(usize::from(rows) * usize::from(cols));
        for row in 0..rows {
            let v = f64::from(row) / f64::from(rows - 1);
            for col in 0..cols {
                let u = f64::from(col) / f64::from(cols - 1);
                let top = lerp_point(top_left, top_right, u);
                let bottom = lerp_point(bottom_left, bottom_right, u);
                points.push(lerp_point(top, bottom, v));
            }
        }
        Self {
            rows,
            cols,
            interpolation: MeshInterpolation::Bilinear,
            tangents: Vec::new(),
            source_axes: Default::default(),
            points,
        }
    }

    /// Resamples the current warp onto a new lattice so resizing the control
    /// grid keeps the operator's existing shape.
    pub fn resized(&self, rows: u8, cols: u8) -> Self {
        let rows = rows.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE);
        let cols = cols.clamp(MIN_GRID_SIZE, MAX_GRID_SIZE);
        if (rows, cols) == (self.rows, self.cols) {
            return self.clone();
        }
        let mut next = Self::identity(rows, cols).with_interpolation(self.interpolation);
        for (axis, count) in [cols, rows].into_iter().enumerate() {
            if count == [self.cols, self.rows][axis] {
                next.source_axes[axis] = self.source_axes[axis].clone();
            } else if !self.source_axes[axis].is_empty() {
                let lines: Vec<_> = (0..count)
                    .map(|i| self.sample_axis(axis, f32::from(i) / f32::from(count - 1)))
                    .collect();
                if lines.windows(2).all(|w| w[1] - w[0] >= 0.001) {
                    next.source_axes[axis] = lines;
                }
            }
        }
        for row in 0..usize::from(rows) {
            for col in 0..usize::from(cols) {
                let source =
                    CalibrationPoint::new(next.source_line(0, col), next.source_line(1, row));
                next.set_point(row, col, self.destination_at(source).unwrap_or(source));
            }
        }
        next
    }

    pub fn with_interpolation(mut self, interpolation: MeshInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    pub fn point(&self, row: usize, col: usize) -> Option<CalibrationPoint> {
        if row >= usize::from(self.rows) || col >= usize::from(self.cols) {
            return None;
        }
        self.points.get(row * usize::from(self.cols) + col).copied()
    }

    pub fn set_point(&mut self, row: usize, col: usize, point: CalibrationPoint) -> bool {
        if row >= usize::from(self.rows) || col >= usize::from(self.cols) {
            return false;
        }
        let index = row * usize::from(self.cols) + col;
        let Some(current) = self.points.get_mut(index) else {
            return false;
        };
        *current = point;
        true
    }

    pub fn corner_points(&self) -> [CalibrationPoint; 4] {
        let last_row = usize::from(self.rows) - 1;
        let last_col = usize::from(self.cols) - 1;
        [
            self.point(0, 0).unwrap_or_default(),
            self.point(0, last_col).unwrap_or_default(),
            self.point(last_row, last_col).unwrap_or_default(),
            self.point(last_row, 0).unwrap_or_default(),
        ]
    }

    /// Maps a source output position to a destination point by evaluating the
    /// piecewise bilinear warp lattice.
    pub fn destination_at(&self, source: CalibrationPoint) -> Option<CalibrationPoint> {
        if !source.is_finite()
            || self.rows < MIN_GRID_SIZE
            || self.cols < MIN_GRID_SIZE
            || self.points.len() != usize::from(self.rows) * usize::from(self.cols)
        {
            return None;
        }
        match self.interpolation {
            MeshInterpolation::Bilinear => self.bilinear_destination_at(source),
            MeshInterpolation::Cubic | MeshInterpolation::Bezier => {
                self.cubic_destination_at(source)
            }
        }
    }

    fn bilinear_destination_at(&self, source: CalibrationPoint) -> Option<CalibrationPoint> {
        let max_col = usize::from(self.cols - 1);
        let max_row = usize::from(self.rows - 1);
        let (col, u) = self.locate(0, source.x64(), max_col)?;
        let (row, v) = self.locate(1, source.y64(), max_row)?;
        let p00 = self.point(row, col)?;
        let p10 = self.point(row, col + 1)?;
        let p01 = self.point(row + 1, col)?;
        let p11 = self.point(row + 1, col + 1)?;
        let top = lerp_point(p00, p10, u);
        let bottom = lerp_point(p01, p11, u);
        Some(lerp_point(top, bottom, v))
    }

    /// Solves the inverse of one piecewise bilinear cell.
    pub fn source_at(&self, destination: CalibrationPoint) -> Option<CalibrationPoint> {
        if !destination.is_finite()
            || self.rows < MIN_GRID_SIZE
            || self.cols < MIN_GRID_SIZE
            || self.points.len() != usize::from(self.rows) * usize::from(self.cols)
        {
            return None;
        }
        match self.interpolation {
            MeshInterpolation::Bilinear => self.bilinear_source_at(destination),
            MeshInterpolation::Cubic | MeshInterpolation::Bezier => {
                self.cubic_source_at(destination)
            }
        }
    }

    fn bilinear_source_at(&self, destination: CalibrationPoint) -> Option<CalibrationPoint> {
        if !destination.is_finite() {
            return None;
        }
        for row in 0..usize::from(self.rows) - 1 {
            for col in 0..usize::from(self.cols) - 1 {
                let p00 = self.point(row, col)?;
                let p10 = self.point(row, col + 1)?;
                let p01 = self.point(row + 1, col)?;
                let p11 = self.point(row + 1, col + 1)?;
                if let Some((u, v)) = inverse_bilinear([p00, p10, p11, p01], destination) {
                    let x = self.source_line(0, col) * (1.0 - u) + self.source_line(0, col + 1) * u;
                    let y = self.source_line(1, row) * (1.0 - v) + self.source_line(1, row + 1) * v;
                    return Some(CalibrationPoint::new(x, y));
                }
            }
        }
        None
    }

    fn cubic_destination_at(&self, source: CalibrationPoint) -> Option<CalibrationPoint> {
        let max_col = usize::from(self.cols - 1);
        let max_row = usize::from(self.rows - 1);
        let (col, u) = self.locate(0, source.x64(), max_col)?;
        let (row, v) = self.locate(1, source.y64(), max_row)?;
        if self.interpolation == MeshInterpolation::Bezier {
            return self.patch(row, col, u, v);
        }
        let columns = [
            col as isize - 1,
            col as isize,
            col as isize + 1,
            col as isize + 2,
        ];
        let rows = [
            row as isize - 1,
            row as isize,
            row as isize + 1,
            row as isize + 2,
        ];
        let horizontal = rows.map(|row| {
            Some(catmull_point(
                [
                    self.lattice_point(row, columns[0])?,
                    self.lattice_point(row, columns[1])?,
                    self.lattice_point(row, columns[2])?,
                    self.lattice_point(row, columns[3])?,
                ],
                u,
            ))
        });
        let [h0, h1, h2, h3] = horizontal;
        Some(catmull_point([h0?, h1?, h2?, h3?], v))
    }

    /// Samples the control lattice outside its bounds by reflecting the edge
    /// points. This keeps a uniform lattice exactly linear at the borders,
    /// which is what operators expect from an untouched "Smooth" mesh.
    fn lattice_point(&self, row: isize, col: isize) -> Option<CalibrationPoint> {
        let max_row = isize::from(self.rows) - 1;
        let max_col = isize::from(self.cols) - 1;
        if row < 0 {
            return Some(reflect(
                self.lattice_point(0, col)?,
                self.lattice_point(1, col)?,
            ));
        }
        if row > max_row {
            return Some(reflect(
                self.lattice_point(max_row, col)?,
                self.lattice_point(max_row - 1, col)?,
            ));
        }
        if col < 0 {
            return Some(reflect(
                self.lattice_point(row, 0)?,
                self.lattice_point(row, 1)?,
            ));
        }
        if col > max_col {
            return Some(reflect(
                self.lattice_point(row, max_col)?,
                self.lattice_point(row, max_col - 1)?,
            ));
        }
        self.point(row as usize, col as usize)
    }

    fn cubic_source_at(&self, destination: CalibrationPoint) -> Option<CalibrationPoint> {
        let mut source = self.bilinear_source_at(destination).unwrap_or(destination);
        for _ in 0..18 {
            let current = self.cubic_destination_at(source)?;
            let error = CalibrationPoint::new(destination.x - current.x, destination.y - current.y);
            if error.x.abs() < 1.0e-6 && error.y.abs() < 1.0e-6 {
                return Some(source);
            }
            let epsilon = 1.0e-4;
            let dx = difference(
                self.cubic_destination_at(CalibrationPoint::new(source.x + epsilon, source.y))?,
                current,
            );
            let dy = difference(
                self.cubic_destination_at(CalibrationPoint::new(source.x, source.y + epsilon))?,
                current,
            );
            let determinant = f64::from(dx.x) * f64::from(dy.y) - f64::from(dx.y) * f64::from(dy.x);
            if determinant.abs() < 1.0e-10 {
                return None;
            }
            let ex = f64::from(error.x);
            let ey = f64::from(error.y);
            // `dx`/`dy` are finite differences over one epsilon step, so the
            // Jacobian is scaled by epsilon. Cancel that scale when solving.
            let scale = f64::from(epsilon);
            source.x +=
                (((f64::from(dy.y) * ex - f64::from(dy.x) * ey) * scale) / determinant) as f32;
            source.y +=
                (((f64::from(dx.x) * ey - f64::from(dx.y) * ex) * scale) / determinant) as f32;
            if !source.is_finite() || source.x.abs() > 2.0 || source.y.abs() > 2.0 {
                return None;
            }
        }
        let residual = difference(self.cubic_destination_at(source)?, destination);
        (residual.x.abs() < 1.0e-3 && residual.y.abs() < 1.0e-3).then_some(source)
    }

    pub fn is_identity(&self) -> bool {
        if !uniform(&self.source_axes)
            || (self.interpolation == MeshInterpolation::Bezier && !self.tangents.is_empty())
        {
            return false;
        }
        let identity = Self::identity(self.rows, self.cols);
        self.points.len() == identity.points.len()
            && self
                .points
                .iter()
                .zip(identity.points)
                .all(|(point, expected)| {
                    (point.x - expected.x).abs() <= 1.0e-6 && (point.y - expected.y).abs() <= 1.0e-6
                })
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        self.validate_geometry()?;
        if self.interpolation != MeshInterpolation::Bilinear {
            self.validate_cubic_surface()?;
        }
        Ok(())
    }

    /// Checks lattice size, finiteness and every cell without sampling the
    /// cubic surface. Interactive previews use this per frame; the full
    /// surface check runs when an edit is committed.
    pub fn validate_geometry(&self) -> Result<(), CalibrationError> {
        if self.rows < MIN_GRID_SIZE
            || self.cols < MIN_GRID_SIZE
            || self.rows > MAX_GRID_SIZE
            || self.cols > MAX_GRID_SIZE
            || self.points.len() != usize::from(self.rows) * usize::from(self.cols)
        {
            return Err(CalibrationError::InvalidMesh);
        }
        if !self.valid_axes()
            || (!self.tangents.is_empty() && self.tangents.len() != self.points.len())
        {
            return Err(CalibrationError::InvalidMesh);
        }
        if !self
            .tangents
            .iter()
            .flatten()
            .flatten()
            .all(|p| p.is_finite())
            || !self.points.iter().all(|point| point.is_finite())
        {
            return Err(CalibrationError::NonFinite);
        }
        let mut direction = 0.0_f64;
        for row in 0..usize::from(self.rows) - 1 {
            for col in 0..usize::from(self.cols) - 1 {
                let p00 = self.point(row, col).ok_or(CalibrationError::InvalidMesh)?;
                let p10 = self
                    .point(row, col + 1)
                    .ok_or(CalibrationError::InvalidMesh)?;
                let p11 = self
                    .point(row + 1, col + 1)
                    .ok_or(CalibrationError::InvalidMesh)?;
                let p01 = self
                    .point(row + 1, col)
                    .ok_or(CalibrationError::InvalidMesh)?;
                let area = quad_area([p00, p10, p11, p01]);
                if area.abs() <= AREA_EPSILON {
                    return Err(CalibrationError::Degenerate);
                }
                let cell = [p00, p10, p11, p01];
                let mut cell_direction = 0.0_f64;
                for index in 0..4 {
                    let a = cell[index];
                    let b = cell[(index + 1) % 4];
                    let c = cell[(index + 2) % 4];
                    let turn = (b.x64() - a.x64()) * (c.y64() - b.y64())
                        - (b.y64() - a.y64()) * (c.x64() - b.x64());
                    if turn.abs() <= AREA_EPSILON {
                        return Err(CalibrationError::Degenerate);
                    }
                    if cell_direction == 0.0 {
                        cell_direction = turn.signum();
                    } else if turn.signum() != cell_direction {
                        return Err(CalibrationError::FoldedMesh);
                    }
                }
                if direction == 0.0 {
                    direction = area.signum();
                } else if area.signum() != direction {
                    return Err(CalibrationError::FoldedMesh);
                }
            }
        }
        Ok(())
    }

    fn validate_cubic_surface(&self) -> Result<(), CalibrationError> {
        let cells = (usize::from(self.rows.max(self.cols)) - 1).max(1);
        // Sample at least twice per cell so dense custom lattices still catch
        // local folds, but cap the total so a 64 × 64 lattice does not stall
        // the commit for hundreds of milliseconds.
        let steps = (cells * 6).clamp(12, 128).max(cells * 2);
        let epsilon = 1.0e-4;
        for row in 0..=steps {
            for col in 0..=steps {
                let source = CalibrationPoint::new(
                    self.sample_axis(0, col as f32 / steps as f32),
                    self.sample_axis(1, row as f32 / steps as f32),
                );
                let current = self
                    .cubic_destination_at(source)
                    .ok_or(CalibrationError::FoldedMesh)?;
                let dx = difference(
                    self.cubic_destination_at(CalibrationPoint::new(source.x + epsilon, source.y))
                        .ok_or(CalibrationError::FoldedMesh)?,
                    current,
                );
                let dy = difference(
                    self.cubic_destination_at(CalibrationPoint::new(source.x, source.y + epsilon))
                        .ok_or(CalibrationError::FoldedMesh)?,
                    current,
                );
                let determinant = (f64::from(dx.x) * f64::from(dy.y)
                    - f64::from(dx.y) * f64::from(dy.x))
                    / f64::from(epsilon).powi(2);
                if !determinant.is_finite() || determinant <= AREA_EPSILON {
                    return Err(CalibrationError::FoldedMesh);
                }
            }
        }
        Ok(())
    }
}

impl Default for MeshWarp {
    fn default() -> Self {
        Self::identity(3, 3)
    }
}

fn cell_axis(position: f64, max_index: usize) -> (usize, f64) {
    if position <= 0.0 {
        (0, position)
    } else if position >= max_index as f64 {
        (max_index - 1, position - (max_index - 1) as f64)
    } else {
        let cell = position.floor() as usize;
        (cell, position - cell as f64)
    }
}

fn lerp_point(a: CalibrationPoint, b: CalibrationPoint, t: f64) -> CalibrationPoint {
    CalibrationPoint::new(
        (a.x64() + (b.x64() - a.x64()) * t) as f32,
        (a.y64() + (b.y64() - a.y64()) * t) as f32,
    )
}

fn difference(a: CalibrationPoint, b: CalibrationPoint) -> CalibrationPoint {
    CalibrationPoint::new(a.x - b.x, a.y - b.y)
}

fn reflect(edge: CalibrationPoint, inner: CalibrationPoint) -> CalibrationPoint {
    CalibrationPoint::new(2.0 * edge.x - inner.x, 2.0 * edge.y - inner.y)
}

fn catmull_point(points: [CalibrationPoint; 4], t: f64) -> CalibrationPoint {
    let value = |axis: fn(CalibrationPoint) -> f32| {
        let [p0, p1, p2, p3] = points.map(|point| f64::from(axis(point)));
        catmull(p0, p1, p2, p3, t) as f32
    };
    CalibrationPoint::new(value(|point| point.x), value(|point| point.y))
}

fn catmull(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    0.5 * (2.0 * p1
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t)
}

fn quad_area(points: [CalibrationPoint; 4]) -> f64 {
    let mut area = 0.0;
    for index in 0..4 {
        let a = points[index];
        let b = points[(index + 1) % 4];
        area += a.x64() * b.y64() - b.x64() * a.y64();
    }
    area * 0.5
}

fn inverse_bilinear(points: [CalibrationPoint; 4], target: CalibrationPoint) -> Option<(f32, f32)> {
    let [p00, p10, p11, p01] = points;
    let (mut u, mut v) = (0.5_f64, 0.5_f64);
    for _ in 0..12 {
        let top = lerp_point(p00, p10, u);
        let bottom = lerp_point(p01, p11, u);
        let current = lerp_point(top, bottom, v);
        let error_x = target.x64() - current.x64();
        let error_y = target.y64() - current.y64();
        if error_x.abs() < 1.0e-7 && error_y.abs() < 1.0e-7 {
            break;
        }
        let dxdu = (p10.x64() - p00.x64()) * (1.0 - v) + (p11.x64() - p01.x64()) * v;
        let dxdv = bottom.x64() - top.x64();
        let dydu = (p10.y64() - p00.y64()) * (1.0 - v) + (p11.y64() - p01.y64()) * v;
        let dydv = bottom.y64() - top.y64();
        let determinant = dxdu * dydv - dxdv * dydu;
        if determinant.abs() < 1.0e-9 {
            return None;
        }
        u += (dydv * error_x - dxdv * error_y) / determinant;
        v += (-dydu * error_x + dxdu * error_y) / determinant;
    }
    let tolerance = 1.0e-4;
    ((-tolerance..=1.0 + tolerance).contains(&u) && (-tolerance..=1.0 + tolerance).contains(&v))
        .then_some((u as f32, v as f32))
}
