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
