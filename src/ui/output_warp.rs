use eframe::egui::{Pos2, Rect, pos2};
use venom::model::{
    CalibrationPoint, MeshInterpolation, OutputRotation, ScreenCalibration, ScreenWarpMode,
    StageOutput,
};

/// Shared four-corner output transform used by Producer preview, Layout and
/// Runner output. `view` is the output rectangle on screen before warping.
#[derive(Clone)]
pub struct OutputWarp {
    calibration: Option<ScreenCalibration>,
    rotation: OutputRotation,
    view: Rect,
}

impl OutputWarp {
    pub fn new(output: &StageOutput, view: Rect) -> Option<Self> {
        if !view.is_positive() {
            return None;
        }
        let calibration = output
            .calibration()
            .filter(|calibration| !calibration.is_identity())
            .cloned();
        if let Some(calibration) = &calibration {
            calibration.validate_geometry().ok()?;
        }
        let rotation = output.rotation;
        if calibration.is_none() && rotation == OutputRotation::None {
            return None;
        }
        Some(Self {
            calibration,
            rotation,
            view,
        })
    }

    pub fn map_source(&self, source: Pos2) -> Option<Pos2> {
        let normalized = CalibrationPoint::new(
            (source.x - self.view.left()) / self.view.width(),
            (source.y - self.view.top()) / self.view.height(),
        );
        self.destination(normalized)
    }

    pub fn destination(&self, source: CalibrationPoint) -> Option<Pos2> {
        let destination = self.destination_point(source)?;
        Some(pos2(
            self.view.left() + destination.x * self.view.width(),
            self.view.top() + destination.y * self.view.height(),
        ))
    }

    pub fn destination_point(&self, source: CalibrationPoint) -> Option<CalibrationPoint> {
        let source = self.rotation.source_to_output(source);
        let destination = match &self.calibration {
            Some(calibration) => calibration.destination_at(source)?,
            None => source,
        };
        Some(destination)
    }

    /// Maps a projector output position back to source content.
    pub fn source(&self, destination: CalibrationPoint) -> Option<CalibrationPoint> {
        let source = match &self.calibration {
            Some(calibration) => calibration.source_at(destination)?,
            None => destination,
        };
        Some(self.rotation.output_to_source(source))
    }

    pub fn view(&self) -> Rect {
        self.view
    }

    pub fn calibration(&self) -> Option<&ScreenCalibration> {
        self.calibration.as_ref()
    }

    pub fn rotation(&self) -> OutputRotation {
        self.rotation
    }

    pub fn is_mesh(&self) -> bool {
        self.calibration
            .as_ref()
            .is_some_and(|calibration| calibration.mode == ScreenWarpMode::Mesh)
    }

    pub fn subdivision_hint(&self) -> usize {
        match (
            self.calibration
                .as_ref()
                .map(|calibration| &calibration.mode),
            self.calibration
                .as_ref()
                .and_then(|calibration| calibration.mesh.as_ref()),
        ) {
            (Some(ScreenWarpMode::Mesh), Some(mesh)) => {
                let base = (usize::from(mesh.rows - 1).max(usize::from(mesh.cols - 1)) * 8).max(16);
                if mesh.interpolation == MeshInterpolation::Cubic {
                    base * 2
                } else {
                    base
                }
            }
            _ => 32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2, vec2};
    use std::num::NonZeroU32;
    use venom::model::ScreenCalibration;

    fn output() -> StageOutput {
        StageOutput {
            calibration: Some(ScreenCalibration::from_corners([
                (0.0, 0.0),
                (1.0, 0.0),
                (0.8, 1.0),
                (0.2, 1.0),
            ])),
            test_pattern: None,
            masks: Vec::new(),
            edge_blend: Default::default(),
            black_level: Default::default(),
            color: Default::default(),
            rotation: Default::default(),
            id: "left".into(),
            name: None,
            x: 0,
            y: 0,
            width: NonZeroU32::new(1000).unwrap(),
            height: NonZeroU32::new(1000).unwrap(),
        }
    }

    #[test]
    fn producer_and_runner_share_the_same_inverse_homography_result() {
        let view = Rect::from_min_size(pos2(40.0, 60.0), vec2(400.0, 600.0));
        let warp = OutputWarp::new(&output(), view).unwrap();
        let destination = warp.map_source(view.center()).unwrap();
        assert!((destination.x - view.center().x).abs() < 0.001);
        assert!((destination.y - (view.top() + view.height() * 0.625)).abs() < 0.001);
        let bottom_right = warp.map_source(view.right_bottom()).unwrap();
        let bottom_left = warp.map_source(view.left_bottom()).unwrap();
        assert!((bottom_right.x - (view.left() + view.width() * 0.8)).abs() < 0.001);
        assert!((bottom_left.x - (view.left() + view.width() * 0.2)).abs() < 0.001);
    }

    #[test]
    fn rotation_is_applied_before_geometry_and_round_trips() {
        let mut output = output();
        output.calibration = None;
        output.rotation = venom::model::OutputRotation::Clockwise90;
        let view = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0));
        let warp = OutputWarp::new(&output, view).unwrap();
        let destination = warp.map_source(pos2(10.0, 20.0)).unwrap();
        assert!((destination.x - view.right()).abs() < 0.001);
        assert!((destination.y - view.top()).abs() < 0.001);
        let source = warp.source(CalibrationPoint::new(1.0, 0.0)).unwrap();
        assert!((source.x).abs() < 0.001);
        assert!((source.y).abs() < 0.001);
    }
}
