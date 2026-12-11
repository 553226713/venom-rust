use std::{
    collections::HashSet,
    io,
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use crate::{
    media::VideoProbe,
    model::{AssetRef, FrameRange, FrameRate, Project, Stage, TimelineMarker},
    project_file,
};

use super::{
    CueBatch, CueEdit, ScreenEdit, SectionEdit, ShowClipboard, TimelineAnnotation, TrackEdit,
    media_edit,
    timeline_edit::{self, TimelineHistory, TimelineState},
};

#[derive(Clone)]
pub struct Document {
    path: PathBuf,
    project: Project,
    dirty: bool,
    timeline: TimelineHistory,
    missing_assets: HashSet<String>,
}

impl Document {
    pub fn create(path: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| {
                name.strip_suffix(".venom.json")
                    .or_else(|| name.strip_suffix(".json"))
            })
            .filter(|name| !name.trim().is_empty())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Enter a project name ending in .venom.json",
                )
            })?;
        let project = Project {
            format_version: Project::FORMAT_VERSION,
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_owned(),
            frame_rate: FrameRate::new(NonZeroU32::new(30).unwrap(), NonZeroU32::MIN),
            assets: Vec::new(),
            layers: Vec::new(),
            stage: Stage::default(),
            timeline_settings: Default::default(),
        };
        project_file::create(&path, &project)?;
        Ok(Self {
            path,
            timeline: TimelineHistory::new(&project),
            project,
            dirty: false,
            missing_assets: HashSet::new(),
        })
    }

    pub fn import_media(&mut self, source: &Path) -> io::Result<()> {
        let asset = media_edit::import(&self.path, source)?;
        if self
            .project
            .assets
            .iter()
            .any(|existing| existing.content == asset.content)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "This media is already in the library",
            ));
        }
        self.project.assets.push(asset);
        self.dirty = true;
        Ok(())
    }

    pub fn rename_asset(&mut self, id: &str, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a media name",
            ));
        }
        let asset = self
            .project
            .assets
            .iter_mut()
            .find(|asset| asset.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Media no longer exists"))?;
        if asset.name != name {
            asset.name = name.to_owned();
            self.dirty = true;
        }
        Ok(())
    }

    pub fn place_media(
        &mut self,
        id: &str,
        track: Option<&str>,
        frame: u64,
        cue_id: String,
    ) -> io::Result<()> {
        let previous = TimelineState::capture(&self.project);
        media_edit::place(
            &mut self.project,
            &self.path,
            id,
            track,
            frame,
            (cue_id, None),
        )?;
        self.timeline.record(previous);
        Ok(())
    }

    pub fn place_stage_media(
        &mut self,
        asset: &str,
        frame: u64,
        cue_id: String,
        placement: crate::model::VisualPlacement,
        surface: Option<String>,
    ) -> io::Result<()> {
        placement.validate()?;
        if surface.as_ref().is_some_and(|id| {
            !self
                .project
                .stage
                .surfaces
                .iter()
                .any(|shape| shape.id == *id)
        }) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Projection surface no longer exists",
            ));
        }
        let previous = TimelineState::capture(&self.project);
        let track = media_edit::new_track(&self.project);
        let track_id = track.id.clone();
        self.project.layers.push(track);
        let result = media_edit::place(
            &mut self.project,
            &self.path,
            asset,
            Some(&track_id),
            frame,
            (cue_id, Some(placement)),
        );
        if result.is_err() {
            self.project.layers.pop();
        } else {
            if let Some(cue) = self
                .project
                .layers
                .last_mut()
                .and_then(|track| track.cues.first_mut())
            {
                cue.surface_id = surface;
            }
            self.timeline.record(previous);
        }
        result
    }

    pub fn add_track(&mut self) {
        let previous = TimelineState::capture(&self.project);
        let track = media_edit::new_track(&self.project);
        self.project.layers.push(track);
        self.timeline.record(previous);
    }

    pub fn edit_section(&mut self, edit: SectionEdit) -> io::Result<()> {
        let previous = TimelineState::capture(&self.project);
        let duration = self.project.duration_frames();
        edit.apply(&mut self.project.timeline_settings.sections, duration)?;
        if !previous.matches(&self.project) {
            self.timeline.record(previous);
        }
        Ok(())
    }

    pub fn annotate_timeline(&mut self, edit: TimelineAnnotation) -> io::Result<()> {
        let duration = self.project.duration_frames();
        let current = &self.project.timeline_settings;
        let mut settings = current.clone();
        let range = settings
            .work_area
            .and_then(|area| area.bounded(duration))
            .unwrap_or(FrameRange {
                start: 0,
                end: duration,
            });
        let missing = || io::Error::new(io::ErrorKind::NotFound, "Marker no longer exists");
        match edit {
            TimelineAnnotation::AddMarker(frame) => {
                let frame = frame.min(duration.saturating_sub(1));
                let number = (1..)
                    .find(|index| {
                        !settings
                            .markers
                            .iter()
                            .any(|marker| marker.name == format!("Marker {index}"))
                    })
                    .unwrap();
                settings.markers.push(TimelineMarker {
                    id: uuid::Uuid::new_v4().to_string(),
                    frame,
                    name: format!("Marker {number}"),
                });
            }
            TimelineAnnotation::MoveMarker { id, frame } => {
                settings
                    .markers
                    .iter_mut()
                    .find(|marker| marker.id == id)
                    .ok_or_else(missing)?
                    .frame = frame.min(duration.saturating_sub(1));
            }
            TimelineAnnotation::RenameMarker { id, name } => {
                if name.trim().is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Enter a marker name",
                    ));
                }
                settings
                    .markers
                    .iter_mut()
                    .find(|marker| marker.id == id)
                    .ok_or_else(missing)?
                    .name = name.trim().into();
            }
            TimelineAnnotation::RemoveMarker(id) => {
                let index = settings
                    .markers
                    .iter()
                    .position(|marker| marker.id == id)
                    .ok_or_else(missing)?;
                settings.markers.remove(index);
            }
            TimelineAnnotation::SetIn(frame) if frame < duration => {
                settings.work_area = Some(FrameRange {
                    start: frame,
                    end: if range.end > frame {
                        range.end
                    } else {
                        duration
                    },
                });
            }
            TimelineAnnotation::SetOut(frame) if frame > 0 && frame <= duration => {
                settings.work_area = Some(FrameRange {
                    start: if range.start < frame { range.start } else { 0 },
                    end: frame,
                });
            }
            TimelineAnnotation::SetIn(_) | TimelineAnnotation::SetOut(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Set the loop boundary within the programme",
                ));
            }
            TimelineAnnotation::ClearRange => settings.work_area = None,
            TimelineAnnotation::SetLoop(value) => settings.looping = value,
        }
        if &settings != current {
            let previous = TimelineState::capture(&self.project);
            settings.markers.sort_by_key(|marker| marker.frame);
            self.project.timeline_settings = settings;
            self.timeline.record(previous);
        }
        Ok(())
    }

    pub fn paste_media(&mut self, clipboard: &ShowClipboard) -> io::Result<String> {
        let (id, added) = clipboard.paste_media(&mut self.project, &self.path)?;
        self.dirty |= added;
        Ok(id)
    }

    pub fn paste_cue(
        &mut self,
        clipboard: &ShowClipboard,
        track: Option<&str>,
        at: u64,
        id: String,
    ) -> io::Result<()> {
        let previous = TimelineState::capture(&self.project);
        self.dirty |= clipboard.paste_cue(&mut self.project, &self.path, track, at, id)?;
        self.timeline.record(previous);
        Ok(())
    }

    pub fn rename_track(&mut self, id: &str, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a track name",
            ));
        }
        let index = self
            .project
            .layers
            .iter()
            .position(|track| track.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Track no longer exists"))?;
        self.project.layers[index].ensure_unlocked()?;
        if self.project.layers[index].name != name {
            let previous = TimelineState::capture(&self.project);
            self.project.layers[index].name = name.to_owned();
            self.timeline.record(previous);
        }
        Ok(())
    }

    pub fn edit_track(&mut self, id: &str, edit: TrackEdit) -> io::Result<bool> {
        let previous = TimelineState::capture(&self.project);
        let tracks = &mut self.project.layers;
        let position = |id: &str| {
            tracks
                .iter()
                .position(|track| track.id == id)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Track no longer exists"))
        };
        let index = position(id)?;
        if let TrackEdit::Reorder { target } = edit {
            tracks[index].ensure_unlocked()?;
            let target = position(&target)?;
            if target == index {
                return Ok(false);
            }
            let moved = tracks.remove(index);
            tracks.insert(target, moved);
            self.timeline.record(previous);
        } else {
            let mut settings = tracks[index].settings.clone();
            match edit {
                TrackEdit::SetLocked(value) => settings.locked = value,
                TrackEdit::SetHidden(value) => settings.hidden = value,
                TrackEdit::SetCollapsed(value) => settings.collapsed = value,
                TrackEdit::SetColor(value) => settings.color = value,
                TrackEdit::SetPlacement(value) => {
                    tracks[index].ensure_unlocked()?;
                    if let Some(placement) = value {
                        placement.validate()?;
                    }
                    settings.placement = value;
                }
                TrackEdit::Reorder { .. } => unreachable!(),
            }
            if settings == tracks[index].settings {
                return Ok(false);
            }
            tracks[index].settings = settings;
            self.timeline.record(previous);
        }
        Ok(true)
    }

    pub fn delete_empty_track(&mut self, id: &str) -> bool {
        let Some(index) =
            self.project.layers.iter().position(|track| {
                track.id == id && track.cues.is_empty() && !track.settings.locked
            })
        else {
            return false;
        };
        let previous = TimelineState::capture(&self.project);
        self.project.layers.remove(index);
        self.timeline.record(previous);
        true
    }

    pub fn delete_cue(&mut self, id: &str, close_gap: bool) -> bool {
        self.edit_cue_batch(&CueBatch::Delete {
            ids: vec![id.into()],
            close_gap,
        })
        .unwrap_or(false)
    }

    pub fn edit_cue_batch(&mut self, edit: &CueBatch) -> io::Result<bool> {
        let previous = TimelineState::capture(&self.project);
        let changed = timeline_edit::batch_apply(&mut self.project, edit)?;
        if changed {
            self.timeline.record(previous);
        }
        Ok(changed)
    }

    pub fn edit_cut(&mut self, edit: &crate::producer::CueCut) -> io::Result<bool> {
        let previous = TimelineState::capture(&self.project);
        let changed = edit.apply(&mut self.project, &self.path)?;
        if changed {
            self.timeline.record(previous);
        }
        Ok(changed)
    }

    pub fn roll_cut(&mut self, left: &str, frame: u64) -> io::Result<bool> {
        let previous = TimelineState::capture(&self.project);
        let changed = timeline_edit::roll_cut(&mut self.project, &self.path, left, frame)?;
        if changed {
            self.timeline.record(previous);
        }
        Ok(changed)
    }

    pub fn edit_cue(&mut self, edit: &CueEdit) -> io::Result<bool> {
        let previous = TimelineState::capture(&self.project);
        let changed = timeline_edit::apply(&mut self.project, &self.path, edit)?;
        if changed {
            self.timeline.record(previous);
        }
        Ok(changed)
    }

    pub fn can_undo(&self) -> bool {
        self.timeline.can_undo()
    }

    pub fn edit_shape(&mut self, edit: super::ShapeEdit) -> io::Result<()> {
        let previous = TimelineState::capture(&self.project);
        edit.apply(&mut self.project)?;
        if !previous.matches(&self.project) {
            self.timeline.record(previous);
        }
        Ok(())
    }

    pub fn edit_screen(&mut self, edit: ScreenEdit) -> io::Result<Option<String>> {
        let previous = TimelineState::capture(&self.project);
        let selected = edit.apply(&mut self.project)?;
        if !previous.matches(&self.project) {
            self.timeline.record(previous);
        }
        Ok(selected)
    }
    pub fn can_redo(&self) -> bool {
        self.timeline.can_redo()
    }

    pub fn undo(&mut self) {
        self.timeline.undo(&mut self.project);
    }

    pub fn redo(&mut self) {
        self.timeline.redo(&mut self.project);
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let project = project_file::load(&path)?;
        let mut document = Self {
            path,
            timeline: TimelineHistory::new(&project),
            project,
            dirty: false,
            missing_assets: HashSet::new(),
        };
        document.refresh_assets();
        Ok(document)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn dirty(&self) -> bool {
        self.dirty || self.timeline.changed(&self.project)
    }

    pub fn rename(&mut self, name: String) {
        if name != self.project.name {
            self.project.name = name;
            self.dirty = true;
        }
    }

    pub fn save(&mut self) -> io::Result<()> {
        project_file::save(&self.path, &self.project)?;
        self.dirty = false;
        self.timeline.mark_saved(&self.project);
        Ok(())
    }

    pub fn validate(&mut self) -> io::Result<()> {
        self.refresh_assets();
        project_file::validate(&self.project)?;
        project_file::check_assets(&self.project, &self.path)
    }

    pub fn relink(&mut self, id: &str, source: &Path) -> io::Result<()> {
        project_file::relink_asset(&mut self.project, &self.path, id, source)?;
        self.missing_assets.remove(id);
        self.dirty = true;
        Ok(())
    }

    pub fn asset_missing(&self, id: &str) -> bool {
        self.missing_assets.contains(id)
    }

    fn refresh_assets(&mut self) {
        for asset in &mut self.project.assets {
            if asset.video_duration.is_none()
                && matches!(asset.content, AssetRef::Media { .. })
                && let Ok(probe) = VideoProbe::open(&project_file::asset_path(&self.path, asset))
            {
                asset.video_duration = Some(probe.duration);
            }
        }
        self.missing_assets = self
            .project
            .assets
            .iter()
            .filter(|asset| !project_file::asset_path(&self.path, asset).is_file())
            .map(|asset| asset.id.clone())
            .collect();
    }
}
