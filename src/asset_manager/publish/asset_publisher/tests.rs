use std::{
    fs,
    path::{Path, PathBuf},
};

use image::{Rgba, RgbaImage};

use crate::{asset_manager::AssetPublisher, producer::Document};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "venom-asset-publisher-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn project(&self) -> PathBuf {
        self.0.join("show.venom.json")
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

#[test]
fn publish_records_asset_references_without_copying_media() {
    let directory = TestDirectory::new();
    let source = directory.0.join("source.png");
    image(&source, [10, 20, 30, 255]);
    let mut document = Document::create(&directory.project()).unwrap();
    document.import_media(&source).unwrap();
    let asset_id = document.project().assets[0].id.clone();
    document
        .place_media(&asset_id, None, 0, "cue".into())
        .unwrap();

    let publisher = AssetPublisher::new(&directory.project()).unwrap();
    let first = document.publish().unwrap();
    assert_eq!(first.revision, 1);
    assert_eq!(first.asset_count, 1);
    assert!(first.package_size_bytes > 0);
    assert!(first.package_size_bytes < 64 * 1024);
    assert!(first.media_size_bytes > 0);
    assert!(first.show_path(publisher.root()).is_file());
    assert!(first.manifest_path(publisher.root()).is_file());
    assert!(first.publication_path(publisher.root()).is_file());
    // Publishing only records references; it never copies media next to the
    // published revision.
    assert!(!first.directory(publisher.root()).join("assets").exists());
    let index = publisher.index().unwrap();
    assert_eq!(index.active, Some(1));
    assert_eq!(index.publications.len(), 1);

    let show = publisher.load_show(1).unwrap();
    assert_eq!(show.revision, 1);
    let manifest = show.asset_manifest.unwrap();
    assert!(manifest.is_valid());
    assert_eq!(manifest.assets.len(), 1);

    let second = document.publish().unwrap();
    assert_eq!(second.revision, 2);
    // Publishing a later revision does not take it on air automatically.
    assert_eq!(publisher.index().unwrap().active, Some(1));
    let pinned = publisher.pinned_content_ids().unwrap();
    assert!(pinned.contains(manifest.assets[0].content.content_id().unwrap()));

    assert!(publisher.load_show(1).is_ok());
    assert!(publisher.load_show(2).is_ok());

    publisher.activate(2).unwrap();
    assert_eq!(publisher.index().unwrap().active, Some(2));
    assert!(publisher.delete(2).is_err());

    let labeled = publisher
        .set_label(1, Some("Opening night".into()))
        .unwrap();
    assert_eq!(labeled.label.as_deref(), Some("Opening night"));
    publisher.delete(1).unwrap();
    assert!(!publisher.revision_directory(1).exists());
    assert_eq!(publisher.index().unwrap().publications.len(), 1);
}

#[test]
fn prune_keeps_the_newest_broadcast_and_labeled_publications() {
    let directory = TestDirectory::new();
    let source = directory.0.join("source.png");
    image(&source, [40, 50, 60, 255]);
    let mut document = Document::create(&directory.project()).unwrap();
    document.import_media(&source).unwrap();
    let asset_id = document.project().assets[0].id.clone();
    document
        .place_media(&asset_id, None, 0, "cue".into())
        .unwrap();

    let publisher = AssetPublisher::new(&directory.project()).unwrap();
    for revision in 1..=4 {
        assert_eq!(document.publish().unwrap().revision, revision);
    }
    publisher.set_label(1, Some("Archive".into())).unwrap();
    publisher.activate(2).unwrap();

    assert_eq!(publisher.prune(1).unwrap(), vec![3]);
    assert!(publisher.revision_directory(1).exists());
    assert!(publisher.revision_directory(2).exists());
    assert!(!publisher.revision_directory(3).exists());
    assert!(publisher.revision_directory(4).exists());
    assert_eq!(publisher.index().unwrap().publications.len(), 3);
}
