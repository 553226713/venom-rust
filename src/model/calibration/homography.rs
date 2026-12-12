use super::{CalibrationError, CalibrationPoint};

const EPSILON: f64 = 1.0e-9;

/// A projective mapping between two normalized planes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography {
    matrix: [f64; 9],
}

impl Homography {
    /// Builds the mapping from the unit square's corners
    /// `(0,0), (1,0), (1,1), (0,1)` to `corners` in top-left, top-right,
    /// bottom-right, bottom-left order.
    pub fn from_unit_square(corners: &[CalibrationPoint; 4]) -> Result<Self, CalibrationError> {
        let [top_left, top_right, bottom_right, bottom_left] = *corners;
        if !corners.iter().all(|point| point.is_finite()) {
            return Err(CalibrationError::NonFinite);
        }
        let (x0, y0) = (top_left.x64(), top_left.y64());
        let (x1, y1) = (top_right.x64(), top_right.y64());
        let (x2, y2) = (bottom_right.x64(), bottom_right.y64());
        let (x3, y3) = (bottom_left.x64(), bottom_left.y64());

        let dx1 = x1 - x2;
        let dx2 = x3 - x2;
        let dx3 = x0 - x1 + x2 - x3;
        let dy1 = y1 - y2;
        let dy2 = y3 - y2;
        let dy3 = y0 - y1 + y2 - y3;
        let denominator = dx1 * dy2 - dx2 * dy1;

        let (a, b, c, d, e, f, g, h) = if dx3.abs() <= EPSILON && dy3.abs() <= EPSILON {
            // The quadrilateral is affine (typically a rectangle).
            (x1 - x0, x3 - x0, x0, y1 - y0, y3 - y0, y0, 0.0, 0.0)
        } else {
            if denominator.abs() <= EPSILON {
                return Err(CalibrationError::Singular);
            }
            let g = (dx3 * dy2 - dx2 * dy3) / denominator;
            let h = (dx1 * dy3 - dx3 * dy1) / denominator;
            (
                x1 - x0 + g * x1,
                x3 - x0 + h * x3,
                x0,
                y1 - y0 + g * y1,
                y3 - y0 + h * y3,
                y0,
                g,
                h,
            )
        };
        let homography = Self {
            matrix: [a, b, c, d, e, f, g, h, 1.0],
        };
        if !homography.matrix.iter().all(|value| value.is_finite())
            || homography.determinant().abs() <= EPSILON
        {
            return Err(CalibrationError::Singular);
        }
        Ok(homography)
    }

    pub fn identity() -> Self {
        Self {
            matrix: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }

    pub fn inverse(&self) -> Result<Self, CalibrationError> {
        let [a, b, c, d, e, f, g, h, i] = self.matrix;
        let determinant = self.determinant();
        if determinant.abs() <= EPSILON {
            return Err(CalibrationError::Singular);
        }
        let inverse = 1.0 / determinant;
        Ok(Self {
            matrix: [
                (e * i - f * h) * inverse,
                (c * h - b * i) * inverse,
                (b * f - c * e) * inverse,
                (f * g - d * i) * inverse,
                (a * i - c * g) * inverse,
                (c * d - a * f) * inverse,
                (d * h - e * g) * inverse,
                (b * g - a * h) * inverse,
                (a * e - b * d) * inverse,
            ],
        })
    }

    pub fn map(&self, point: CalibrationPoint) -> Option<CalibrationPoint> {
        let [a, b, c, d, e, f, g, h, i] = self.matrix;
        let x = point.x64();
        let y = point.y64();
        let denominator = g * x + h * y + i;
        if denominator.abs() <= EPSILON {
            return None;
        }
        let mapped = CalibrationPoint::new(
            ((a * x + b * y + c) / denominator) as f32,
            ((d * x + e * y + f) / denominator) as f32,
        );
        mapped.is_finite().then_some(mapped)
    }

    pub fn matrix_f32(&self) -> [f32; 9] {
        self.matrix.map(|value| value as f32)
    }

    fn determinant(&self) -> f64 {
        let [a, b, c, d, e, f, g, h, i] = self.matrix;
        a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    }
}
