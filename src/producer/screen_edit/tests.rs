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
        .edit_screen(ScreenEdit::Add(ScreenEdit::new_screen(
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
