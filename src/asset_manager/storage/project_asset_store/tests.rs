use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use image::{Rgba, RgbaImage};

use crate::{
    asset_manager::{ProjectAssetStore, StoredAsset},
    model::{AssetRef, Project, ProjectAsset},
};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("venom-asset-store-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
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

fn image(path: &Path, color: [u8; 4]) {
    RgbaImage::from_pixel(4, 3, Rgba(color)).save(path).unwrap();
}

fn ingest(store: &ProjectAssetStore, source: &Path) -> StoredAsset {
    store
        .ingest(source, &AtomicBool::new(false), &mut |_, _| {})
        .unwrap()
}

#[test]
fn ingest_is_content_addressed_portable_and_deduplicated() {
    let directory = TestDirectory::new();
    let project = directory.path().join("show.venom.json");
    let source = directory.path().join("source.png");
    image(&source, [10, 20, 30, 255]);
    let store = ProjectAssetStore::new(&project).unwrap();

    let first = ingest(&store, &source);
    let second = ingest(&store, &source);

    assert_eq!(first, second);
    assert!(matches!(first.content, AssetRef::Image { .. }));
    assert!(first.source.starts_with("show.assets/objects"));
    assert!(!first.source.is_absolute());
    assert_eq!(first.metadata.width, Some(4));
    assert_eq!(first.metadata.height, Some(3));
    assert_eq!(first.size_bytes, source.metadata().unwrap().len());
    let object = directory.path().join(&first.source);
    assert!(object.is_file());
    assert_eq!(
        fs::read_dir(store.root().join("objects")).unwrap().count(),
        1
    );
}

#[test]
fn arbitrary_files_are_stored_as_attachments() {
    let directory = TestDirectory::new();
    let project = directory.path().join("show.venom.json");
    let source = directory.path().join("brief.PDF");
    fs::write(&source, b"%PDF-1.7 attachment").unwrap();
    let store = ProjectAssetStore::new(&project).unwrap();

    let stored = ingest(&store, &source);

    assert!(
        matches!(&stored.content, AssetRef::File { extension, .. } if extension == "pdf"),
        "unexpected content: {:?}",
        stored.content
    );
    assert!(directory.path().join(&stored.source).is_file());
    assert_eq!(stored.size_bytes, source.metadata().unwrap().len());
}

#[test]
fn ingest_repairs_a_corrupt_object_and_restore_requires_exact_content() {
    let directory = TestDirectory::new();
    let project = directory.path().join("show.venom.json");
    let source = directory.path().join("source.png");
    let other = directory.path().join("other.png");
    image(&source, [10, 20, 30, 255]);
    image(&other, [90, 20, 30, 255]);
    let store = ProjectAssetStore::new(&project).unwrap();
    let stored = ingest(&store, &source);
    let object = directory.path().join(&stored.source);

    fs::write(&object, b"corrupt").unwrap();
    let repaired = ingest(&store, &source);
    assert_eq!(repaired, stored);
    assert_eq!(fs::read(&object).unwrap(), fs::read(&source).unwrap());

    fs::remove_file(&object).unwrap();
    let asset = ProjectAsset {
        id: "asset".into(),
        name: "Source".into(),
        source: stored.source.clone(),
        content: stored.content.clone(),
        managed: true,
        size_bytes: Some(stored.size_bytes),
        metadata: stored.metadata.clone(),
        folder_id: None,
        tags: Default::default(),
    };
    assert!(store.restore(&asset, &other).is_err());
    assert!(!object.exists());
    store.restore(&asset, &source).unwrap();
    assert_eq!(fs::read(&object).unwrap(), fs::read(&source).unwrap());
}

#[test]
fn cleanup_removes_only_unreferenced_objects_and_posters() {
    let directory = TestDirectory::new();
    let project_path = directory.path().join("show.venom.json");
    let first = directory.path().join("first.png");
    let second = directory.path().join("second.png");
    image(&first, [10, 20, 30, 255]);
    image(&second, [90, 20, 30, 255]);
    let store = ProjectAssetStore::new(&project_path).unwrap();
    let kept = ingest(&store, &first);
    let removed = ingest(&store, &second);
    let kept_poster = store
        .poster_path(kept.content.content_id().unwrap())
        .unwrap();
    let removed_poster = store
        .poster_path(removed.content.content_id().unwrap())
        .unwrap();
    fs::create_dir_all(kept_poster.parent().unwrap()).unwrap();
    fs::write(&kept_poster, b"kept").unwrap();
    fs::write(&removed_poster, b"removed").unwrap();
    let project = Project {
        format_version: Project::FORMAT_VERSION,
        id: "project".into(),
        name: "Project".into(),
        frame_rate: crate::model::FrameRate::new(
            std::num::NonZeroU32::new(30).unwrap(),
            std::num::NonZeroU32::MIN,
        ),
        assets: vec![ProjectAsset {
            id: "kept".into(),
            name: "Kept".into(),
            source: kept.source.clone(),
            content: kept.content.clone(),
            managed: true,
            size_bytes: Some(kept.size_bytes),
            metadata: kept.metadata.clone(),
            folder_id: None,
            tags: Default::default(),
        }],
        asset_folders: Vec::new(),
        layers: Vec::new(),
        stage: Default::default(),
        scene_objects: vec![],
        calibration_presets: vec![],
        timeline_settings: Default::default(),
    };

    let (count, bytes) = store.cleanup(&project).unwrap();

    assert_eq!(count, 2);
    assert!(bytes > 0);
    assert!(directory.path().join(&kept.source).is_file());
    assert!(!directory.path().join(&removed.source).exists());
    assert!(kept_poster.is_file());
    assert!(!removed_poster.exists());
}

#[test]
fn cleanup_keeps_content_pinned_by_a_published_revision() {
    let directory = TestDirectory::new();
    let project_path = directory.path().join("show.venom.json");
    let source = directory.path().join("published.png");
    image(&source, [10, 20, 30, 255]);
    let store = ProjectAssetStore::new(&project_path).unwrap();
    let stored = ingest(&store, &source);
    let object = directory.path().join(&stored.source);
    let content_id = stored.content.content_id().unwrap().to_owned();
    let project = Project {
        format_version: Project::FORMAT_VERSION,
        id: "project".into(),
        name: "Project".into(),
        frame_rate: crate::model::FrameRate::new(
            std::num::NonZeroU32::new(30).unwrap(),
            std::num::NonZeroU32::MIN,
        ),
        assets: Vec::new(),
        asset_folders: Vec::new(),
        layers: Vec::new(),
        stage: Default::default(),
        scene_objects: vec![],
        calibration_presets: vec![],
        timeline_settings: Default::default(),
    };

    let (removed, _) = store
        .cleanup_with_pins(&project, &BTreeSet::from([content_id]))
        .unwrap();
    assert_eq!(removed, 0);
    assert!(object.is_file());

    let (removed, _) = store.cleanup(&project).unwrap();
    assert_eq!(removed, 1);
    assert!(!object.exists());
}
