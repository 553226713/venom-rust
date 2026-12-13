use super::{CalibrationPoint as Point, MeshWarp};

impl MeshWarp {
    /// Two outgoing Bézier offsets. Incoming controls mirror them around the knot.
    pub fn handles(&self, row: usize, col: usize) -> Option<[Point; 2]> {
        self.point(row, col)?;
        if let Some(Some(pair)) = self.tangents.get(row * self.cols as usize + col) {
            return Some(*pair);
        }
        let chord = |a: Point, b: Point, span: usize| {
            Point::new(
                (b.x - a.x) / (3 * span) as f32,
                (b.y - a.y) / (3 * span) as f32,
            )
        };
        let left = col.saturating_sub(1);
        let right = (col + 1).min(self.cols as usize - 1);
        let top = row.saturating_sub(1);
        let bottom = (row + 1).min(self.rows as usize - 1);
        Some([
            chord(
                self.point(row, left)?,
                self.point(row, right)?,
                right - left,
            ),
            chord(
                self.point(top, col)?,
                self.point(bottom, col)?,
                bottom - top,
            ),
        ])
    }

    pub fn set_handles(&mut self, row: usize, col: usize, pair: Option<[Point; 2]>) {
        if self.point(row, col).is_none() {
            return;
        }
        self.tangents.resize(self.points.len(), None);
        self.tangents[row * self.cols as usize + col] = pair;
        if pair.is_none() && self.tangents.iter().all(Option::is_none) {
            self.tangents.clear();
        }
    }

    // Tensor-product cubic Hermite patch with zero mixed derivatives.
    // Each boundary is a cubic Bézier with the selected anchor offsets.
    pub(super) fn patch(&self, row: usize, col: usize, u: f64, v: f64) -> Option<Point> {
        fn basis(t: f64) -> [(f64, f64); 2] {
            let s = 1.0 - t;
            [
                (s * s * (1.0 + 2.0 * t), 3.0 * t * s * s),
                (t * t * (1.0 + 2.0 * s), -3.0 * t * t * s),
            ]
        }
        let (mut x, mut y) = (0.0, 0.0);
        for (j, (b, db)) in basis(v).into_iter().enumerate() {
            for (i, (a, da)) in basis(u).into_iter().enumerate() {
                let p = self.point(row + j, col + i)?;
                let [h, k] = self.handles(row + j, col + i)?;
                x += a * b * p.x64() + da * b * h.x64() + a * db * k.x64();
                y += a * b * p.y64() + da * b * h.y64() + a * db * k.y64();
            }
        }
        Some(Point::new(x as f32, y as f32))
    }
}
