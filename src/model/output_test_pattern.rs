/// Diagnostic image shown on one logical output during geometric setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OutputTestPattern {
    Grid,
    Crosshair,
    ColorBars,
    White,
    Black,
    GraySteps,
    GrayGradient,
    Checkerboard,
}
