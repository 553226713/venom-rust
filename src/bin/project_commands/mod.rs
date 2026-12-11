use std::{error::Error, path::Path};

use venom::{
    director::{image_show, video_show},
    model::{MediaCue, Project, ProjectAsset, ProjectLayer, Show, Stage},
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
    let asset = match source {
        Some(source) => Some(ProjectAsset {
            video_duration: None,
            id: "media-1".into(),
            name: source
                .file_name()
                .ok_or("Media path requires a file name")?
                .to_string_lossy()
                .into_owned(),
            source: project_file::source_reference(path, source)?,
            content: show.timeline.cue.asset,
        }),
        None => None,
    };
    let project = Project {
        format_version: Project::FORMAT_VERSION,
        id: uuid::Uuid::new_v4().to_string(),
        name: name.into(),
        frame_rate: show.timeline.frame_rate,
        layers: vec![ProjectLayer {
            id: "picture".into(),
            name: "Picture".into(),
            settings: Default::default(),
            cues: vec![MediaCue {
                id: "cue-1".into(),
                start_frame: 0,
                duration_frames: show.timeline.cue.duration_frames,
                source_in_frame: 0,
                asset_id: asset.as_ref().map(|asset| asset.id.clone()),
                surface_id: None,
                output_id: None,
                placement: None,
                group_id: None,
                effects: Default::default(),
            }],
        }],
        assets: asset.into_iter().collect(),
        stage: Stage::default(),
        timeline_settings: Default::default(),
    };
    if !project.assets.is_empty() {
        project_file::check_assets(&project, path)?;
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
