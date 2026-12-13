use super::{MeshWarp, cell_axis};

impl MeshWarp {
    /// Axis 0 contains column coordinates, axis 1 row coordinates.
    pub fn source_line(&self, axis: usize, index: usize) -> f32 {
        let count = if axis == 0 { self.cols } else { self.rows };
        self.source_axes[axis]
            .get(index)
            .copied()
            .unwrap_or_else(|| index as f32 / f32::from(count - 1))
    }

    pub fn set_source_line(&mut self, axis: usize, index: usize, value: f32) -> bool {
        let count = if axis == 0 { self.cols } else { self.rows } as usize;
        if axis > 1
            || index == 0
            || index >= count - 1
            || !value.is_finite()
            || value - self.source_line(axis, index - 1) < 0.001
            || self.source_line(axis, index + 1) - value < 0.001
        {
            return false;
        }
        if self.source_axes[axis].is_empty() {
            self.source_axes[axis] = (0..count).map(|i| self.source_line(axis, i)).collect();
        }
        self.source_axes[axis][index] = value;
        true
    }

    pub fn sample_axis(&self, axis: usize, fraction: f32) -> f32 {
        if self.source_axes[axis].is_empty() {
            return fraction;
        }
        let last = self.source_axes[axis].len() - 1;
        let (i, t) = cell_axis(fraction as f64 * last as f64, last);
        self.source_line(axis, i) * (1.0 - t as f32) + self.source_line(axis, i + 1) * t as f32
    }

    pub(super) fn locate(&self, axis: usize, value: f64, last: usize) -> Option<(usize, f64)> {
        let lines = &self.source_axes[axis];
        if lines.is_empty() {
            return Some(cell_axis(value * last as f64, last));
        }
        if lines.len() != last + 1 {
            return None;
        }
        let i = lines
            .partition_point(|v| f64::from(*v) <= value)
            .saturating_sub(1)
            .min(last - 1);
        let width = f64::from(lines[i + 1]) - f64::from(lines[i]);
        (width > 0.0).then(|| (i, (value - f64::from(lines[i])) / width))
    }

    pub(super) fn valid_axes(&self) -> bool {
        self.source_axes
            .iter()
            .zip([self.cols, self.rows])
            .all(|(axis, count)| {
                axis.is_empty()
                    || (axis.len() == count as usize
                        && axis.first() == Some(&0.0)
                        && axis.last() == Some(&1.0)
                        && axis.windows(2).all(|w| w[1] - w[0] >= 0.001))
            })
    }
}
