use super::*;
use crate::{model::ScreenCalibration, producer::Document, project_file};

#[test]
fn screen_edits_preserve_identity_and_restore_deleted_cue_targets() {
    let path =
        std::env::temp_dir().join(format!("venom-screen-{}.venom.json", uuid::Uuid::new_v4()));
    let mut project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    project.layers[0].cues[0].output_id = Some("left".into());
    project_file::create(&path, &project).unwrap();
    let mut document = Document::open(&path).unwrap();
    let mut left = project.stage.outputs[0].clone();
    assert_eq!(left.display_name(), "left");
    left.name = Some("West projection".into());
    left.x = u32::MAX;
    assert!(
        document
            .edit_screen(ScreenEdit::Update(left.clone()))
            .is_err()
    );
    assert!(!document.dirty());
    assert!(
        document
            .edit_screen(ScreenEdit::ResizeStage {
                width: NonZeroU32::new(1600).unwrap(),
                height: project.stage.height,
            })
            .is_err()
    );
    left.x = 16;
    document
        .edit_screen(ScreenEdit::Update(left.clone()))
        .unwrap();
    document.save().unwrap();
    let mut document = Document::open(&path).unwrap();
    assert_eq!(document.project().stage.outputs[0], left);
    let duplicate = document
        .edit_screen(ScreenEdit::Duplicate(left.id.clone()))
        .unwrap()
        .unwrap();
    assert_ne!(duplicate, left.id);
    document
        .edit_screen(ScreenEdit::Move {
            id: duplicate.clone(),
            up: true,
        })
        .unwrap();
    assert_eq!(document.project().stage.outputs[0].id, duplicate);
    let added = document
        .edit_screen(ScreenEdit::Add(ScreenEdit::new_projector(
            &document.project().stage,
        )))
        .unwrap()
        .unwrap();
    assert_eq!(document.project().stage.outputs.last().unwrap().id, added);
    let delete = |move_cues_to_stage| ScreenEdit::Delete {
        id: left.id.clone(),
        move_cues_to_stage,
    };
    assert!(document.edit_screen(delete(false)).is_err());
    document.edit_screen(delete(true)).unwrap();
    assert_eq!(document.project().layers[0].cues[0].output_id, None);
    document.undo();
    assert_eq!(
        document.project().layers[0].cues[0].output_id.as_deref(),
        Some("left")
    );
    assert!(document.project().stage.outputs.contains(&left));
    document.redo();
    assert!(!document.project().stage.outputs.contains(&left));
    project_file::validate(document.project()).unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn four_corner_calibration_is_validated_saved_and_undoable() {
    let path = std::env::temp_dir().join(format!(
        "venom-calibration-{}.venom.json",
        uuid::Uuid::new_v4()
    ));
    let project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    project_file::create(&path, &project).unwrap();
    let mut document = Document::open(&path).unwrap();
    let mut left = document.project().stage.outputs[0].clone();
    left.calibration = Some(ScreenCalibration::from_corners([
        (0.0, 0.0),
        (1.0, 0.0),
        (0.8, 1.0),
        (0.2, 1.0),
    ]));
    document
        .edit_screen(ScreenEdit::Update(left.clone()))
        .unwrap();
    assert_eq!(
        document.project().stage.outputs[0].calibration,
        left.calibration
    );
    document.undo();
    assert_eq!(document.project().stage.outputs[0].calibration, None);
    document.redo();
    assert_eq!(document.project().stage.outputs[0], left);
    document.save().unwrap();
    let mut document = Document::open(&path).unwrap();
    assert_eq!(document.project().stage.outputs[0], left);

    let mut invalid = left.clone();
    invalid.calibration = Some(ScreenCalibration::from_corners([
        (0.0, 0.0),
        (1.0, 1.0),
        (0.6, 0.2),
        (0.0, 1.0),
    ]));
    assert!(
        document
            .edit_screen(ScreenEdit::Update(invalid))
            .unwrap_err()
            .to_string()
            .contains("cannot cross")
    );
    assert_eq!(document.project().stage.outputs[0], left);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn output_blend_color_black_level_and_rotation_are_saved_and_validated() {
    let path = std::env::temp_dir().join(format!(
        "venom-output-processing-{}.venom.json",
        uuid::Uuid::new_v4()
    ));
    let project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    project_file::create(&path, &project).unwrap();
    let mut document = Document::open(&path).unwrap();
    let mut screen = document.project().stage.outputs[0].clone();
    screen.edge_blend.left = 0.15;
    screen.edge_blend.right = 0.15;
    screen.edge_blend.gamma = 2.4;
    screen.black_level.red = 0.02;
    screen.color.contrast = 1.1;
    screen.rotation = crate::model::OutputRotation::Clockwise90;
    document
        .edit_screen(ScreenEdit::Update(screen.clone()))
        .unwrap();
    assert_eq!(document.project().stage.outputs[0], screen);
    document.undo();
    assert_ne!(document.project().stage.outputs[0].edge_blend.left, 0.15);

    let mut invalid = screen.clone();
    invalid.edge_blend.left = 0.8;
    assert!(document.edit_screen(ScreenEdit::Update(invalid)).is_err());
    document.redo();
    document.save().unwrap();
    let reopened = Document::open(&path).unwrap();
    assert_eq!(reopened.project().stage.outputs[0], screen);
    let _ = std::fs::remove_file(path);
}

#[test]
fn each_calibration_drag_gets_its_own_undo_step() {
    let path = std::env::temp_dir().join(format!(
        "venom-calibration-steps-{}.venom.json",
        uuid::Uuid::new_v4()
    ));
    let project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    project_file::create(&path, &project).unwrap();
    let mut document = Document::open(&path).unwrap();
    let first = ScreenCalibration::from_corners([(0.0, 0.0), (1.0, 0.0), (0.9, 1.0), (0.1, 1.0)]);
    let second = ScreenCalibration::from_corners([(0.0, 0.0), (1.0, 0.0), (0.8, 1.0), (0.2, 1.0)]);
    for calibration in [first.clone(), second.clone()] {
        document
            .edit_screen(ScreenEdit::Calibrate {
                id: "left".into(),
                calibration: Some(calibration),
            })
            .unwrap();
    }
    assert_eq!(
        document.project().stage.outputs[0].calibration,
        Some(second)
    );
    document.undo();
    assert_eq!(document.project().stage.outputs[0].calibration, Some(first));
    document.undo();
    assert_eq!(document.project().stage.outputs[0].calibration, None);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn pair_tracks_pixel_width_in_both_directions_and_survives_undo_and_reload() {
    let path = std::env::temp_dir().join(format!("blend-{}.venom.json", uuid::Uuid::new_v4()));
    let mut project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    project.stage.outputs[1].width = NonZeroU32::new(1600).unwrap();
    project_file::create(&path, &project).unwrap();
    let mut doc = Document::open(&path).unwrap();
    doc.edit_screen(ScreenEdit::PairBlend {
        id: "left".into(),
        peer: Some("right".into()),
    })
    .unwrap();
    let pair = doc.project().stage.outputs.clone();
    assert_eq!(pair[0].edge_blend.right, 400.0 / 1920.0);
    assert_eq!(pair[1].edge_blend.left, 0.25);
    let mut peer = pair[1].clone();
    peer.edge_blend.left = 0.15;
    peer.edge_blend.left_gamma = Some(3.5);
    doc.edit_screen(ScreenEdit::Update(peer)).unwrap();
    let updated = &doc.project().stage.outputs[0];
    assert!((updated.edge_blend.right - 0.125).abs() < 0.00001);
    assert_eq!(updated.edge_blend.right_gamma, Some(3.5));
    doc.undo();
    assert_eq!(doc.project().stage.outputs, pair);
    doc.redo();
    doc.save().unwrap();
    let mut doc = Document::open(&path).unwrap();
    assert_eq!(
        doc.project().stage.outputs[0].blend_partner.as_deref(),
        Some("right")
    );
    let mut other = doc.project().stage.outputs[1].clone();
    other.x = 1600;
    doc.edit_screen(ScreenEdit::Update(other)).unwrap();
    assert_eq!(doc.project().stage.outputs[1].edge_blend.left, 0.2);
    doc.edit_screen(ScreenEdit::Delete {
        id: "left".into(),
        move_cues_to_stage: true,
    })
    .unwrap();
    assert!(doc.project().stage.outputs[0].blend_partner.is_none());
    doc.undo();
    doc.edit_screen(ScreenEdit::PairBlend {
        id: "left".into(),
        peer: None,
    })
    .unwrap();
    assert!(
        doc.project()
            .stage
            .outputs
            .iter()
            .all(|o| o.blend_partner.is_none())
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn vertical_pair_is_complementary_and_rejects_unsupported_crops() {
    use crate::model::{BlendEdge, BlendOverlap};
    let mut project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    let [a, b] = project.stage.outputs.get_disjoint_mut([0, 1]).unwrap();
    a.height = NonZeroU32::new(600).unwrap();
    b.height = NonZeroU32::new(580).unwrap();
    b.x = 0;
    b.y = 500;
    let overlap = BlendOverlap::between(a, b).unwrap();
    assert_eq!(overlap.edge, BlendEdge::Bottom);
    assert_eq!(BlendOverlap::between(b, a).unwrap().edge, BlendEdge::Top);
    overlap.sync(&mut a.edge_blend, &mut b.edge_blend, 100.0, 2.2);
    assert_eq!(a.edge_blend.attenuation([0.5, 1.0]), 0.0);
    assert_eq!(b.edge_blend.attenuation([0.5, 0.0]), 0.0);
    for i in 0..=100 {
        let [first, second] = overlap.weights(a.edge_blend, b.edge_blend, i as f32 / 100.0);
        assert!((first + second - 1.0).abs() < 0.00001);
    }
    b.x = 1;
    assert!(BlendOverlap::between(a, b).is_none());
    b.x = 0;
    b.y = 600;
    assert!(BlendOverlap::between(a, b).is_none());
    b.y = 100;
    let before = project.stage.outputs.clone();
    assert!(
        ScreenEdit::PairBlend {
            id: "left".into(),
            peer: Some("right".into())
        }
        .apply(&mut project)
        .is_err()
    );
    assert_eq!(project.stage.outputs, before);
}

#[test]
fn color_sync_is_atomic_undoable_and_preserves_geometry() {
    let path = std::env::temp_dir().join(format!("color-{}.venom.json", uuid::Uuid::new_v4()));
    let mut project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    let mut extra = project.stage.outputs[1].clone();
    extra.id = "third".into();
    extra.black_level.blue = 0.03;
    extra.edge_blend.bottom = 0.1;
    extra.calibration = Some(ScreenCalibration::identity());
    project.stage.outputs.push(extra);
    let source = &mut project.stage.outputs[0].color;
    source.temperature = 4200;
    source.tint = 0.25;
    source.gains = [1.1, 0.83, 1.0];
    source.gamma = 1.3;
    let color = *source;
    project_file::create(&path, &project).unwrap();
    let mut doc = Document::open(&path).unwrap();
    let sync = |target: &str| ScreenEdit::SyncColor {
        id: "left".into(),
        targets: vec!["right".into(), target.into()],
    };
    assert!(doc.edit_screen(sync("missing")).is_err());
    assert_eq!(doc.project().stage, project.stage);
    doc.edit_screen(sync("third")).unwrap();
    let mut expected = project.stage.clone();
    for o in &mut expected.outputs {
        o.color = color;
    }
    assert_eq!(doc.project().stage, expected);
    doc.undo();
    assert_eq!(doc.project().stage, project.stage);
    doc.redo();
    doc.save().unwrap();
    assert_eq!(Document::open(&path).unwrap().project().stage, expected);
    std::fs::remove_file(path).unwrap();
}
