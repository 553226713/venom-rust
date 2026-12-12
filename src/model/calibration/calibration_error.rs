use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationError {
    NonFinite,
    Degenerate,
    Collinear,
    SelfIntersecting,
    NonConvex,
    Singular,
    InvalidMesh,
    FoldedMesh,
    MissingMesh,
}

impl CalibrationError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::NonFinite => "Corner coordinates must be finite numbers",
            Self::Degenerate => "The four corners need a visible area",
            Self::Collinear => "Three corners cannot lie on one line",
            Self::SelfIntersecting => "Calibration corners cannot cross",
            Self::NonConvex => "Calibration corners must form a convex quadrilateral",
            Self::Singular => "The calibration transform is singular",
            Self::InvalidMesh => "The warp grid size or point count is invalid",
            Self::FoldedMesh => "Warp grid cells cannot fold over each other",
            Self::MissingMesh => "Mesh warp mode needs a control grid",
        }
    }
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for CalibrationError {}
