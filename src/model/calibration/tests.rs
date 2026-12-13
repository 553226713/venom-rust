use super::*;

fn trapezoid() -> ScreenCalibration {
    ScreenCalibration::from_corners([(0.0, 0.0), (1.0, 0.0), (0.8, 1.0), (0.2, 1.0)])
}

#[test]
fn unit_square_maps_to_trapezoid_and_the_inverse_samples_the_center() {
    let calibration = trapezoid();
    calibration.validate().unwrap();
    let center = calibration
        .destination_at(CalibrationPoint::new(0.5, 0.5))
        .unwrap();
    assert!((center.x - 0.5).abs() < 1.0e-6);
    assert!((center.y - 0.625).abs() < 1.0e-6);

    let source = calibration
        .source_at(CalibrationPoint::new(0.5, 0.625))
        .unwrap();
    assert!((source.x - 0.5).abs() < 1.0e-5, "{source:?}");
    assert!((source.y - 0.5).abs() < 1.0e-5, "{source:?}");
}

#[test]
fn identity_calibration_round_trips_every_corner() {
    let calibration = ScreenCalibration::identity();
    assert!(calibration.is_identity());
    for point in calibration.corners {
        let mapped = calibration.destination_at(point).unwrap();
        assert!((mapped.x - point.x).abs() < 1.0e-6);
        assert!((mapped.y - point.y).abs() < 1.0e-6);
    }
}

#[test]
fn rejects_degenerate_collinear_crossing_and_non_finite_corners() {
    assert_eq!(
        ScreenCalibration::from_corners([(0.0, 0.0), (0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .validate(),
        Err(CalibrationError::Collinear)
    );
    assert_eq!(
        ScreenCalibration::from_corners([(0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (0.0, 1.0)])
            .validate(),
        Err(CalibrationError::Collinear)
    );
    assert_eq!(
        ScreenCalibration::from_corners([(0.0, 0.0), (1.0, 1.0), (0.6, 0.2), (0.0, 1.0)])
            .validate(),
        Err(CalibrationError::SelfIntersecting)
    );
    assert_eq!(
        ScreenCalibration::from_corners([(0.0, 0.0), (f32::NAN, 0.0), (1.0, 1.0), (0.0, 1.0),])
            .validate(),
        Err(CalibrationError::NonFinite)
    );
}

#[test]
fn a_collapsed_sliver_is_rejected_as_degenerate() {
    assert_eq!(
        ScreenCalibration::from_corners([(0.2, 0.5), (0.8, 0.5), (0.8, 0.5), (0.2, 0.5)])
            .validate(),
        Err(CalibrationError::Degenerate)
    );
}

#[test]
fn a_near_singular_sliver_is_rejected_before_it_reaches_playback() {
    let sliver =
        ScreenCalibration::from_corners([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0e-7), (0.0, 1.0e-7)]);
    assert_eq!(sliver.validate(), Err(CalibrationError::Degenerate));
    assert_eq!(sliver.homography(), Err(CalibrationError::Degenerate));
}

#[test]
fn identity_round_trips_through_json() {
    let calibration = trapezoid();
    let json = serde_json::to_string(&calibration).unwrap();
    let restored: ScreenCalibration = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, calibration);
}

#[test]
fn mesh_identity_round_trips_and_resampling_preserves_the_shape() {
    let mesh = MeshWarp::identity(3, 3);
    assert!(mesh.is_identity());
    mesh.validate().unwrap();
    let source = CalibrationPoint::new(0.25, 0.75);
    let destination = mesh.destination_at(source).unwrap();
    assert!((destination.x - source.x).abs() < 1.0e-6);
    assert!((destination.y - source.y).abs() < 1.0e-6);

    let mut warped = MeshWarp::identity(3, 3);
    warped.set_point(1, 1, CalibrationPoint::new(0.4, 0.7));
    let resized = warped.resized(5, 5);
    resized.validate().unwrap();
    let center = resized
        .destination_at(CalibrationPoint::new(0.5, 0.5))
        .unwrap();
    assert!((center.x - 0.4).abs() < 1.0e-5);
    assert!((center.y - 0.7).abs() < 1.0e-5);
}

#[test]
fn mesh_inverse_samples_the_original_source() {
    let mut mesh = MeshWarp::identity(4, 4);
    mesh.set_point(1, 2, CalibrationPoint::new(0.6, 0.42));
    let calibration = ScreenCalibration::from_mesh(mesh);
    calibration.validate().unwrap();
    for source in [
        CalibrationPoint::new(0.0, 0.0),
        CalibrationPoint::new(0.5, 0.5),
        CalibrationPoint::new(1.0, 1.0),
        CalibrationPoint::new(0.32, 0.81),
    ] {
        let destination = calibration.destination_at(source).unwrap();
        let round_trip = calibration.source_at(destination).unwrap();
        assert!(
            (round_trip.x - source.x).abs() < 1.0e-3,
            "{source:?} -> {round_trip:?}"
        );
        assert!(
            (round_trip.y - source.y).abs() < 1.0e-3,
            "{source:?} -> {round_trip:?}"
        );
    }
}

#[test]
fn folded_mesh_cells_are_rejected() {
    let mut mesh = MeshWarp::identity(3, 3);
    mesh.set_point(1, 1, CalibrationPoint::new(-0.2, 0.5));
    assert_eq!(mesh.validate(), Err(CalibrationError::FoldedMesh));
}

#[test]
fn mesh_supports_independent_rows_and_columns() {
    let mut mesh = MeshWarp::identity(3, 5);
    assert_eq!((mesh.rows, mesh.cols), (3, 5));
    mesh.set_point(1, 2, CalibrationPoint::new(0.42, 0.63));
    let resized = mesh.resized(5, 9);
    assert_eq!((resized.rows, resized.cols), (5, 9));
    assert_eq!(resized.validate(), Ok(()));
    let center = resized
        .destination_at(CalibrationPoint::new(0.5, 0.5))
        .unwrap();
    assert!((center.x - 0.42).abs() < 0.02);
    assert!((center.y - 0.63).abs() < 0.02);
}

#[test]
fn large_custom_grid_is_supported() {
    let mesh = MeshWarp::identity(64, 64);
    assert_eq!((mesh.rows, mesh.cols), (64, 64));
    assert_eq!(mesh.points.len(), 64 * 64);
    assert_eq!(mesh.validate(), Ok(()));
}

#[test]
fn cubic_mesh_passes_through_control_points_and_round_trips() {
    let mut mesh = MeshWarp::identity(4, 5).with_interpolation(MeshInterpolation::Cubic);
    mesh.validate().unwrap();
    mesh.set_point(1, 2, CalibrationPoint::new(0.49, 0.35));
    mesh.validate().unwrap();
    for row in 0..mesh.rows {
        for col in 0..mesh.cols {
            let source = CalibrationPoint::new(
                f32::from(col) / f32::from(mesh.cols - 1),
                f32::from(row) / f32::from(mesh.rows - 1),
            );
            let destination = mesh.destination_at(source).unwrap();
            let control = mesh.point(usize::from(row), usize::from(col)).unwrap();
            assert!((destination.x - control.x).abs() < 1.0e-5);
            assert!((destination.y - control.y).abs() < 1.0e-5);
        }
    }
    for source in [
        CalibrationPoint::new(0.15, 0.22),
        CalibrationPoint::new(0.5, 0.5),
        CalibrationPoint::new(0.84, 0.78),
    ] {
        let destination = mesh.destination_at(source).unwrap();
        let restored = mesh.source_at(destination).unwrap();
        assert!((restored.x - source.x).abs() < 1.0e-3);
        assert!((restored.y - source.y).abs() < 1.0e-3);
    }
}

#[test]
fn smooth_identity_mesh_stays_identity() {
    let mesh = MeshWarp::identity(5, 4).with_interpolation(MeshInterpolation::Cubic);
    mesh.validate().unwrap();
    for source in [
        CalibrationPoint::new(0.0, 0.0),
        CalibrationPoint::new(0.13, 0.27),
        CalibrationPoint::new(0.5, 0.5),
        CalibrationPoint::new(0.91, 0.74),
        CalibrationPoint::new(1.0, 1.0),
    ] {
        let destination = mesh.destination_at(source).unwrap();
        assert!((destination.x - source.x).abs() < 1.0e-5, "{source:?}");
        assert!((destination.y - source.y).abs() < 1.0e-5, "{source:?}");
    }
}

#[test]
fn mode_switch_keeps_the_four_corner_shape() {
    let corners = trapezoid();
    assert_eq!(corners.mode, ScreenWarpMode::Corners);
    let mesh = corners.with_mode(ScreenWarpMode::Mesh);
    assert_eq!(mesh.mode, ScreenWarpMode::Mesh);
    assert_eq!(mesh.corners, corners.corners);
    assert_eq!(
        mesh.mesh.as_ref().map(MeshWarp::corner_points),
        Some(corners.corners)
    );
    mesh.validate().unwrap();
    let back = mesh.with_mode(ScreenWarpMode::Corners);
    assert_eq!(back.mode, ScreenWarpMode::Corners);
    assert_eq!(back.corners, corners.corners);
}

#[test]
fn mesh_from_corners_keeps_edges_and_interior_consistent() {
    let corners = [
        CalibrationPoint::new(0.1, 0.2),
        CalibrationPoint::new(0.9, 0.15),
        CalibrationPoint::new(0.85, 0.9),
        CalibrationPoint::new(0.2, 0.95),
    ];
    let mesh = MeshWarp::from_corners(corners, 4, 5);
    assert_eq!(mesh.corner_points(), corners);
    assert_eq!(mesh.validate(), Ok(()));
    let center = mesh
        .destination_at(CalibrationPoint::new(0.5, 0.5))
        .unwrap();
    let expected = CalibrationPoint::new(
        (corners[0].x + corners[1].x + corners[2].x + corners[3].x) / 4.0,
        (corners[0].y + corners[1].y + corners[2].y + corners[3].y) / 4.0,
    );
    assert!((center.x - expected.x).abs() < 1.0e-6);
    assert!((center.y - expected.y).abs() < 1.0e-6);
}

#[test]
fn irregular_grid_round_trips_with_each_interpolator() {
    for mode in [
        MeshInterpolation::Bilinear,
        MeshInterpolation::Cubic,
        MeshInterpolation::Bezier,
    ] {
        let mut mesh = MeshWarp::identity(3, 4).with_interpolation(mode);
        assert!(mesh.set_source_line(0, 1, 0.09));
        assert!(mesh.set_source_line(1, 1, 0.81));
        assert!(!mesh.is_identity());
        assert!(!mesh.set_source_line(0, 2, 0.08));
        assert!(!mesh.set_source_line(1, 0, 0.02));
        mesh.validate().unwrap();
        let p = CalibrationPoint::new(0.09, 0.81);
        assert_eq!(mesh.destination_at(p), mesh.point(1, 1));
        let src = CalibrationPoint::new(0.055, 0.84);
        let inverse = mesh.source_at(mesh.destination_at(src).unwrap()).unwrap();
        assert!((inverse.x - src.x).abs() < 0.00001 && (inverse.y - src.y).abs() < 0.00001);
        let resized = mesh.resized(5, 4);
        assert_eq!(resized.source_axes[0], mesh.source_axes[0]);
        mesh.source_axes[0][1] = 0.9;
        assert!(mesh.validate().is_err());
    }
}

#[test]
fn bezier_handles_curve_both_sides_and_survive_save() {
    let mut mesh = MeshWarp::identity(3, 3).with_interpolation(MeshInterpolation::Bezier);
    let mut pair = mesh.handles(1, 1).unwrap();
    pair[0].y = 0.08;
    mesh.set_handles(1, 1, Some(pair));
    assert!(!mesh.is_identity());
    mesh.validate().unwrap();
    let restored: MeshWarp = serde_json::from_str(&serde_json::to_string(&mesh).unwrap()).unwrap();
    assert_eq!(mesh, restored);
    for (x, y) in [(0.25, 0.47), (0.75, 0.53)] {
        let p = CalibrationPoint::new(x, 0.5);
        let dest = restored.destination_at(p).unwrap();
        assert!((dest.y - y).abs() < 0.00001);
        let src = restored.source_at(dest).unwrap();
        assert!((src.y - 0.5).abs() < 0.00001);
    }
    pair[0].x = -0.4;
    mesh.set_handles(1, 1, Some(pair));
    assert!(mesh.validate().is_err());
    mesh.set_handles(1, 1, None);
    assert!(mesh.is_identity());
}
