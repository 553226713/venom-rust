use super::*;
use eframe::egui::{Rect, pos2, vec2};
use std::num::NonZeroU32;
use venom::model::{OutputTestPattern, ScreenCalibration};

fn output() -> StageOutput {
    StageOutput {
        projector: None,
        calibration: Some(ScreenCalibration::identity()),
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
        width: NonZeroU32::new(100).unwrap(),
        height: NonZeroU32::new(100).unwrap(),
    }
}

#[test]
fn dragging_a_corner_updates_normalized_geometry_and_keeps_other_corners() {
    let view = Rect::from_min_size(pos2(20.0, 30.0), vec2(200.0, 100.0));
    let drag = CalibrationDrag::new(
        output(),
        CalibrationHandle::CORNERS[2],
        view,
        pos2(220.0, 130.0),
    );
    let draft = drag.update(pos2(180.0, 110.0));
    let calibration = draft.calibration.unwrap();
    assert!((calibration.corners[2].x - 0.8).abs() < 1.0e-6);
    assert!((calibration.corners[2].y - 0.8).abs() < 1.0e-6);
    assert_eq!(
        calibration.corners[0],
        ScreenCalibration::identity().corners[0]
    );
    assert_eq!(
        calibration.corners[1],
        ScreenCalibration::identity().corners[1]
    );
    calibration.validate().unwrap();
    assert_eq!(draft.test_pattern, None::<OutputTestPattern>);
}

#[test]
fn dragging_beyond_the_output_overscans_but_stays_finite() {
    let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
    let drag = CalibrationDrag::new(
        output(),
        CalibrationHandle::CORNERS[0],
        view,
        pos2(0.0, 0.0),
    );
    let draft = drag.update(pos2(-500.0, -500.0));
    let corner = draft.calibration.unwrap().corners[0];
    assert_eq!((corner.x, corner.y), (-0.5, -0.5));
}

#[test]
fn snap_preserves_grab_offset_and_uses_adjacent_edges() {
    let mut right = output();
    right.id = "right".into();
    right.x = 90;
    let stage = venom::model::Stage {
        surfaces: vec![],
        legacy_cameras: vec![],
        width: NonZeroU32::new(200).unwrap(),
        height: NonZeroU32::new(100).unwrap(),
        outputs: vec![output(), right],
    };
    let view = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
    let canvas = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0));
    let drag = CalibrationDrag::new(
        output(),
        CalibrationHandle::Corner(1),
        view,
        pos2(202.0, 2.0),
    );
    let (pos, lines) = drag.snap(pos2(185.0, 6.0), canvas, 2.0, &stage);
    assert_eq!(lines.len(), 2);
    assert_eq!(
        drag.update(pos).calibration.unwrap().corners[1],
        CalibrationPoint::new(0.9, 0.0)
    );
}

#[test]
fn cycling_wraps_in_both_directions() {
    let cal = ScreenCalibration::from_mesh(venom::model::MeshWarp::identity(3, 4));
    let first = CalibrationHandle::cycle(None, &cal, false);
    let last = CalibrationHandle::cycle(first, &cal, true);
    assert_eq!(last, Some(CalibrationHandle::Mesh { row: 2, col: 3 }));
    assert_eq!(CalibrationHandle::cycle(last, &cal, false), first);
    assert_eq!(
        CalibrationHandle::cycle(None, &ScreenCalibration::identity(), true),
        Some(CalibrationHandle::Corner(3))
    );
}
