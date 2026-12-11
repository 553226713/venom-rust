use super::*;
use crate::{
    model::Project,
    producer::{CueAction, CueEdit, Document, TrackEdit},
    project_file,
};

#[test]
fn track_and_cue_placements_survive_save_and_are_evaluated_during_a_blend() {
    let path = std::env::temp_dir().join(format!("venom-placement-{}.json", uuid::Uuid::new_v4()));
    let mut project: Project = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/dual-projection.venom.json"
    ))
    .unwrap();
    project.layers[0].cues[1].effects.crossfade_frames = 10;
    project_file::create(&path, &project).unwrap();
    let mut document = Document::open(&path).unwrap();
    let track = project.layers[0].id.clone();
    let mut base = VisualPlacement::in_output(&project.stage, None);
    base.x = 40;
    document
        .edit_track(&track, TrackEdit::SetPlacement(Some(base)))
        .unwrap();
    let moved = VisualPlacement {
        x: -30,
        fit: PlacementFit::Cover,
        opacity: 70,
        ..base
    };
    let edit = CueEdit {
        cue_id: "second".into(),
        action: CueAction::SetPlacement(Some(moved)),
    };
    document.edit_cue(&edit).unwrap();
    let placements = |project: &Project| {
        project
            .scene_at(100, &[], None)
            .map(|frame| frame.placement)
            .collect::<Vec<_>>()
    };
    assert_eq!(placements(document.project()), [Some(base), Some(moved)]);
    document.undo();
    assert_eq!(placements(document.project()), [Some(base), Some(base)]);
    document.redo();
    document.save().unwrap();
    assert_eq!(
        placements(Document::open(&path).unwrap().project()),
        [Some(base), Some(moved)]
    );
    document
        .edit_track(&track, TrackEdit::SetLocked(true))
        .unwrap();
    assert!(document.edit_cue(&edit).is_err());
    std::fs::remove_file(path).unwrap();
}
