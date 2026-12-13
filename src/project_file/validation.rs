use std::{
    collections::{HashMap, HashSet},
    io,
};

use crate::{
    asset_manager::cache_filename,
    model::{AssetRef, Project},
};

pub fn validate(project: &Project) -> io::Result<()> {
    if project.format_version != Project::FORMAT_VERSION {
        return Err(invalid(format!(
            "Unsupported project version {} (expected {})",
            project.format_version,
            Project::FORMAT_VERSION
        )));
    }
    if project.id.trim().is_empty() || project.name.trim().is_empty() {
        return Err(invalid("Project ID and name are required"));
    }
    let mut markers = HashSet::new();
    for marker in &project.timeline_settings.markers {
        add_id(&mut markers, &marker.id, "marker")?;
        if marker.name.trim().is_empty() {
            return Err(invalid("Marker name is required"));
        }
    }
    if project
        .timeline_settings
        .work_area
        .is_some_and(|area| area.start >= area.end)
    {
        return Err(invalid("Timeline range end must be after the start"));
    }

    let mut section_ids = HashSet::new();
    let mut last_start = None;
    for section in &project.timeline_settings.sections {
        add_id(&mut section_ids, &section.id, "section")?;
        if section.name.trim().is_empty()
            || last_start.is_some_and(|start| start >= section.start_frame)
        {
            return Err(invalid(
                "Sections require a name and distinct, ascending start frames",
            ));
        }
        last_start = Some(section.start_frame);
    }

    let mut assets = HashSet::new();
    let mut folders = HashSet::new();
    for folder in &project.asset_folders {
        add_id(&mut folders, &folder.id, "asset folder")?;
        if folder.name.trim().is_empty() || folder.name.chars().any(char::is_control) {
            return Err(invalid("Asset folders require a name"));
        }
    }
    for asset in &project.assets {
        add_id(&mut assets, &asset.id, "asset")?;
        if asset.name.trim().is_empty() || asset.source.as_os_str().is_empty() {
            return Err(invalid(format!(
                "Asset {:?} needs a name and source file",
                asset.id
            )));
        }
        let valid_hash = match &asset.content {
            AssetRef::Media { id, format } => cache_filename(id, format.extension()).is_some(),
            AssetRef::Image { id, format } => cache_filename(id, format.extension()).is_some(),
            AssetRef::File { id, extension } => {
                cache_filename(id, extension).is_some() && valid_file_extension(extension)
            }
            AssetRef::TestPattern => false,
        };
        if !valid_hash {
            return Err(invalid(format!(
                "Asset {:?} requires a media SHA-256",
                asset.id
            )));
        }
        if asset
            .folder_id
            .as_deref()
            .is_some_and(|id| !folders.contains(id))
        {
            return Err(invalid(format!(
                "Asset {:?} refers to an unknown folder",
                asset.id
            )));
        }
        if asset
            .tags
            .iter()
            .any(|tag| tag.trim().is_empty() || tag.chars().any(char::is_control) || tag.len() > 64)
        {
            return Err(invalid(format!(
                "Asset {:?} contains an invalid tag",
                asset.id
            )));
        }
        if asset.managed
            && (asset.source.is_absolute()
                || asset
                    .source
                    .components()
                    .any(|part| matches!(part, std::path::Component::ParentDir)))
        {
            return Err(invalid(format!(
                "Managed asset {:?} requires a portable relative path",
                asset.id
            )));
        }
    }

    let mut objects = HashSet::new();
    for object in &project.scene_objects {
        add_id(&mut objects, &object.id, "3D object")?;
        object.validate()?;
        if let Some(id) = object.shape.asset_id()
            && !project.assets.iter().any(|a| {
                a.id == id && a.managed && a.content.extension() == object.shape.model_extension()
            })
        {
            return Err(invalid(crate::localization::tr(
                "The scene model requires a matching managed asset",
            )));
        }
    }
    let mut surfaces = HashSet::new();
    for shape in &project.stage.surfaces {
        add_id(&mut surfaces, &shape.id, "projection surface")?;
        shape.validate()?;
    }
    let outputs = validate_outputs(&project.stage)?;
    let mut names = HashSet::new();
    for preset in &project.calibration_presets {
        validate_preset(preset)?;
        if !names.insert(&preset.name) {
            return Err(invalid("This calibration preset name is already in use"));
        }
    }
    let mut layers = HashSet::new();
    let mut cues = HashSet::new();
    let mut groups = HashMap::<&str, usize>::new();
    let playable_assets: HashSet<&str> = project
        .assets
        .iter()
        .filter(|asset| asset.is_playable())
        .map(|asset| asset.id.as_str())
        .collect();
    for layer in &project.layers {
        if let Some(placement) = layer.settings.placement {
            placement.validate()?;
        }
        add_id(&mut layers, &layer.id, "layer")?;
        let mut previous_end = 0;
        for cue in &layer.cues {
            if let Some(placement) = cue.placement {
                placement.validate()?;
            }
            add_id(&mut cues, &cue.id, "cue")?;
            if let Some(group) = cue.group_id.as_deref() {
                if group.trim().is_empty() {
                    return Err(invalid("Cue group ID must not be empty"));
                }
                *groups.entry(group).or_default() += 1;
            }
            if cue.start_frame < previous_end {
                return Err(invalid(format!(
                    "Cue {:?} overlaps its predecessor or is out of order on layer {:?}",
                    cue.id, layer.id
                )));
            }
            previous_end = cue
                .start_frame
                .checked_add(cue.duration_frames.get())
                .ok_or_else(|| invalid(format!("Cue {:?} exceeds the timeline range", cue.id)))?;
            if cue
                .source_in_frame
                .checked_add(cue.duration_frames.get() - 1)
                .is_none()
            {
                return Err(invalid(format!(
                    "Cue {:?} exceeds the source frame range",
                    cue.id
                )));
            }
            if let Some(id) = &cue.asset_id
                && !assets.contains(id.as_str())
            {
                return Err(invalid(format!(
                    "Cue {:?} refers to unknown asset {id:?}",
                    cue.id
                )));
            }
            if let Some(id) = &cue.asset_id
                && !playable_assets.contains(id.as_str())
            {
                return Err(invalid(format!(
                    "Cue {:?} refers to a file that cannot be played on the timeline",
                    cue.id
                )));
            }
            if let Some(id) = &cue.surface_id
                && !surfaces.contains(id.as_str())
            {
                return Err(invalid(format!(
                    "Cue {:?} refers to unknown projection surface {id:?}",
                    cue.id
                )));
            }
            if let Some(id) = &cue.output_id
                && !outputs.contains(id.as_str())
            {
                return Err(invalid(format!(
                    "Cue {:?} refers to unknown output {id:?}",
                    cue.id
                )));
            }
        }
    }
    if groups.values().any(|members| *members < 2) {
        return Err(invalid("A cue group needs at least two members"));
    }
    Ok(())
}

fn valid_file_extension(extension: &str) -> bool {
    !extension.is_empty()
        && extension.len() <= 16
        && extension
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
}

fn add_id<'a>(ids: &mut HashSet<&'a str>, id: &'a str, kind: &str) -> io::Result<()> {
    if id.trim().is_empty() || !ids.insert(id) {
        return Err(invalid(format!("Empty or duplicate {kind} ID {id:?}")));
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

pub(crate) fn validate_preset(preset: &crate::model::CalibrationPreset) -> io::Result<()> {
    if preset.version != 1 {
        return Err(invalid("Unsupported calibration preset version"));
    }
    if preset.name.trim().is_empty()
        || preset.name.trim() != preset.name
        || preset.name.chars().any(char::is_control)
    {
        return Err(invalid("Enter a calibration preset name"));
    }
    if preset.stage.outputs.is_empty()
        || !preset.stage.surfaces.is_empty()
        || preset
            .stage
            .outputs
            .iter()
            .any(|o| o.test_pattern.is_some())
    {
        return Err(invalid("Invalid calibration preset"));
    }
    validate_outputs(&preset.stage)?;
    Ok(())
}

fn validate_outputs(stage: &crate::model::Stage) -> io::Result<HashSet<&str>> {
    let mut outputs = HashSet::new();
    for output in &stage.outputs {
        add_id(&mut outputs, &output.id, "output")?;
        if let Some(p) = &output.projector {
            p.validate()?;
        }
        let mut masks = HashSet::new();
        for mask in &output.masks {
            add_id(&mut masks, &mask.id, "output mask")?;
            mask.validate()?;
        }
        if !stage.contains(output) {
            return Err(invalid(format!(
                "Output {:?} exceeds the stage bounds",
                output.id
            )));
        }
        if let Some(calibration) = &output.calibration {
            calibration
                .validate()
                .map_err(|error| invalid(error.message()))?;
        }
        if let Some(id) = &output.blend_partner
            && !stage.outputs.iter().any(|other| {
                &other.id == id
                    && other.blend_partner.as_ref() == Some(&output.id)
                    && crate::model::BlendOverlap::between(output, other)
                        .is_some_and(|o| o.pixels as f32 <= o.max_pixels())
            })
        {
            return Err(invalid("Invalid blend pair"));
        }
        if !output.edge_blend.validate() {
            return Err(invalid(format!(
                "Output {:?} has invalid edge blend values",
                output.id
            )));
        }
        if !output.black_level.validate() {
            return Err(invalid(format!(
                "Output {:?} has invalid black level values",
                output.id
            )));
        }
        if !output.color.validate() {
            return Err(invalid(format!(
                "Output {:?} has invalid color correction values",
                output.id
            )));
        }
    }

    Ok(outputs)
}
