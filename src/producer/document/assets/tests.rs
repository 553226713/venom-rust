use std::{fs, num::NonZeroU64, path::PathBuf};

use image::{Rgba, RgbaImage};

use crate::{
    asset_manager::{AssetHealth, sha256},
    model::{
        AssetRef, FrameRate, ImageFormat, MediaCue, Project, ProjectAsset, ProjectLayer, Stage,
    },
    producer::Document,
    project_file,
};

use super::Document as AssetDocument;

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "venom-document-assets-test-{}",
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

fn image(path: &std::path::Path, color: [u8; 4]) {
    RgbaImage::from_pixel(4, 3, Rgba(color)).save(path).unwrap();
}

#[test]
fn import_organise_use_remove_and_undo_keep_asset_state_consistent() {
    let directory = TestDirectory::new();
    let source = directory.0.join("source.png");
    image(&source, [10, 20, 30, 255]);
    let mut document = AssetDocument::create(&directory.project()).unwrap();

    document.import_media(&source).unwrap();
    assert!(document.import_media(&source).is_err());
    let id = document.project().assets[0].id.clone();
    assert!(document.project().assets[0].managed);
    assert_eq!(
        document.asset_status(&id).unwrap().health,
        AssetHealth::Ready
    );

    let folder = document.create_asset_folder("Titles").unwrap();
    document
        .move_assets(std::slice::from_ref(&id), Some(&folder))
        .unwrap();
    document
        .set_asset_tags(&id, ["opening".into(), "title".into()])
        .unwrap();
    assert_eq!(
        document.project().assets[0].folder_id.as_deref(),
        Some(folder.as_str())
    );
    assert_eq!(document.project().assets[0].tags.len(), 2);

    document.place_media(&id, None, 0, "cue".into()).unwrap();
    assert_eq!(
        document.asset_status(&id).unwrap().cue_ids,
        vec!["cue".to_owned()]
    );
    assert!(document.remove_asset(&id).is_err());
    assert!(document.delete_cue("cue", false));
    document.remove_asset(&id).unwrap();
    assert!(document.project().assets.is_empty());

    document.undo();
    assert_eq!(document.project().assets[0].id, id);
    assert_eq!(
        document.project().assets[0].folder_id.as_deref(),
        Some(folder.as_str())
    );
}

#[test]
fn replace_keeps_asset_identity_metadata_and_cue_bindings() {
    let directory = TestDirectory::new();
    let first = directory.0.join("first.png");
    let second = directory.0.join("second.png");
    image(&first, [10, 20, 30, 255]);
    image(&second, [90, 20, 30, 255]);
    let mut document = AssetDocument::create(&directory.project()).unwrap();
    document.import_media(&first).unwrap();
    let old = document.project().assets[0].id.clone();
    let folder = document.create_asset_folder("Titles").unwrap();
    document
        .move_assets(std::slice::from_ref(&old), Some(&folder))
        .unwrap();
    document.set_asset_tags(&old, ["opening".into()]).unwrap();
    document.place_media(&old, None, 0, "cue".into()).unwrap();
    let old_content = document.project().assets[0].content.clone();

    let new = document.replace_asset(&old, &second).unwrap();

    assert_eq!(new, old);
    assert_eq!(
        document.project().cue("cue").unwrap().asset_id.as_ref(),
        Some(&new)
    );
    assert_eq!(document.project().assets.len(), 1);
    let asset = document.project().asset(&old).unwrap();
    assert_ne!(asset.content, old_content);
    assert_eq!(asset.folder_id.as_deref(), Some(folder.as_str()));
    assert_eq!(asset.tags.iter().cloned().collect::<Vec<_>>(), ["opening"]);

    document.undo();
    assert_eq!(
        document.project().cue("cue").unwrap().asset_id.as_ref(),
        Some(&old)
    );
    assert_eq!(document.project().assets.len(), 1);
    assert_eq!(document.project().asset(&old).unwrap().content, old_content);
}

#[test]
fn replace_with_existing_content_reuses_the_existing_library_entry() {
    let directory = TestDirectory::new();
    let first = directory.0.join("first.png");
    let second = directory.0.join("second.png");
    image(&first, [10, 20, 30, 255]);
    image(&second, [90, 20, 30, 255]);
    let mut document = AssetDocument::create(&directory.project()).unwrap();
    document.import_media(&first).unwrap();
    document.import_media(&second).unwrap();
    let first_id = document.project().assets[0].id.clone();
    let second_id = document.project().assets[1].id.clone();
    document
        .place_media(&first_id, None, 0, "cue".into())
        .unwrap();

    let selected = document.replace_asset(&first_id, &second).unwrap();

    assert_eq!(selected, second_id);
    assert_eq!(
        document.project().cue("cue").unwrap().asset_id.as_ref(),
        Some(&second_id)
    );
    assert!(document.project().asset(&first_id).is_some());
    assert!(document.project().asset(&second_id).is_some());
}

#[test]
fn managed_corruption_is_reported_and_exact_content_can_restore_it() {
    let directory = TestDirectory::new();
    let source = directory.0.join("source.png");
    let other = directory.0.join("other.png");
    image(&source, [10, 20, 30, 255]);
    image(&other, [90, 20, 30, 255]);
    let mut document = AssetDocument::create(&directory.project()).unwrap();
    document.import_media(&source).unwrap();
    let asset = document.project().assets[0].clone();
    let object = project_file::asset_path(document.path(), &asset);

    fs::write(&object, b"corrupt").unwrap();
    assert!(document.verify_assets().is_err());
    assert_eq!(
        document.asset_status(&asset.id).unwrap().health,
        AssetHealth::Corrupt
    );
    assert!(document.relink(&asset.id, &other).is_err());
    document.relink(&asset.id, &source).unwrap();
    document.verify_assets().unwrap();
}

#[test]
fn external_media_can_be_collected_into_the_project_store() {
    let directory = TestDirectory::new();
    let source = directory.0.join("external.png");
    image(&source, [10, 20, 30, 255]);
    let project = Project {
        format_version: Project::FORMAT_VERSION,
        id: "project".into(),
        name: "Project".into(),
        frame_rate: FrameRate::new(
            std::num::NonZeroU32::new(30).unwrap(),
            std::num::NonZeroU32::MIN,
        ),
        assets: vec![ProjectAsset {
            id: "external".into(),
            name: "External".into(),
            source: "external.png".into(),
            content: AssetRef::Image {
                id: sha256(&source).unwrap(),
                format: ImageFormat::Png,
            },
            managed: false,
            size_bytes: None,
            metadata: Default::default(),
            folder_id: None,
            tags: Default::default(),
        }],
        asset_folders: Vec::new(),
        layers: vec![ProjectLayer {
            id: "picture".into(),
            name: "Picture".into(),
            settings: Default::default(),
            cues: vec![MediaCue {
                id: "cue".into(),
                start_frame: 0,
                duration_frames: NonZeroU64::new(30).unwrap(),
                source_in_frame: 0,
                asset_id: Some("external".into()),
                surface_id: None,
                output_id: None,
                placement: None,
                group_id: None,
                effects: Default::default(),
            }],
        }],
        stage: Stage::default(),
        scene_objects: vec![],
        calibration_presets: vec![],
        timeline_settings: Default::default(),
    };
    project_file::create(&directory.project(), &project).unwrap();
    let mut document = Document::open(&directory.project()).unwrap();

    assert_eq!(document.collect_external_assets().unwrap(), 1);

    let asset = &document.project().assets[0];
    assert!(asset.managed);
    assert!(asset.source.starts_with("show.assets/objects"));
    assert_eq!(asset.metadata.width, Some(4));
    document.verify_assets().unwrap();
}

#[test]
fn glb_moves_with_project_and_publishes_without_a_media_cue() {
    use crate::{
        asset_manager::AssetPublisher,
        model::{MeshModel, Primitive, SceneObject},
        producer::SceneEdit,
    };
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/triangle.glb");
    let directory = TestDirectory::new();
    let mut doc = Document::create(&directory.project()).unwrap();
    doc.import_media(&source).unwrap();
    let asset = doc.project().assets[0].clone();
    assert!(asset.managed && asset.source.is_relative());
    let object = SceneObject::new(
        Primitive::Glb {
            asset_id: asset.id.clone(),
        },
        "Test".into(),
    );
    doc.execute(SceneEdit::Add(object)).unwrap();
    assert!(doc.remove_asset(&asset.id).is_err());
    let png = directory.0.join("cue.png");
    image(&png, [10, 20, 30, 255]);
    doc.import_media(&png).unwrap();
    let cue = doc.project().assets[1].id.clone();
    doc.place_media(&cue, None, 0, "cue".into()).unwrap();
    doc.save().unwrap();
    drop(doc);
    let moved = TestDirectory::new();
    fs::rename(directory.project(), moved.project()).unwrap();
    fs::rename(directory.0.join("show.assets"), moved.0.join("show.assets")).unwrap();
    let doc = Document::open(&moved.project()).unwrap();
    let model = MeshModel::load(doc.path(), &asset).unwrap();
    assert!(!model.triangles.is_empty() && !model.textures.is_empty());
    let publication = doc.publish().unwrap();
    let show = AssetPublisher::new(doc.path())
        .unwrap()
        .load_show(publication.revision)
        .unwrap();
    assert!(
        show.asset_manifest
            .unwrap()
            .assets
            .iter()
            .any(|entry| entry.content == asset.content)
    );
    fs::write(project_file::asset_path(doc.path(), &asset), b"corrupt").unwrap();
    assert!(doc.publish().is_err());
}

#[test]
fn model_sources_match_managed_assets_and_obj_uv() {
    use crate::model::MeshModel;
    let dir = TestDirectory::new();
    let mut doc = Document::create(&dir.project()).unwrap();
    for name in ["triangle.glb", "column.obj"] {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        doc.import_media(&source).unwrap();
        let asset = doc
            .project()
            .assets
            .iter()
            .find(|a| a.name == name)
            .unwrap();
        assert_eq!(
            fs::read(source).unwrap(),
            fs::read(project_file::asset_path(doc.path(), asset)).unwrap()
        );
    }
    let obj = doc
        .project()
        .assets
        .iter()
        .find(|a| a.name == "column.obj")
        .unwrap();
    let model = MeshModel::load(doc.path(), obj).unwrap();
    assert_eq!(model.triangles.len(), 256);
    assert_eq!(model.triangles[0].1[0], glam::Vec2::Y);
}
