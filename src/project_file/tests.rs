use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{check_assets, create, load, relink_asset, save, validate};
use crate::{
    asset_manager::sha256,
    model::{AssetRef, Project, ProjectAsset, VideoFormat},
};

fn sample() -> Project {
    serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap()
}

fn managed_asset() -> ProjectAsset {
    ProjectAsset {
        id: "managed".into(),
        name: "Managed".into(),
        source: "show.assets/objects/aa/content.png".into(),
        content: AssetRef::Image {
            id: "aa".repeat(32),
            format: crate::model::ImageFormat::Png,
        },
        managed: true,
        size_bytes: Some(4),
        metadata: Default::default(),
        folder_id: None,
        tags: Default::default(),
    }
}

#[test]
fn dual_projector_layout_and_adjacent_cues_are_valid() {
    let mut project = sample();
    validate(&project).unwrap();
    let layer = &project.layers[0];
    assert_eq!(layer.cue_at(99).unwrap().id, "first");
    assert_eq!(layer.cue_at(100).unwrap().id, "second");
    assert_eq!(layer.cue_at(100).unwrap().source_frame_at(100), Some(0));
    assert!(layer.cue_at(900).is_none());

    project.layers[0].cues[1].start_frame = 99;
    assert!(
        validate(&project)
            .unwrap_err()
            .to_string()
            .contains("overlaps")
    );
    project.layers[0].cues[1].start_frame = 100;
    project.layers[0].cues[1].output_id = Some("missing".into());
    assert!(
        validate(&project)
            .unwrap_err()
            .to_string()
            .contains("unknown output")
    );
    project.layers[0].cues[1].output_id = None;
    project.stage.outputs[0].calibration = Some(crate::model::ScreenCalibration::from_corners([
        (0.0, 0.0),
        (1.0, 1.0),
        (0.6, 0.2),
        (0.0, 1.0),
    ]));
    assert!(
        validate(&project)
            .unwrap_err()
            .to_string()
            .contains("cannot cross")
    );
}

#[test]
fn arbitrary_file_assets_are_valid_but_cannot_be_placed_on_timeline() {
    let mut project = sample();
    project.assets.push(ProjectAsset {
        id: "brief".into(),
        name: "brief.pdf".into(),
        source: "show.assets/objects/ab/content.pdf".into(),
        content: AssetRef::File {
            id: "ab".repeat(32),
            extension: "pdf".into(),
        },
        managed: true,
        size_bytes: Some(4),
        metadata: Default::default(),
        folder_id: None,
        tags: Default::default(),
    });
    validate(&project).unwrap();

    project.layers[0].cues[0].asset_id = Some("brief".into());
    assert!(
        validate(&project)
            .unwrap_err()
            .to_string()
            .contains("cannot be played")
    );
}

#[test]
fn save_reopens_and_invalid_edits_leave_the_existing_file_intact() {
    let directory = TestDirectory::new();
    let path = directory.path().join("show.venom.json");
    let mut project = sample();
    create(&path, &project).unwrap();
    assert_eq!(load(&path).unwrap(), project);
    assert_eq!(
        create(&path, &project).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );

    project.stage.outputs[1].x += 1;
    assert!(save(&path, &project).is_err());
    let expected = sample();
    assert_eq!(load(&path).unwrap(), expected);

    project.stage.outputs[1].x -= 1;
    project.name = "Saved name".into();
    save(&path, &project).unwrap();
    assert_eq!(load(&path).unwrap(), project);
}

#[test]
fn relink_preserves_identity_and_requires_exact_content() {
    let directory = TestDirectory::new();
    let path = directory.path().join("show.venom.json");
    let source = directory.path().join("source.mp4");
    let replacement = directory.path().join("moved.mp4");
    fs::write(&source, b"original file").unwrap();
    let mut project = sample();
    project.assets.push(ProjectAsset {
        id: "intro".into(),
        name: "Intro".into(),
        source: "source.mp4".into(),
        content: AssetRef::Media {
            id: sha256(&source).unwrap(),
            format: VideoFormat::Mp4,
        },
        managed: false,
        size_bytes: None,
        metadata: Default::default(),
        folder_id: None,
        tags: Default::default(),
    });
    project.layers[0].cues[0].asset_id = Some("intro".into());
    create(&path, &project).unwrap();
    check_assets(&project, &path).unwrap();

    fs::write(&replacement, b"different file").unwrap();
    assert!(relink_asset(&mut project, &path, "intro", &replacement).is_err());
    assert_eq!(project, load(&path).unwrap());

    fs::remove_file(&replacement).unwrap();
    fs::rename(&source, &replacement).unwrap();
    assert_eq!(
        check_assets(&project, &path).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    relink_asset(&mut project, &path, "intro", &replacement).unwrap();
    save(&path, &project).unwrap();
    let reopened = load(&path).unwrap();
    check_assets(&reopened, &path).unwrap();
    assert_eq!(reopened.assets[0].id, "intro");
    assert_eq!(reopened.assets[0].source, Path::new("moved.mp4"));
}

#[test]
fn rejects_a_future_version_before_parsing_its_body() {
    let directory = TestDirectory::new();
    let path = directory.path().join("future.venom.json");
    fs::write(&path, r#"{"format_version":2,"new_field":[1]}"#).unwrap();
    assert!(
        load(&path)
            .unwrap_err()
            .to_string()
            .contains("Unsupported project version 2")
    );
}

#[test]
fn asset_catalog_rejects_non_portable_paths_unknown_folders_and_invalid_tags() {
    let mut project = sample();
    project.assets.push(managed_asset());
    validate(&project).unwrap();

    let mut portable = project.clone();
    portable.assets[0].source = "/absolute/content.png".into();
    assert!(
        validate(&portable)
            .unwrap_err()
            .to_string()
            .contains("portable relative path")
    );

    let mut parent = project.clone();
    parent.assets[0].source = "../content.png".into();
    assert!(
        validate(&parent)
            .unwrap_err()
            .to_string()
            .contains("portable relative path")
    );

    let mut folder = project.clone();
    folder.assets[0].folder_id = Some("missing".into());
    assert!(
        validate(&folder)
            .unwrap_err()
            .to_string()
            .contains("unknown folder")
    );

    let mut tags = project;
    tags.assets[0].tags.insert("line\nbreak".into());
    assert!(
        validate(&tags)
            .unwrap_err()
            .to_string()
            .contains("invalid tag")
    );
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("venom-project-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
