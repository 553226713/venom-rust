use venom::{
    model::{Primitive, SceneObject},
    producer::{Document, SceneEdit, ScreenEdit},
};

#[test]
fn empty_stage_to_two_independent_projectors() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("stage.venom.json");
    let mut doc = Document::create(&path).unwrap();
    assert!(doc.project().scene_objects.is_empty());
    assert!(doc.project().stage.outputs.is_empty());
    let wall = SceneObject::new(
        Primitive::Plane {
            width: 10.,
            height: 3.,
        },
        "Wall".into(),
    );
    doc.execute(SceneEdit::Add(wall)).unwrap();
    for i in 0..2 {
        let mut o = ScreenEdit::new_projector(&doc.project().stage);
        assert_eq!((o.width.get(), o.height.get()), (1920, 1080));
        assert!(o.projector.as_ref().unwrap().enabled);
        o.projector.as_mut().unwrap().position.x = 2.0 * i as f32;
        doc.edit_screen(ScreenEdit::Add(o)).unwrap();
    }
    let [a, b] = doc.project().stage.outputs.as_slice() else {
        panic!()
    };
    assert_ne!(a.name, b.name);
    assert_ne!(a.id, b.id);
    doc.edit_screen(ScreenEdit::ResizeStage {
        width: 1280u32.try_into().unwrap(),
        height: 720u32.try_into().unwrap(),
    })
    .unwrap();
    doc.undo().unwrap();
    assert_eq!(doc.project().stage.width.get(), 1920);
    doc.undo().unwrap();
    assert_eq!(doc.project().stage.outputs.len(), 1);
    doc.redo().unwrap();
    doc.redo().unwrap();
    doc.save().unwrap();
    let restored = Document::open(&path).unwrap();
    assert_eq!(restored.project(), doc.project());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dual_projector_scene_reopens_with_managed_assets() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("dual.venom.json");
    let mut doc = Document::create(&path).unwrap();
    doc.import_media(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/column.obj"),
    )
    .unwrap();
    let asset_id = doc.project().assets[0].id.clone();
    doc.execute(SceneEdit::Add(SceneObject::new(
        Primitive::Obj { asset_id },
        "Column".into(),
    )))
    .unwrap();
    for x in [-2., 2.] {
        let mut output = ScreenEdit::new_projector(&doc.project().stage);
        let projector = output.projector.as_mut().unwrap();
        projector.auto_blend = true;
        projector.position.x = x;
        doc.edit_screen(ScreenEdit::Add(output)).unwrap();
    }
    doc.save().unwrap();
    let doc = Document::open(&path).unwrap();
    let project = doc.project();
    assert_eq!(project.scene_objects.len(), 1);
    assert_eq!(project.stage.outputs.len(), 2);
    assert!(project.stage.outputs.iter().all(|o| {
        o.projector
            .as_ref()
            .is_some_and(|p| p.enabled && p.auto_blend)
    }));
    for asset in &project.assets {
        assert!(path.parent().unwrap().join(&asset.source).is_file());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn undo_pose_keeps_each_confirmed_correspondence() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&dir).unwrap();
    let mut doc = Document::create(&dir.join("survey.venom.json")).unwrap();
    let mut output = ScreenEdit::new_projector(&doc.project().stage);
    doc.edit_screen(ScreenEdit::Add(output.clone())).unwrap();
    for x in [0.1, 0.9] {
        let p = output.projector.as_mut().unwrap();
        p.points.push((glam::vec3(x, 1., 0.), glam::vec2(x, 0.5)));
        doc.edit_screen(ScreenEdit::Survey(output.clone())).unwrap();
    }
    let confirmed = output.clone();
    output.projector.as_mut().unwrap().position.x = 1.;
    doc.edit_screen(ScreenEdit::Survey(output)).unwrap();
    doc.undo().unwrap();
    assert_eq!(doc.project().stage.outputs[0], confirmed);
    doc.undo().unwrap();
    assert_eq!(
        doc.project().stage.outputs[0]
            .projector
            .as_ref()
            .unwrap()
            .points
            .len(),
        1
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn consecutive_drags_are_separate_undo_steps() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&dir).unwrap();
    let mut doc = Document::create(&dir.join("drag.venom.json")).unwrap();
    let mut wall = SceneObject::new(
        Primitive::Plane {
            width: 4.,
            height: 3.,
        },
        "Wall".into(),
    );
    doc.execute(SceneEdit::Add(wall.clone())).unwrap();
    let mut o = ScreenEdit::new_projector(&doc.project().stage);
    doc.edit_screen(ScreenEdit::Add(o.clone())).unwrap();
    for x in [1., 2.] {
        wall.position.x = x;
        doc.execute(SceneEdit::CommitDrag(wall.clone())).unwrap();
    }
    doc.undo().unwrap();
    assert_eq!(doc.project().scene_objects[0].position.x, 1.);
    for x in [1., 2.] {
        o.projector.as_mut().unwrap().position.x = x;
        doc.edit_screen(ScreenEdit::CommitDrag(o.clone())).unwrap();
    }
    doc.undo().unwrap();
    assert_eq!(
        doc.project().stage.outputs[0]
            .projector
            .as_ref()
            .unwrap()
            .position
            .x,
        1.
    );
    std::fs::remove_dir_all(dir).unwrap();
}
