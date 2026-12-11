use super::*;
use crate::{
    model::{BezierNode, Outline},
    producer::{CueAction, CueEdit, Document},
    project_file,
};

fn rectangle(id: &str) -> ProjectionShape {
    ProjectionShape {
        id: id.into(),
        name: id.into(),
        outline: Outline {
            contours: vec![
                [[0, 0], [1600, 0], [1600, 1600], [0, 1600]]
                    .into_iter()
                    .map(BezierNode::corner)
                    .collect(),
            ],
        },
        feather: 0,
        locked: false,
        keep_inside: false,
    }
}

#[test]
fn surfaces_masks_and_cue_bindings_survive_history_and_save() {
    let path =
        std::env::temp_dir().join(format!("venom-shape-{}.venom.json", uuid::Uuid::new_v4()));
    let project: Project = serde_json::from_str(include_str!(
        "../../../tests/fixtures/dual-projection.venom.json"
    ))
    .unwrap();
    let cue = project.layers[0].cues[0].id.clone();
    project_file::create(&path, &project).unwrap();
    let mut doc = Document::open(&path).unwrap();
    doc.edit_shape(ShapeEdit::Save {
        output: None,
        shape: rectangle("Arch"),
    })
    .unwrap();
    doc.edit_cue(&CueEdit {
        cue_id: cue.clone(),
        action: CueAction::SetSurface(Some("Arch".into())),
    })
    .unwrap();
    doc.edit_shape(ShapeEdit::Save {
        output: Some("right".into()),
        shape: rectangle("Pillar"),
    })
    .unwrap();
    assert_eq!(
        doc.project()
            .scene_at(0, &[], None)
            .next()
            .unwrap()
            .surface
            .unwrap()
            .id,
        "Arch"
    );
    doc.edit_shape(ShapeEdit::Delete {
        output: None,
        id: "Arch".into(),
    })
    .unwrap();
    assert_eq!(doc.project().cue(&cue).unwrap().surface_id, None);
    doc.undo();
    doc.save().unwrap();
    let doc = Document::open(&path).unwrap();
    assert_eq!(
        doc.project().cue(&cue).unwrap().surface_id.as_deref(),
        Some("Arch")
    );
    assert!(doc.project().stage.outputs[0].masks.is_empty());
    assert_eq!(doc.project().stage.outputs[1].masks[0].id, "Pillar");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn crossing_segments_are_rejected_and_curved_insert_preserves_shape() {
    let mut shape = rectangle("Test");
    shape.outline.contours[0].swap(2, 3);
    assert!(shape.validate().is_err());
    let mut shape = rectangle("Test");
    let nodes = &mut shape.outline.contours[0];
    nodes[0].outgoing = [400, -300];
    nodes[1].incoming = [-400, -300];
    let original = nodes[0].segment(nodes[1]);
    Outline::insert(nodes, 0, 0.5);
    for step in 0..=20 {
        let t = f64::from(step) / 20.0;
        let split = if t <= 0.5 {
            Outline::sample(nodes[0].segment(nodes[1]), 2.0 * t)
        } else {
            Outline::sample(nodes[1].segment(nodes[2]), 2.0 * t - 1.0)
        };
        let expected = Outline::sample(original, t);
        assert!((split[0] - expected[0]).hypot(split[1] - expected[1]) < 0.75);
    }
    assert!(shape.validate().is_ok());
}
