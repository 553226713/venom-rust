use eframe::egui::{Rect, Vec2};
use venom::model::{CalibrationError, CalibrationPoint, ScreenWarpMode, StageOutput};
use venom::producer::ScreenEdit;

use super::calibration_handle::CalibrationHandle;

/// Moves one calibration point by a pixel delta from the Layout canvas.
/// Returns `Ok(None)` when the handle no longer belongs to the active mode.
pub fn nudge_point(
    screen: &StageOutput,
    handle: CalibrationHandle,
    view: Rect,
    delta: Vec2,
) -> Result<Option<ScreenEdit>, CalibrationError> {
    if !view.is_positive() || delta == Vec2::ZERO {
        return Ok(None);
    }
    let Some(calibration) = screen.calibration.as_ref() else {
        return Ok(None);
    };
    let offset = Vec2::new(delta.x / view.width(), delta.y / view.height());
    let mut draft = screen.clone();
    let Some(next) = draft.calibration.as_mut() else {
        return Ok(None);
    };
    match (calibration.mode, handle) {
        (ScreenWarpMode::Corners, CalibrationHandle::Corner(index)) => {
            let Some(point) = next.corners.get_mut(index) else {
                return Ok(None);
            };
            point.x += offset.x;
            point.y += offset.y;
        }
        (ScreenWarpMode::Mesh, CalibrationHandle::Mesh { row, col }) => {
            let Some(mesh) = next.mesh.as_mut() else {
                return Ok(None);
            };
            let Some(point) = mesh.point(row, col) else {
                return Ok(None);
            };
            mesh.set_point(
                row,
                col,
                CalibrationPoint::new(point.x + offset.x, point.y + offset.y),
            );
            next.sync_corners_from_mesh();
        }
        _ => return Ok(None),
    }
    next.validate()?;
    Ok(Some(ScreenEdit::Calibrate {
        id: screen.id.clone(),
        calibration: Some(next.clone()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};
    use std::num::NonZeroU32;
    use venom::model::{MeshWarp, ScreenCalibration};

    fn output(calibration: ScreenCalibration) -> StageOutput {
        StageOutput {
            projector: None,
            calibration: Some(calibration),
            test_pattern: None,
            masks: Vec::new(),
            edge_blend: Default::default(),
            blend_partner: None,
            black_level: Default::default(),
            color: Default::default(),
            rotation: Default::default(),
            id: "left".into(),
            name: None,
            visible: true,
            x: 0,
            y: 0,
            width: NonZeroU32::new(1000).unwrap(),
            height: NonZeroU32::new(1000).unwrap(),
        }
    }

    fn view() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0))
    }

    #[test]
    fn nudging_a_corner_uses_normalized_output_coordinates() {
        let output = output(ScreenCalibration::identity());
        let edit = nudge_point(
            &output,
            CalibrationHandle::Corner(0),
            view(),
            vec2(10.0, 5.0),
        )
        .unwrap()
        .unwrap();
        let ScreenEdit::Calibrate {
            calibration: Some(calibration),
            ..
        } = edit
        else {
            panic!("expected calibration edit");
        };
        assert!((calibration.corners[0].x - 0.1).abs() < 1.0e-6);
        assert!((calibration.corners[0].y - 0.1).abs() < 1.0e-6);
        calibration.validate().unwrap();
    }

    #[test]
    fn nudging_a_mesh_point_keeps_outer_corners() {
        let output = output(ScreenCalibration::from_mesh(MeshWarp::identity(3, 3)));
        let edit = nudge_point(
            &output,
            CalibrationHandle::Mesh { row: 1, col: 1 },
            view(),
            vec2(10.0, 5.0),
        )
        .unwrap()
        .unwrap();
        let ScreenEdit::Calibrate {
            calibration: Some(calibration),
            ..
        } = edit
        else {
            panic!("expected calibration edit");
        };
        let mesh = calibration.mesh.as_ref().unwrap();
        let point = mesh.point(1, 1).unwrap();
        assert!((point.x - 0.6).abs() < 1.0e-6);
        assert!((point.y - 0.6).abs() < 1.0e-6);
        assert_eq!(calibration.corners, ScreenCalibration::identity().corners);
        calibration.validate().unwrap();
    }

    #[test]
    fn a_handle_from_another_mode_is_ignored() {
        let output = output(ScreenCalibration::identity());
        let edit = nudge_point(
            &output,
            CalibrationHandle::Mesh { row: 1, col: 1 },
            view(),
            vec2(10.0, 5.0),
        )
        .unwrap();
        assert!(edit.is_none());
    }

    #[test]
    fn an_invalid_nudge_is_rejected() {
        let output = output(ScreenCalibration::identity());
        assert!(
            nudge_point(
                &output,
                CalibrationHandle::Corner(0),
                view(),
                vec2(200.0, 0.0),
            )
            .is_err()
        );
    }
}
