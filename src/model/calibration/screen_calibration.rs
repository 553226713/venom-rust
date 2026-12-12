use serde::{Deserialize, Serialize};

use super::{CalibrationError, CalibrationPoint, Homography, MeshWarp, ScreenWarpMode};

const COLLINEAR_EPSILON: f64 = 1.0e-9;
const AREA_EPSILON: f64 = 1.0e-6;

/// Four-corner geometry correction for one logical output.
///
/// Corners are stored in the output's normalized coordinates and run
/// clockwise from the top-left corner. A missing calibration keeps the old
/// direct-crop rendering path, so projects saved before this field existed
/// remain valid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenCalibration {
    #[serde(default)]
    pub mode: ScreenWarpMode,
    pub corners: [CalibrationPoint; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<MeshWarp>,
}

impl ScreenCalibration {
    pub const fn identity() -> Self {
        Self {
            mode: ScreenWarpMode::Corners,
            corners: [
                CalibrationPoint::new(0.0, 0.0),
                CalibrationPoint::new(1.0, 0.0),
                CalibrationPoint::new(1.0, 1.0),
                CalibrationPoint::new(0.0, 1.0),
            ],
            mesh: None,
        }
    }

    pub fn from_corners(corners: [(f32, f32); 4]) -> Self {
        Self {
            mode: ScreenWarpMode::Corners,
            corners: corners.map(|(x, y)| CalibrationPoint::new(x, y)),
            mesh: None,
        }
    }

    pub fn from_mesh(mesh: MeshWarp) -> Self {
        Self {
            mode: ScreenWarpMode::Mesh,
            corners: mesh.corner_points(),
            mesh: Some(mesh),
        }
    }

    pub fn with_mode(&self, mode: ScreenWarpMode) -> Self {
        let mut next = self.clone();
        next.mode = mode;
        match mode {
            ScreenWarpMode::Corners => {
                if let Some(mesh) = &next.mesh {
                    next.corners = mesh.corner_points();
                }
            }
            ScreenWarpMode::Mesh => {
                let mesh = match next.mesh.take() {
                    Some(mesh) if mesh.corner_points() == next.corners => mesh,
                    Some(mesh) => MeshWarp::from_corners(next.corners, mesh.rows, mesh.cols)
                        .with_interpolation(mesh.interpolation),
                    None => MeshWarp::from_corners(next.corners, 3, 3),
                };
                next.corners = mesh.corner_points();
                next.mesh = Some(mesh);
            }
        }
        next
    }

    pub fn mesh_mut(&mut self) -> Option<&mut MeshWarp> {
        self.mesh.as_mut()
    }

    pub fn resize_mesh(&mut self, rows: u8, cols: u8) -> bool {
        if self.mode != ScreenWarpMode::Mesh {
            return false;
        }
        let mesh = self
            .mesh
            .take()
            .unwrap_or_else(|| MeshWarp::identity(rows, cols))
            .resized(rows, cols);
        self.corners = mesh.corner_points();
        self.mesh = Some(mesh);
        true
    }

    pub fn sync_corners_from_mesh(&mut self) -> bool {
        let Some(mesh) = &self.mesh else {
            return false;
        };
        self.corners = mesh.corner_points();
        true
    }

    pub fn is_identity(&self) -> bool {
        match self.mode {
            ScreenWarpMode::Corners => self.corners_are_identity(),
            ScreenWarpMode::Mesh => self.mesh.as_ref().is_some_and(MeshWarp::is_identity),
        }
    }

    /// Validates the four corners as a finite, convex, non-degenerate
    /// quadrilateral. Invalid edits are rejected before they reach playback.
    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.mode == ScreenWarpMode::Mesh {
            return self
                .mesh
                .as_ref()
                .ok_or(CalibrationError::MissingMesh)?
                .validate();
        }
        self.validate_corners()
    }

    /// Cheap per-frame validation used by previews. Cubic surfaces are only
    /// sampled when the edit is committed through [`Self::validate`].
    pub fn validate_geometry(&self) -> Result<(), CalibrationError> {
        if self.mode == ScreenWarpMode::Mesh {
            return self
                .mesh
                .as_ref()
                .ok_or(CalibrationError::MissingMesh)?
                .validate_geometry();
        }
        self.validate_corners()
    }

    fn validate_corners(&self) -> Result<(), CalibrationError> {
        if !self.corners.iter().all(|point| point.is_finite()) {
            return Err(CalibrationError::NonFinite);
        }
        let points = self.corners.map(|point| (point.x64(), point.y64()));
        let area = signed_area(&points);
        if area.abs() <= AREA_EPSILON {
            return Err(CalibrationError::Degenerate);
        }
        let mut direction = 0.0_f64;
        for index in 0..4 {
            let current = points[index];
            let next = points[(index + 1) % 4];
            let after = points[(index + 2) % 4];
            let cross = cross(current, next, after);
            if cross.abs() <= COLLINEAR_EPSILON {
                return Err(CalibrationError::Collinear);
            }
            if direction == 0.0 {
                direction = cross.signum();
            } else if cross.signum() != direction {
                return Err(if opposite_edges_intersect(&points) {
                    CalibrationError::SelfIntersecting
                } else {
                    CalibrationError::NonConvex
                });
            }
        }
        Ok(())
    }

    /// Maps source output coordinates to on-screen calibration coordinates.
    pub fn destination_at(&self, source: CalibrationPoint) -> Option<CalibrationPoint> {
        match self.mode {
            ScreenWarpMode::Corners => self.homography().ok()?.map(source),
            ScreenWarpMode::Mesh => self.mesh.as_ref()?.destination_at(source),
        }
    }

    /// Maps an on-screen calibration coordinate back to the source output.
    pub fn source_at(&self, destination: CalibrationPoint) -> Option<CalibrationPoint> {
        match self.mode {
            ScreenWarpMode::Corners => self.inverse().ok()?.map(destination),
            ScreenWarpMode::Mesh => self.mesh.as_ref()?.source_at(destination),
        }
    }

    pub fn homography(&self) -> Result<Homography, CalibrationError> {
        self.validate_corners()?;
        Homography::from_unit_square(&self.corners)
    }

    pub fn inverse(&self) -> Result<Homography, CalibrationError> {
        self.homography()?.inverse()
    }

    pub fn corners_are_identity(&self) -> bool {
        let identity = Self::identity();
        self.corners
            .iter()
            .zip(identity.corners)
            .all(|(point, expected)| {
                (point.x - expected.x).abs() <= 1.0e-6 && (point.y - expected.y).abs() <= 1.0e-6
            })
    }
}

impl Default for ScreenCalibration {
    fn default() -> Self {
        Self::identity()
    }
}

fn signed_area(points: &[(f64, f64); 4]) -> f64 {
    let mut area = 0.0;
    for index in 0..4 {
        let (x0, y0) = points[index];
        let (x1, y1) = points[(index + 1) % 4];
        area += x0 * y1 - x1 * y0;
    }
    area * 0.5
}

fn cross(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)
}

fn opposite_edges_intersect(points: &[(f64, f64); 4]) -> bool {
    segment_intersects(points[0], points[1], points[2], points[3])
        || segment_intersects(points[1], points[2], points[3], points[0])
}

fn segment_intersects(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let first = cross(a, b, c);
    let second = cross(a, b, d);
    let third = cross(c, d, a);
    let fourth = cross(c, d, b);
    (first * second < -COLLINEAR_EPSILON) && (third * fourth < -COLLINEAR_EPSILON)
}
