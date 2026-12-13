use eframe::egui::{CursorIcon, Pos2, Rect, Vec2, vec2};
use venom::model::{ScreenCalibration, ScreenWarpMode, StageOutput};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationHandle {
    Corner(usize),
    Mesh { row: usize, col: usize },
}

impl CalibrationHandle {
    pub const CORNERS: [Self; 4] = [
        Self::Corner(0),
        Self::Corner(1),
        Self::Corner(2),
        Self::Corner(3),
    ];

    pub fn cycle(
        current: Option<Self>,
        calibration: &ScreenCalibration,
        reverse: bool,
    ) -> Option<Self> {
        let (rows, cols, index) = match calibration.mode {
            ScreenWarpMode::Corners => (
                1,
                4,
                match current {
                    Some(Self::Corner(i)) => Some(i),
                    _ => None,
                },
            ),
            ScreenWarpMode::Mesh => {
                let mesh = calibration.mesh.as_ref()?;
                let cols = mesh.cols as usize;
                (
                    mesh.rows as usize,
                    cols,
                    match current {
                        Some(Self::Mesh { row, col }) if col < cols => Some(row * cols + col),
                        _ => None,
                    },
                )
            }
        };
        let count = rows * cols;
        let next = match index.filter(|i| *i < count) {
            Some(i) if reverse => (i + count - 1) % count,
            Some(i) => (i + 1) % count,
            None if reverse => count - 1,
            None => 0,
        };
        Some(if calibration.mode == ScreenWarpMode::Corners {
            Self::Corner(next)
        } else {
            Self::Mesh {
                row: next / cols,
                col: next % cols,
            }
        })
    }

    pub fn valid_for(self, cal: &ScreenCalibration) -> bool {
        match (self, cal.mode) {
            (Self::Corner(i), ScreenWarpMode::Corners) => i < 4,
            (Self::Mesh { row, col }, ScreenWarpMode::Mesh) => cal
                .mesh
                .as_ref()
                .is_some_and(|mesh| mesh.point(row, col).is_some()),
            _ => false,
        }
    }

    pub fn position(self, view: Rect, calibration: &ScreenCalibration) -> Option<Pos2> {
        let point = match self {
            Self::Corner(index) => *calibration.corners.get(index)?,
            Self::Mesh { row, col } => calibration.mesh.as_ref()?.point(row, col)?,
        };
        Some(view.min + vec2(point.x * view.width(), point.y * view.height()))
    }

    pub fn position_for(self, view: Rect, output: &StageOutput) -> Pos2 {
        output
            .calibration
            .as_ref()
            .and_then(|calibration| self.position(view, calibration))
            .unwrap_or_else(|| view.min + self.rect_offset(view, output))
    }

    pub fn tangents(self, view: Rect, output: &StageOutput) -> Vec<(usize, f32, Pos2)> {
        let mut ends = Vec::new();
        if let Self::Mesh { row, col } = self
            && let Some(cal) = &output.calibration
            && cal.mode == ScreenWarpMode::Mesh
            && let Some(mesh) = &cal.mesh
            && mesh.interpolation == venom::model::MeshInterpolation::Bezier
            && let Some(pair) = mesh.handles(row, col)
        {
            let anchor = self.position_for(view, output);
            for (axis, h) in pair.into_iter().enumerate() {
                let index = [col, row][axis];
                let count = [mesh.cols, mesh.rows][axis] as usize;
                for sign in [-1.0, 1.0] {
                    if (sign < 0.0 && index > 0) || (sign > 0.0 && index + 1 < count) {
                        ends.push((
                            axis,
                            sign,
                            anchor + sign * vec2(h.x * view.width(), h.y * view.height()),
                        ));
                    }
                }
            }
        }
        ends
    }

    pub fn cursor(self) -> CursorIcon {
        match self {
            Self::Corner(0 | 2) => CursorIcon::ResizeNwSe,
            Self::Corner(_) => CursorIcon::ResizeNeSw,
            Self::Mesh { .. } => CursorIcon::Move,
        }
    }

    pub fn is_mesh_corner(self, rows: usize, cols: usize) -> bool {
        match self {
            Self::Mesh { row, col } => {
                (row == 0 || row + 1 == rows) && (col == 0 || col + 1 == cols)
            }
            Self::Corner(_) => false,
        }
    }

    pub fn is_mesh_edge(self, rows: usize, cols: usize) -> bool {
        match self {
            Self::Mesh { row, col } => row == 0 || col == 0 || row + 1 == rows || col + 1 == cols,
            Self::Corner(_) => false,
        }
    }

    fn rect_offset(self, view: Rect, output: &StageOutput) -> Vec2 {
        let index = match self {
            Self::Corner(index) => index,
            Self::Mesh { row, col } => {
                let Some(calibration) = &output.calibration else {
                    return vec2(0.0, 0.0);
                };
                let Some(mesh) = &calibration.mesh else {
                    return vec2(0.0, 0.0);
                };
                if calibration.mode != ScreenWarpMode::Mesh {
                    return vec2(0.0, 0.0);
                }
                let width = usize::from(mesh.cols - 1).max(1) as f32;
                let height = usize::from(mesh.rows - 1).max(1) as f32;
                return vec2(
                    view.width() * col as f32 / width,
                    view.height() * row as f32 / height,
                );
            }
        };
        match index {
            0 => vec2(0.0, 0.0),
            1 => vec2(view.width(), 0.0),
            2 => vec2(view.width(), view.height()),
            _ => vec2(0.0, view.height()),
        }
    }
}
