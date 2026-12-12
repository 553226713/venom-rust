use std::{fs, path::PathBuf};

use crate::{
    model::Project,
    producer::{EditHistory, EditLabel, MergeKey, ProjectState},
    project_file,
};

use super::Document;

fn project() -> Project {
    serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap()
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("venom-history-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn document(&self) -> Document {
        let path = self.0.join("show.venom.json");
        project_file::create(&path, &project()).unwrap();
        Document::open(&path).unwrap()
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn project_rename_is_undoable_and_dirty_tracks_revisions() {
    let directory = TestDirectory::new();
    let mut document = directory.document();
    assert!(!document.dirty());

    document.rename("Renamed".into()).unwrap();
    assert_eq!(document.project().name, "Renamed");
    assert!(document.dirty());
    assert_eq!(document.undo_label().unwrap().key(), "Rename project");

    let outcome = document.undo().unwrap();
    assert_eq!(outcome.label.key(), "Rename project");
    assert_eq!(document.project().name, "Dual Projection Test");
    assert!(!document.dirty());

    document.redo();
    assert_eq!(document.project().name, "Renamed");
    assert!(document.dirty());

    document.save().unwrap();
    assert!(!document.dirty());
    document.undo();
    assert!(document.dirty());
    document.redo();
    assert!(!document.dirty());
}

#[test]
fn transaction_groups_commands_and_rolls_back_on_error() {
    let directory = TestDirectory::new();
    let mut document = directory.document();
    let original = document.project().clone();

    document
        .transaction(EditLabel::new("Build track"), None, |document| {
            document.add_track();
            let id = document.project().layers.last().unwrap().id.clone();
            document.rename_track(&id, "Renamed track")?;
            Ok(())
        })
        .unwrap();
    assert_eq!(document.project().layers.len(), original.layers.len() + 1);
    assert_eq!(document.history_items().len(), 1);
    document.undo().unwrap();
    assert_eq!(document.project(), &original);

    let result = document.transaction(EditLabel::new("Broken"), None, |document| {
        document.add_track();
        document.rename_track("missing", "Never")?;
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(document.project(), &original);
    assert!(!document.can_undo());
}

#[test]
fn no_op_edits_do_not_create_history() {
    let directory = TestDirectory::new();
    let mut document = directory.document();
    let name = document.project().layers[0].name.clone();
    document.rename_track("picture", &name).unwrap();
    assert!(!document.can_undo());
}

#[test]
fn merge_key_coalesces_a_continuous_edit() {
    let mut project = project();
    let mut history = EditHistory::new(&project);
    let before = ProjectState::capture(&project);
    let merge = MergeKey::new("first", "move");

    project.layers[0].cues[0].start_frame = 1;
    history.record(EditLabel::new("Move cue"), before, Some(merge.clone()));
    let before_second = ProjectState::capture(&project);
    project.layers[0].cues[0].start_frame = 2;
    history.record(EditLabel::new("Move cue"), before_second, Some(merge));

    assert_eq!(history.items().len(), 1);
    history.undo(&mut project).unwrap();
    assert_eq!(project.layers[0].cues[0].start_frame, 0);
}

#[test]
fn history_goto_moves_to_an_arbitrary_revision() {
    let directory = TestDirectory::new();
    let mut document = directory.document();
    document.rename("One".into()).unwrap();
    document.rename("Two".into()).unwrap();
    assert_eq!(document.history_current_index(), 2);

    document.goto_history(0).unwrap();
    assert_eq!(document.project().name, "Dual Projection Test");
    assert_eq!(document.history_current_index(), 0);

    document.goto_history(2).unwrap();
    assert_eq!(document.project().name, "Two");
    assert_eq!(document.history_current_index(), 2);
    assert!(document.dirty());
}

#[test]
fn trimmed_history_keeps_absolute_indices_and_clamps_goto() {
    let mut project = project();
    let mut history = EditHistory::with_limits(&project, 1, usize::MAX);
    let before = ProjectState::capture(&project);
    project.layers[0].cues[0].start_frame = 1;
    history.record(EditLabel::new("Move cue"), before, None);
    let before = ProjectState::capture(&project);
    project.layers[0].cues[0].start_frame = 2;
    history.record(EditLabel::new("Move cue"), before, None);

    assert_eq!(history.base_index(), 1);
    assert_eq!(history.current_index(), 2);
    history.goto(0, &mut project);
    assert_eq!(history.current_index(), 1);
    assert_eq!(project.layers[0].cues[0].start_frame, 1);
}

#[test]
fn a_new_edit_after_undo_discards_the_redo_branch() {
    let directory = TestDirectory::new();
    let mut document = directory.document();
    document.rename("One".into()).unwrap();
    document.rename("Two".into()).unwrap();
    document.undo().unwrap();
    assert!(document.can_redo());

    document.rename("Three".into()).unwrap();
    assert!(!document.can_redo());
    assert_eq!(document.history_items().len(), 2);
    assert_eq!(document.project().name, "Three");
}
