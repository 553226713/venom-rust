use super::{AssetPublisher, ProjectAssetStore, copy_with_hash};
use crate::{
    model::{AssetRef, Project},
    project_file,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// Export only programme data and verified media. Machine-local settings and
/// physical display bindings deliberately stay on the originating computer.
pub fn archive_project(
    project: &Project,
    path: &Path,
    parent: &Path,
    revision: Option<u64>,
) -> io::Result<PathBuf> {
    project_file::validate(project)?;
    let id = uuid::Uuid::new_v4();
    let staging = parent.join(format!(".{id}.part"));
    let destination = parent.join(format!("Venom-{id}"));
    fs::create_dir(&staging)?;
    let result = (|| {
        let output = staging.join("show.venom.json");
        let store = ProjectAssetStore::new(&output)?;
        let source_store = ProjectAssetStore::new(path)?;
        let mut copy = project.clone();
        for asset in &mut copy.assets {
            let source = project_file::asset_path(path, asset);
            let object = transfer(&store, &asset.content, &source)?;
            asset.managed = true;
            asset.source = store.relative_path(&object)?;
        }
        if let Some(revision) = revision {
            let publisher = AssetPublisher::new(path)?;
            let snapshot = publisher.load_show(revision)?;
            let manifest = snapshot
                .asset_manifest
                .filter(|m| m.show_id == project.id && m.show_revision == revision)
                .ok_or_else(|| io::Error::other("Invalid archive revision"))?;
            for item in manifest.assets {
                if item.content.content_id().is_some() {
                    transfer(
                        &store,
                        &item.content,
                        &source_store.object_path(&item.content)?,
                    )?;
                }
            }
            let directory = AssetPublisher::new(&output)?.revision_directory(revision);
            fs::create_dir_all(&directory)?;
            for file in ["show.json", "manifest.json", "publication.json", ".ready"] {
                fs::copy(
                    publisher.revision_directory(revision).join(file),
                    directory.join(file),
                )?;
            }
            AssetPublisher::new(&output)?.load_show(revision)?;
        }
        project_file::create(&output, &copy)?;
        project_file::check_assets(&copy, &output)?;
        fs::rename(&staging, &destination)?;
        Ok(destination.join("show.venom.json"))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}
fn transfer(store: &ProjectAssetStore, asset: &AssetRef, source: &Path) -> io::Result<PathBuf> {
    let object = store.object_path(asset)?;
    if object.is_file() {
        return Ok(object);
    }
    fs::create_dir_all(object.parent().unwrap())?;
    let hash = copy_with_hash(source, &object, &AtomicBool::new(false), &mut |_, _| {})?;
    if Some(hash.as_str()) != asset.content_id() {
        return Err(io::Error::other("SHA-256 mismatch"));
    }
    Ok(object)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn self_contained_archive_survives_source_removal() {
        let parent = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&parent).unwrap();
        let path = parent.join("original.venom.json");
        let mut doc = crate::producer::Document::create(&path).unwrap();
        let png = parent.join("frame.png");
        image::RgbImage::new(8, 8).save(&png).unwrap();
        doc.import_media(&png).unwrap();
        let id = doc.project().assets[0].id.clone();
        doc.place_media(&id, None, 0, "cue".into()).unwrap();
        doc.import_media(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/triangle.glb"),
        )
        .unwrap();
        doc.save().unwrap();
        let source = archive_project(doc.project(), &path, &parent, None).unwrap();
        let revision = AssetPublisher::new(&source)
            .unwrap()
            .publish()
            .unwrap()
            .revision;
        let draft = project_file::load(&source).unwrap();
        let output = archive_project(&draft, &source, &parent, Some(revision)).unwrap();
        fs::remove_dir_all(source.parent().unwrap()).unwrap();
        let restored = project_file::load(&output).unwrap();
        assert!(
            restored
                .assets
                .iter()
                .all(|a| a.managed && a.source.is_relative())
        );
        project_file::check_assets(&restored, &output).unwrap();
        crate::director::prepare_revision(&restored, &output, &parent.join("cache"), revision)
            .unwrap();
        let lost = project_file::asset_path(&output, &restored.assets[0]);
        let renamed = parent.join("renamed");
        fs::create_dir(&renamed).unwrap();
        fs::rename(lost, renamed.join("unknown.bin")).unwrap();
        let mut document = crate::producer::Document::open(&output).unwrap();
        assert_eq!(document.relink_folder(&renamed).unwrap(), (1, 0));
        project_file::check_assets(document.project(), &output).unwrap();
        let publisher = AssetPublisher::new(&output).unwrap();
        let snapshot = publisher.revision_directory(revision).join("show.json");
        let mut bytes = fs::read(&snapshot).unwrap();
        bytes.push(b' ');
        fs::write(snapshot, bytes).unwrap();
        assert!(publisher.load_show(revision).is_err());
        fs::remove_dir_all(parent).unwrap();
    }
}
