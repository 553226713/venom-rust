use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use venom::{
    asset_manager::{AssetImporter, AssetPublisher, ImportOutcome},
    director::{image_show, video_show},
    model::{MediaCue, Project, ProjectLayer, Show, Stage},
    producer::Document,
    project_file,
};

pub fn init(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let (path, source, show) = match args.as_slice() {
        [path] => (Path::new(path), None, Show::test_pattern()),
        [path, media] => {
            let source = Path::new(media);
            (Path::new(path), Some(source), video_show(source)?.0)
        }
        [path, media, seconds] => {
            let source = Path::new(media);
            (
                Path::new(path),
                Some(source),
                image_show(source, seconds.parse()?)?.0,
            )
        }
        _ => return Err("Usage: venom-director init-project FILE [MP4 | IMAGE SECONDS]".into()),
    };
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.trim().is_empty())
        .ok_or("Project path requires a file name")?;
    let mut project = Project {
        format_version: Project::FORMAT_VERSION,
        id: uuid::Uuid::new_v4().to_string(),
        name: name.into(),
        frame_rate: show.timeline.frame_rate,
        assets: Vec::new(),
        asset_folders: Vec::new(),
        layers: vec![ProjectLayer {
            id: "picture".into(),
            name: "Picture".into(),
            settings: Default::default(),
            cues: vec![MediaCue {
                id: "cue-1".into(),
                start_frame: 0,
                duration_frames: show.timeline.cue.duration_frames,
                source_in_frame: 0,
                asset_id: None,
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
    if let Some(source) = source {
        let results = AssetImporter::new(path, &project)?.import(
            vec![source.to_owned()],
            &AtomicBool::new(false),
            &mut |_| {},
        );
        let mut asset = None;
        for result in results {
            match result.outcome {
                ImportOutcome::Imported(imported) => asset = Some(*imported),
                ImportOutcome::Failed { error } => return Err(error.into()),
                ImportOutcome::Duplicate { .. } | ImportOutcome::Cancelled => {}
            }
        }
        let asset = asset.ok_or("Media import produced no asset")?;
        project.layers[0].cues[0].asset_id = Some(asset.id.clone());
        project.assets.push(asset);
    }
    project_file::create(path, &project)?;
    println!("Created {}", path.display());
    Ok(())
}

pub fn validate(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path] = args.as_slice() else {
        return Err("Usage: venom-director validate-project FILE".into());
    };
    let path = Path::new(path);
    let project = project_file::load(path)?;
    project_file::check_assets(&project, path)?;
    println!("Valid project: {}", project.name);
    Ok(())
}

pub fn relink(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path, asset_id, source] = args.as_slice() else {
        return Err("Usage: venom-director relink-asset FILE ASSET_ID PATH".into());
    };
    let path = Path::new(path);
    let mut project = project_file::load(path)?;
    project_file::relink_asset(&mut project, path, asset_id, Path::new(source))?;
    project_file::save(path, &project)?;
    println!("Relinked {asset_id} in {}", path.display());
    Ok(())
}

pub fn import_assets(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path, sources @ ..] = args.as_slice() else {
        return Err("Usage: venom-director import-assets FILE SOURCE...".into());
    };
    if sources.is_empty() {
        return Err("Usage: venom-director import-assets FILE SOURCE...".into());
    }
    let mut document = Document::open(Path::new(path))?;
    let results = AssetImporter::new(document.path(), document.project())?.import(
        sources.iter().map(PathBuf::from).collect(),
        &AtomicBool::new(false),
        &mut |_| {},
    );
    let mut failures = Vec::new();
    for result in &results {
        if let ImportOutcome::Failed { error } = &result.outcome {
            failures.push(format!("{}: {error}", result.source.display()));
        }
    }
    let (imported, duplicate, failed) = document.apply_import_results(results);
    document.save()?;
    println!("Imported {imported}, skipped {duplicate} duplicate(s), failed {failed}");
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n").into())
    }
}

pub fn collect_assets(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path] = args.as_slice() else {
        return Err("Usage: venom-director collect-assets FILE".into());
    };
    let mut document = Document::open(Path::new(path))?;
    let count = document.collect_external_assets()?;
    document.save()?;
    println!("Collected {count} media item(s)");
    Ok(())
}

pub fn verify_assets(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path] = args.as_slice() else {
        return Err("Usage: venom-director verify-assets FILE".into());
    };
    Document::open(Path::new(path))?.verify_assets()?;
    println!("Media checks passed");
    Ok(())
}

pub fn clean_assets(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path] = args.as_slice() else {
        return Err("Usage: venom-director clean-assets FILE".into());
    };
    let mut document = Document::open(Path::new(path))?;
    let (count, bytes) = document.clean_unused_assets()?;
    println!("Removed {count} unused object(s), {bytes} bytes");
    Ok(())
}

pub fn publish(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path] = args.as_slice() else {
        return Err("Usage: venom-director publish-project FILE".into());
    };
    let path = Path::new(path);
    let publisher = AssetPublisher::new(path)?;
    let published = publisher.publish()?;
    println!(
        "Published revision {} · {} asset(s) · {} package · {} referenced",
        published.revision,
        published.asset_count,
        size_text(published.package_size_bytes),
        size_text(published.media_size_bytes)
    );
    println!(
        "Package: {}",
        published.directory(publisher.root()).display()
    );
    println!("Assets: referenced in place; no media was copied");
    println!("Manifest: {}", published.manifest_digest);
    println!("Package digest: {}", published.package_digest);
    Ok(())
}

pub fn publications(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path] = args.as_slice() else {
        return Err("Usage: venom-director publications FILE".into());
    };
    let publisher = AssetPublisher::new(Path::new(path))?;
    let index = publisher.index()?;
    for publication in index.newest_first() {
        let status = if index.active == Some(publication.revision) {
            "ACTIVE"
        } else {
            "READY"
        };
        println!(
            "{:06}  {}  {} asset(s)  {} package  {} referenced  {}",
            publication.revision,
            publication.label.as_deref().unwrap_or("-"),
            publication.asset_count,
            size_text(publication.package_size_bytes),
            size_text(publication.media_size_bytes),
            status
        );
    }
    Ok(())
}

pub fn activate(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path, revision] = args.as_slice() else {
        return Err("Usage: venom-director activate-revision FILE REVISION".into());
    };
    let publisher = AssetPublisher::new(Path::new(path))?;
    let publication = publisher.activate(revision.parse()?)?;
    println!("Activated revision {}", publication.revision);
    Ok(())
}

pub fn label(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path, revision, label] = args.as_slice() else {
        return Err("Usage: venom-director label-revision FILE REVISION LABEL".into());
    };
    let publisher = AssetPublisher::new(Path::new(path))?;
    let publication = publisher.set_label(revision.parse()?, Some(label.clone()))?;
    println!("Labelled revision {} as {:?}", publication.revision, label);
    Ok(())
}

pub fn prune_publications(args: Vec<String>) -> Result<(), Box<dyn Error>> {
    let [path, keep] = args.as_slice() else {
        return Err("Usage: venom-director prune-publications FILE KEEP".into());
    };
    let publisher = AssetPublisher::new(Path::new(path))?;
    let deleted = publisher.prune(keep.parse()?)?;
    println!("Removed {} publication(s)", deleted.len());
    Ok(())
}

fn size_text(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * KB;
    const GB: f64 = 1024.0 * MB;
    let bytes = bytes as f64;
    if bytes >= GB {
        format!("{:.1} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes / KB)
    } else {
        format!("{bytes:.0} B")
    }
}
