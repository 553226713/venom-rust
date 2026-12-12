use std::path::Path;

use crate::{
    model::{AssetRef, Project, ProjectAsset, VideoFormat},
    producer::{EditHistory, EditLabel, ProjectState},
    project_file,
};

use super::{CueAction, CueDragBounds, CueEdit, apply};

fn project() -> Project {
    let mut project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    project.assets.push(ProjectAsset {
        id: "video".into(),
        name: "Video".into(),
        source: "offline.mp4".into(),
        content: AssetRef::Media {
            id: "0".repeat(64),
            format: VideoFormat::Mp4,
        },
        managed: false,
        size_bytes: None,
        metadata: Default::default(),
        folder_id: None,
        tags: Default::default(),
    });
    let first = &mut project.layers[0].cues[0];
    first.asset_id = Some("video".into());
    first.source_in_frame = 10;
    project
}

#[test]
fn trim_and_split_preserve_video_source_position() {
    let mut project = project();
    let trim = CueEdit {
        cue_id: "first".into(),
        action: CueAction::TrimStart(12),
    };
    assert!(apply(&mut project, Path::new("test.json"), &trim).unwrap());
    let split = CueEdit::split("first", 42);
    assert!(apply(&mut project, Path::new("test.json"), &split).unwrap());
    let left = project.cue("first").unwrap();
    let right = project.cue(split.selection_after()).unwrap();
    assert_eq!(
        (left.start_frame, left.end_frame(), left.source_in_frame),
        (12, 42, 22)
    );
    assert_eq!(
        (right.start_frame, right.end_frame(), right.source_in_frame),
        (42, 100, 52)
    );
    assert_eq!(right.source_frame_at(42), Some(52));
    assert_eq!(right.asset_id, left.asset_id);
    project_file::validate(&project).unwrap();
}

#[test]
fn rejected_edits_leave_the_project_intact() {
    let original = project();
    let mut project = original.clone();
    for action in [
        CueAction::Move(1),
        CueAction::TrimEnd(101),
        CueAction::TrimStart(100),
        CueAction::Duplicate {
            start: 0,
            copy_id: "copy".into(),
        },
    ] {
        let edit = CueEdit {
            cue_id: "first".into(),
            action,
        };
        assert!(apply(&mut project, Path::new("test.json"), &edit).is_err());
        assert_eq!(project, original);
    }
    assert!(
        apply(
            &mut project,
            Path::new("test.json"),
            &CueEdit::split("first", 100)
        )
        .is_err()
    );
    assert_eq!(project, original);
}

#[test]
fn cue_output_binding_is_validated_and_applied() {
    let mut project = project();
    let edit = CueEdit {
        cue_id: "first".into(),
        action: CueAction::SetOutput(Some("left".into())),
    };
    assert!(apply(&mut project, Path::new("test.json"), &edit).unwrap());
    assert_eq!(
        project.cue("first").unwrap().output_id.as_deref(),
        Some("left")
    );

    let original = project.clone();
    let missing = CueEdit {
        cue_id: "first".into(),
        action: CueAction::SetOutput(Some("missing".into())),
    };
    assert!(apply(&mut project, Path::new("test.json"), &missing).is_err());
    assert_eq!(project, original);
}

#[test]
fn duplicate_finds_the_first_gap_that_fits_and_keeps_the_source_range() {
    let mut project = project();
    let second = &mut project.layers[0].cues[1];
    second.start_frame = 168;
    let mut third = second.clone();
    third.id = "third".into();
    third.start_frame = 1068;
    project.layers[0].cues.push(third);
    let (edit, start) = CueEdit::duplicate(&project, "first").unwrap();
    assert_eq!(start, 968);
    let original = project.cue("first").unwrap().clone();
    assert!(apply(&mut project, Path::new("test.json"), &edit).unwrap());
    let copy = project.cue(edit.selection_after()).unwrap();
    assert_eq!((copy.start_frame, copy.end_frame()), (968, 1068));
    assert_eq!(copy.asset_id, original.asset_id);
    assert_eq!(copy.source_in_frame, original.source_in_frame);
    assert_eq!(project.cue("first"), Some(&original));
    project_file::validate(&project).unwrap();
}

#[test]
fn drag_bounds_keep_a_cue_inside_the_gap_and_clamp_both_trim_edges() {
    let mut project = project();
    let track = &mut project.layers[0];
    track.cues[1].start_frame = 150;
    let mut third = track.cues[0].clone();
    third.id = "third".into();
    third.start_frame = 1000;
    track.cues.push(third);
    let track = &project.layers[0];
    let bounds = CueDragBounds::new(&project, track, 1);
    assert_eq!(bounds.position, 100..=200);
    assert_eq!(bounds.start, 100..=949);
    assert_eq!(bounds.end, 151..=1000);

    let cue = &mut project.layers[0].cues[1];
    cue.asset_id = Some("video".into());
    cue.source_in_frame = 20;
    let bounds = CueDragBounds::new(&project, &project.layers[0], 1);
    assert_eq!(*bounds.start.start(), 130);
}

#[test]
fn moving_across_tracks_is_atomic_and_preserves_source_range() {
    let mut project = project();
    let mut target = project.layers[0].clone();
    target.id = "front".into();
    let mut obstacle = target.cues.remove(1);
    obstacle.id = "obstacle".into();
    target.cues = vec![obstacle];
    project.layers.push(target);
    let mut edit = CueEdit {
        cue_id: "first".into(),
        action: CueAction::MoveToTrack {
            track_id: "front".into(),
            start: 20,
        },
    };
    let baseline = project.clone();
    assert!(apply(&mut project, Path::new("test.json"), &edit).is_err());
    assert_eq!(project, baseline);
    edit.action = CueAction::MoveToTrack {
        track_id: "front".into(),
        start: 0,
    };
    assert!(apply(&mut project, Path::new("test.json"), &edit).unwrap());
    assert_eq!(project.cue_position("first"), Some((1, 0)));
    assert_eq!(project.cue("first"), baseline.cue("first"));
    project_file::validate(&project).unwrap();
}

#[test]
fn undo_redo_restores_timeline_and_the_saved_baseline() {
    let mut project = project();
    let original = project.layers.clone();
    let mut history = EditHistory::new(&project);
    let previous = ProjectState::capture(&project);
    let trim = CueEdit {
        cue_id: "first".into(),
        action: CueAction::TrimEnd(70),
    };
    apply(&mut project, Path::new("test.json"), &trim).unwrap();
    history.record(EditLabel::new("Trim cue"), previous, None);
    assert!(history.dirty());

    history.undo(&mut project).unwrap();
    assert!(!history.dirty());
    assert_eq!(project.layers, original);
    history.redo(&mut project).unwrap();
    assert_eq!(project.cue("first").unwrap().end_frame(), 70);
    history.mark_saved();
    assert!(!history.dirty());
    history.undo(&mut project).unwrap();
    assert!(history.dirty());
}

#[test]
fn track_lock_visibility_and_order_round_trip_with_undo() {
    use crate::{
        model::TrackColor,
        producer::{Document, ShowClipboard, TrackEdit},
    };

    let dir = std::env::temp_dir().join(format!("venom-tracks-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tracks.venom.json");
    let mut original: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
    let mut front = original.layers[0].clone();
    front.id = "front".into();
    front.cues.clear();
    original.layers.push(front);
    project_file::create(&path, &original).unwrap();
    let mut document = Document::open(&path).unwrap();
    let copy = ShowClipboard::parse(&ShowClipboard::copy_cue(&document, "first").unwrap()).unwrap();

    document
        .edit_track("front", TrackEdit::SetLocked(true))
        .unwrap();
    let move_cue = CueEdit {
        cue_id: "first".into(),
        action: CueAction::MoveToTrack {
            track_id: "front".into(),
            start: 10,
        },
    };
    assert!(document.edit_cue(&move_cue).is_err());
    assert!(
        document
            .paste_cue(&copy, Some("front"), 0, "copy".into())
            .is_err()
    );
    assert!(!document.delete_empty_track("front"));
    assert!(document.rename_track("front", "Other").is_err());
    assert!(document.project().layers[1].cues.is_empty());

    document.undo();
    assert!(!document.project().layers[1].settings.locked);
    document.edit_cue(&move_cue).unwrap();
    document
        .edit_track("front", TrackEdit::SetColor(Some(TrackColor::Amber)))
        .unwrap();
    document
        .edit_track("front", TrackEdit::SetCollapsed(true))
        .unwrap();
    document
        .edit_track("front", TrackEdit::SetHidden(true))
        .unwrap();
    document
        .edit_track(
            "front",
            TrackEdit::Reorder {
                target: "picture".into(),
            },
        )
        .unwrap();
    assert_eq!(document.project().layers[0].id, "front");
    let visible = |project: &Project, solo| {
        project
            .visible_layers(solo)
            .map(|track| track.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(visible(document.project(), None), ["picture"]);
    assert_eq!(visible(document.project(), Some("front")), ["picture"]);
    document.undo();
    assert_eq!(document.project().layers[0].id, "picture");
    document.redo();
    document.save().unwrap();
    assert_eq!(Document::open(&path).unwrap().project(), document.project());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn markers_and_loop_range_are_saved_and_undoable() {
    use crate::{
        model::FrameRange,
        producer::{Document, TimelineAnnotation},
    };

    let dir = std::env::temp_dir().join(format!("venom-marks-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("markers.venom.json");
    project_file::create(&path, &project()).unwrap();
    let mut document = Document::open(&path).unwrap();
    document
        .annotate_timeline(TimelineAnnotation::AddMarker(85))
        .unwrap();
    let id = document.project().timeline_settings.markers[0].id.clone();
    document
        .annotate_timeline(TimelineAnnotation::RenameMarker {
            id: id.clone(),
            name: "Scene A".into(),
        })
        .unwrap();
    document
        .annotate_timeline(TimelineAnnotation::MoveMarker { id, frame: 92 })
        .unwrap();
    document
        .annotate_timeline(TimelineAnnotation::SetIn(72))
        .unwrap();
    document
        .annotate_timeline(TimelineAnnotation::SetOut(120))
        .unwrap();
    document
        .annotate_timeline(TimelineAnnotation::SetLoop(true))
        .unwrap();
    document.save().unwrap();
    let loaded = Document::open(&path).unwrap();
    assert_eq!(loaded.project(), document.project());
    assert_eq!(
        loaded.project().timeline_settings.markers[0].name,
        "Scene A"
    );
    assert_eq!(loaded.project().timeline_settings.markers[0].frame, 92);
    assert_eq!(
        loaded.project().timeline_settings.loop_range(900),
        Some(FrameRange {
            start: 72,
            end: 120
        })
    );
    document.undo();
    assert!(
        document
            .project()
            .timeline_settings
            .loop_range(900)
            .is_none()
    );
    assert!(document.dirty());
    document.redo();
    assert!(!document.dirty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn grouped_moves_check_all_destinations_and_undo_as_one_edit() {
    use crate::producer::{BatchCueMove, CueBatch, Document, TrackEdit};

    let dir = std::env::temp_dir().join(format!("venom-group-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("group.venom.json");
    let mut project = project();
    let mut front = project.layers[0].clone();
    front.id = "front".into();
    front.cues.truncate(1);
    front.cues[0].id = "front-cue".into();
    front.cues[0].start_frame = 130;
    let mut destination = front.clone();
    destination.id = "destination".into();
    destination.cues.clear();
    project.layers.extend([front, destination]);
    project_file::create(&path, &project).unwrap();
    let mut document = Document::open(&path).unwrap();

    let ids = vec!["first".into(), "front-cue".into()];
    assert!(document.edit_cue_batch(&CueBatch::Group(ids)).unwrap());
    assert_eq!(
        document.project().expand_cue_groups(["front-cue"]),
        ["first", "front-cue"]
    );
    let movement = |frame_delta, track_delta| {
        CueBatch::Move(BatchCueMove {
            ids: vec!["front-cue".into()],
            frame_delta,
            track_delta,
        })
    };
    let grouped = document.project().clone();
    assert!(document.edit_cue_batch(&movement(20, 0)).is_err());
    assert_eq!(document.project(), &grouped);

    document
        .edit_track("destination", TrackEdit::SetLocked(true))
        .unwrap();
    let locked = document.project().clone();
    assert!(document.edit_cue_batch(&movement(10, 1)).is_err());
    assert_eq!(document.project(), &locked);
    document.undo();
    assert!(document.edit_cue_batch(&movement(10, 1)).unwrap());
    assert_eq!(document.project().cue_position("first"), Some((1, 0)));
    assert_eq!(
        document.project().cue("front-cue").unwrap().start_frame,
        140
    );
    document.undo();
    assert_eq!(document.project(), &grouped);
    document.redo();
    document.save().unwrap();
    assert_eq!(Document::open(&path).unwrap().project(), document.project());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rolls_a_touching_cut_without_moving_the_outer_bounds() {
    let mut project = project();
    let track = &mut project.layers[0].cues;
    track[0].asset_id = None;
    track[1].asset_id = Some("video".into());
    track[1].source_in_frame = 50;
    assert!(super::roll_cut(&mut project, Path::new("test.json"), "first", 110).unwrap());
    let track = &project.layers[0].cues;
    assert_eq!(track[0].start_frame, 0);
    assert_eq!(track[0].end_frame(), 110);
    assert_eq!(
        (
            track[1].start_frame,
            track[1].end_frame(),
            track[1].source_in_frame
        ),
        (110, 900, 60)
    );
    let baseline = project.clone();
    assert!(super::roll_cut(&mut project, Path::new("test.json"), "first", 0).is_err());
    assert_eq!(project, baseline);
    project_file::validate(&project).unwrap();
}

#[test]
fn ripple_in_preserves_timeline_start_and_ripple_out_keeps_downstream_gaps() {
    use super::{CueCut, CutAction};
    let mut project = project();
    let path = Path::new("test.json");
    project.layers[0].cues[1].start_frame = 135;
    let untouched = project.layers[1..].to_vec();
    let trim = CueCut {
        cue_id: "first".into(),
        action: CutAction::RippleIn,
        delta: 8,
    };
    assert!(trim.apply(&mut project, path).unwrap());
    let first = project.cue("first").unwrap();
    assert_eq!(
        (first.start_frame, first.end_frame(), first.source_in_frame),
        (0, 92, 18)
    );
    assert_eq!(project.cue("second").unwrap().start_frame, 127);
    let shorten = CueCut {
        action: CutAction::RippleOut,
        delta: -20,
        ..trim
    };
    assert!(shorten.apply(&mut project, path).unwrap());
    assert_eq!(project.cue("first").unwrap().end_frame(), 72);
    assert_eq!(project.cue("second").unwrap().start_frame, 107);
    assert_eq!(&project.layers[1..], untouched.as_slice());
    project_file::validate(&project).unwrap();
}

#[test]
fn ripple_respects_group_and_source_bounds_before_mutating_any_cue() {
    use super::{CueCut, CutAction};
    let mut project = project();
    project.assets.last_mut().unwrap().metadata.duration = Some(std::time::Duration::from_secs(4));
    let edit = CueCut {
        cue_id: "first".into(),
        action: CutAction::RippleOut,
        delta: 20,
    };
    assert_eq!(*edit.bounds(&project).unwrap().end(), 10);
    let path = Path::new("test.json");
    let original = project.clone();
    assert!(edit.apply(&mut project, path).is_err());
    assert_eq!(project, original);
    project.layers[0].cues[1].group_id = Some("group".into());
    let original = project.clone();
    let edit = CueCut { delta: -4, ..edit };
    assert!(edit.apply(&mut project, path).is_err());
    assert_eq!(project, original);
}
