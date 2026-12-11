use std::{io, num::NonZeroU64, path::Path};

use crate::{
    media::VideoProbe,
    model::{AssetRef, FrameRate, MediaCue, MediaEnd, Project, ProjectAsset},
    project_file,
};

use super::{Document, media_edit};

const PREFIX: &str = "VENOM-SHOW/1\n";
const MAX_BYTES: usize = 65_536;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowClipboard {
    frame_rate: FrameRate,
    cue: Option<MediaCue>,
    asset: Option<ProjectAsset>,
}

impl ShowClipboard {
    pub fn copy_cue(document: &Document, id: &str) -> io::Result<String> {
        let cue = document
            .project()
            .cue(id)
            .ok_or_else(|| invalid("Cue no longer exists"))?;
        let asset = cue
            .asset_id
            .as_deref()
            .map(|id| absolute_asset(document, id))
            .transpose()?;
        Self {
            frame_rate: document.project().frame_rate,
            cue: Some(MediaCue {
                group_id: None,
                ..cue.clone()
            }),
            asset,
        }
        .encode()
    }

    pub fn copy_media(document: &Document, id: &str) -> io::Result<String> {
        Self {
            frame_rate: document.project().frame_rate,
            cue: None,
            asset: Some(absolute_asset(document, id)?),
        }
        .encode()
    }

    pub fn is_show_data(text: &str) -> bool {
        text.starts_with(PREFIX)
    }

    pub fn parse(text: &str) -> io::Result<Self> {
        let body = text
            .strip_prefix(PREFIX)
            .filter(|body| body.len() <= MAX_BYTES)
            .ok_or_else(|| invalid("Copy a Venom cue or media item first"))?;
        serde_json::from_str(body).map_err(io::Error::from)
    }

    fn encode(&self) -> io::Result<String> {
        let body = serde_json::to_string(self)?;
        if body.len() > MAX_BYTES {
            return Err(invalid("Clipboard data is too large"));
        }
        Ok(format!("{PREFIX}{body}"))
    }

    pub(super) fn paste_media(
        &self,
        project: &mut Project,
        path: &Path,
    ) -> io::Result<(String, bool)> {
        let asset = self
            .asset
            .as_ref()
            .ok_or_else(|| invalid("The clipboard cue has no source media"))?;
        let (asset, is_new) = prepare_asset(project, path, asset)?;
        let id = asset.id.clone();
        if is_new {
            project.assets.push(asset);
        }
        Ok((id, is_new))
    }

    pub(super) fn paste_cue(
        &self,
        project: &mut Project,
        path: &Path,
        track: Option<&str>,
        at: u64,
        id: String,
    ) -> io::Result<bool> {
        let mut cue = self
            .cue
            .clone()
            .ok_or_else(|| invalid("Copy a timeline cue before pasting onto a track"))?;
        if cue.asset_id.as_ref() != self.asset.as_ref().map(|asset| &asset.id) {
            return Err(invalid(
                "The cue's source media is missing from the clipboard",
            ));
        }
        if let Some(output) = &cue.output_id
            && !project
                .stage
                .outputs
                .iter()
                .any(|target| &target.id == output)
        {
            return Err(invalid("The cue's output is missing from this show"));
        }
        if cue
            .surface_id
            .as_ref()
            .is_some_and(|id| !project.stage.surfaces.iter().any(|shape| shape.id == *id))
        {
            cue.surface_id = None;
        }
        let asset = self
            .asset
            .as_ref()
            .map(|asset| prepare_asset(project, path, asset))
            .transpose()?;
        let start = u128::from(cue.source_in_frame);
        let end = start + u128::from(cue.duration_frames.get());
        if end > u128::from(u64::MAX) + 1 {
            return Err(invalid("Cue exceeds the source frame range"));
        }
        let mut target_start = self.frame_rate.convert_frame(start, project.frame_rate);
        let mut target_end = self.frame_rate.convert_frame(end, project.frame_rate);
        if let Some((asset, _)) = &asset
            && matches!(asset.content, AssetRef::Media { .. })
        {
            let video = VideoProbe::open(&project_file::asset_path(path, asset))?;
            if cue.effects.media_end == MediaEnd::Fit
                && end > self.frame_rate.covering_frames(video.duration)
            {
                return Err(invalid("Cue extends past the end of the source video"));
            }
            let limit = project.frame_rate.covering_frames(video.duration);
            if cue.effects.media_end == MediaEnd::Fit {
                target_start = target_start.min(limit - 1);
                target_end = target_end.min(limit);
            }
        }
        target_end = target_end.max(target_start + 1);
        cue.source_in_frame =
            u64::try_from(target_start).map_err(|_| invalid("Source frame is too large"))?;
        let length = u64::try_from(target_end - target_start)
            .map_err(|_| invalid("Cue duration is too large"))?;
        if target_end > u128::from(u64::MAX) + 1 {
            return Err(invalid("Cue exceeds the source frame range"));
        }
        let convert = |frame| {
            u64::try_from(
                self.frame_rate
                    .convert_frame(u128::from(frame), project.frame_rate),
            )
            .map_err(|_| invalid("Effect frame is too large"))
        };
        cue.effects.fade_in_frames = convert(cue.effects.fade_in_frames)?;
        cue.effects.fade_out_frames = convert(cue.effects.fade_out_frames)?;
        cue.effects.crossfade_frames = convert(cue.effects.crossfade_frames)?;
        cue.effects.loop_in_frame = cue.effects.loop_in_frame.map(convert).transpose()?;
        cue.id = id;
        cue.group_id = None;
        cue.start_frame = at;
        cue.duration_frames = NonZeroU64::new(length).unwrap();
        cue.asset_id = asset.as_ref().map(|(asset, _)| asset.id.clone());
        media_edit::insert_cue(project, track, cue)?;
        if let Some((asset, true)) = asset {
            project.assets.push(asset);
            return Ok(true);
        }
        Ok(false)
    }
}

fn absolute_asset(document: &Document, id: &str) -> io::Result<ProjectAsset> {
    let mut asset = document
        .project()
        .assets
        .iter()
        .find(|asset| asset.id == id)
        .cloned()
        .ok_or_else(|| invalid("Media no longer exists"))?;
    asset.source = project_file::asset_path(document.path(), &asset);
    Ok(asset)
}

fn prepare_asset(
    project: &Project,
    path: &Path,
    copied: &ProjectAsset,
) -> io::Result<(ProjectAsset, bool)> {
    if let Some(asset) = project
        .assets
        .iter()
        .find(|asset| asset.content == copied.content)
    {
        project_file::check_asset(asset, &project_file::asset_path(path, asset))?;
        return Ok((asset.clone(), false));
    }
    if !copied.source.is_absolute() {
        return Err(invalid("The clipboard media needs an absolute file path"));
    }
    let mut asset = media_edit::import(path, &copied.source)?;
    if asset.content != copied.content {
        return Err(invalid("The clipboard media file has changed"));
    }
    if !copied.name.trim().is_empty() {
        asset.name.clone_from(&copied.name);
    }
    Ok((asset, true))
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests;
