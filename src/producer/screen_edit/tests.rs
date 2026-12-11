use super::*;
use crate::{producer::Document, project_file};

#[test]
fn screen_edits_preserve_identity_and_restore_deleted_cue_targets() {
    let path =
        std::env::temp_dir().join(format!("venom-screen-{}.venom.json", uuid::Uuid::new_v4()));
    let mut project: Project = serde_json::from_str(include_str!(
        "../../../tests/fixtures/dual-projection.venom.json"
    ))
    .unwrap();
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
