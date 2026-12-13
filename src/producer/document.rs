use std::{
    collections::BTreeMap,
    io,
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use crate::{
    asset_manager::AssetStatus,
    model::{FrameRate, Project, Stage},
    project_file,
};

use super::{
    CueBatch, CueCut, CueEdit, EditCommand, EditContext, EditHistory, EditLabel, HistoryItem,
    HistoryOutcome, MergeKey, ProjectState, ScreenEdit, SectionEdit, ShapeEdit, ShowClipboard,
    TimelineAnnotation, TrackCommand, TrackEdit, media_edit, timeline_edit,
};

mod assets;
#[cfg(test)]
mod history_tests;

#[derive(Clone)]
pub struct Document {
    path: PathBuf,
    project: Project,
    history: EditHistory,
    asset_statuses: BTreeMap<String, AssetStatus>,
    transaction_depth: u8,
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
            asset_folders: Vec::new(),
            layers: Vec::new(),
            stage: Stage::default(),
            scene_objects: vec![],
            calibration_presets: vec![],
            timeline_settings: Default::default(),
        };
        project_file::create(&path, &project)?;
        Ok(Self {
            history: EditHistory::new(&project),
            path,
            project,
            asset_statuses: BTreeMap::new(),
            transaction_depth: 0,
        })
    }

    pub fn place_media(
        &mut self,
        id: &str,
        track: Option<&str>,
        frame: u64,
        cue_id: String,
    ) -> io::Result<()> {
        self.transact(EditLabel::new("Add cue"), None, |project, path| {
            media_edit::place(project, path, id, track, frame, (cue_id, None))
        })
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
        self.transact(
            EditLabel::new("Add cue on stage"),
            None,
            move |project, path| {
                let track = media_edit::new_track(project);
                let track_id = track.id.clone();
                project.layers.push(track);
                media_edit::place(
                    project,
                    path,
                    asset,
                    Some(&track_id),
                    frame,
                    (cue_id, Some(placement)),
                )?;
                if let Some(cue) = project
                    .layers
                    .last_mut()
                    .and_then(|track| track.cues.first_mut())
                {
                    cue.surface_id = surface;
                }
                Ok(())
            },
        )
    }

    pub fn add_track(&mut self) {
        let _ = self.transact(EditLabel::new("Add track"), None, |project, _| {
            let track = media_edit::new_track(project);
            project.layers.push(track);
            Ok(())
        });
    }

    pub fn edit_section(&mut self, edit: SectionEdit) -> io::Result<()> {
        self.execute(edit)
    }

    pub fn annotate_timeline(&mut self, edit: TimelineAnnotation) -> io::Result<()> {
        self.execute(edit)
    }

    pub fn paste_media(&mut self, clipboard: &ShowClipboard) -> io::Result<String> {
        self.transact(EditLabel::new("Paste media"), None, |project, path| {
            clipboard.paste_media(project, path).map(|(id, _added)| id)
        })
    }

    pub fn paste_cue(
        &mut self,
        clipboard: &ShowClipboard,
        track: Option<&str>,
        at: u64,
        id: String,
    ) -> io::Result<()> {
        self.transact(EditLabel::new("Paste cue"), None, |project, path| {
            clipboard.paste_cue(project, path, track, at, id)?;
            Ok(())
        })
    }

    pub fn rename_track(&mut self, id: &str, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a track name",
            ));
        }
        self.transact(EditLabel::new("Rename track"), None, |project, _| {
            let track = project
                .layers
                .iter_mut()
                .find(|track| track.id == id)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Track no longer exists"))?;
            track.ensure_unlocked()?;
            track.name = name.to_owned();
            Ok(())
        })
    }

    pub fn edit_track(&mut self, id: &str, edit: TrackEdit) -> io::Result<bool> {
        self.execute(TrackCommand {
            id: id.to_owned(),
            edit,
        })
    }

    pub fn delete_empty_track(&mut self, id: &str) -> bool {
        self.transact(EditLabel::new("Delete track"), None, |project, _| {
            let Some(index) = project.layers.iter().position(|track| {
                track.id == id && track.cues.is_empty() && !track.settings.locked
            }) else {
                return Ok(false);
            };
            project.layers.remove(index);
            Ok(true)
        })
        .unwrap_or(false)
    }

    pub fn delete_cue(&mut self, id: &str, close_gap: bool) -> bool {
        self.edit_cue_batch(&CueBatch::Delete {
            ids: vec![id.into()],
            close_gap,
        })
        .unwrap_or(false)
    }

    pub fn edit_cue_batch(&mut self, edit: &CueBatch) -> io::Result<bool> {
        self.execute(edit.clone())
    }

    pub fn edit_cut(&mut self, edit: &CueCut) -> io::Result<bool> {
        self.execute(edit.clone())
    }

    pub fn roll_cut(&mut self, left: &str, frame: u64) -> io::Result<bool> {
        self.transact(
            EditLabel::new("Roll cut"),
            Some(MergeKey::new(left, "roll")),
            |project, path| timeline_edit::roll_cut(project, path, left, frame),
        )
    }

    pub fn edit_cue(&mut self, edit: &CueEdit) -> io::Result<bool> {
        self.execute(edit.clone())
    }

    pub fn edit_shape(&mut self, edit: ShapeEdit) -> io::Result<()> {
        self.execute(edit)
    }

    pub fn edit_screen(&mut self, edit: ScreenEdit) -> io::Result<Option<String>> {
        self.execute(edit)
    }

    pub fn execute<C: EditCommand>(&mut self, command: C) -> io::Result<C::Output> {
        let label = command.label();
        let merge = command.merge_key();
        self.transaction(label, merge, |document| {
            command.apply(
                &mut document.project,
                &EditContext {
                    project_path: &document.path,
                },
            )
        })
    }

    /// Runs one atomic edit and records it as one undo step when it changes the project.
    pub fn transact<T>(
        &mut self,
        label: EditLabel,
        merge: Option<MergeKey>,
        edit: impl FnOnce(&mut Project, &Path) -> io::Result<T>,
    ) -> io::Result<T> {
        self.transaction(label, merge, |document| {
            edit(&mut document.project, &document.path)
        })
    }

    /// Groups any number of document commands into one undo step.
    ///
    /// Nested commands join the outer transaction. Errors must be propagated
    /// to the transaction boundary with `?` so the whole group rolls back.
    pub fn transaction<T>(
        &mut self,
        label: EditLabel,
        merge: Option<MergeKey>,
        edit: impl FnOnce(&mut Self) -> io::Result<T>,
    ) -> io::Result<T> {
        if self.transaction_depth > 0 {
            return edit(self);
        }
        let before = ProjectState::capture(&self.project);
        self.transaction_depth = 1;
        let result = edit(self);
        self.transaction_depth = 0;
        match result {
            Ok(value) => {
                let change = before.change(&self.project);
                if change.any() {
                    self.history.record(label, before, merge);
                    if change.affects_assets() {
                        self.refresh_assets(false);
                    }
                }
                Ok(value)
            }
            Err(error) => {
                before.restore(&mut self.project);
                self.refresh_assets(false);
                Err(error)
            }
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo_label(&self) -> Option<&EditLabel> {
        self.history.undo_label()
    }

    pub fn redo_label(&self) -> Option<&EditLabel> {
        self.history.redo_label()
    }

    pub fn history_items(&self) -> Vec<HistoryItem> {
        self.history.items()
    }

    pub fn history_current_index(&self) -> usize {
        self.history.current_index()
    }

    pub fn history_base_index(&self) -> usize {
        self.history.base_index()
    }

    pub fn goto_history(&mut self, index: usize) -> Option<HistoryOutcome> {
        let outcome = self.history.goto(index, &mut self.project);
        if outcome.is_some() {
            self.refresh_assets(false);
        }
        outcome
    }

    pub fn undo(&mut self) -> Option<HistoryOutcome> {
        let outcome = self.history.undo(&mut self.project);
        if outcome
            .as_ref()
            .is_some_and(|outcome| outcome.change.affects_assets())
        {
            self.refresh_assets(false);
        }
        outcome
    }

    pub fn redo(&mut self) -> Option<HistoryOutcome> {
        let outcome = self.history.redo(&mut self.project);
        if outcome
            .as_ref()
            .is_some_and(|outcome| outcome.change.affects_assets())
        {
            self.refresh_assets(false);
        }
        outcome
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let project = project_file::load(&path)?;
        let mut document = Self {
            history: EditHistory::new(&project),
            path,
            project,
            asset_statuses: BTreeMap::new(),
            transaction_depth: 0,
        };
        document.refresh_assets(false);
        Ok(document)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn dirty(&self) -> bool {
        self.history.dirty()
    }

    pub fn rename(&mut self, name: String) -> io::Result<()> {
        if name.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a project name",
            ));
        }
        self.transact(EditLabel::new("Rename project"), None, |project, _| {
            project.name = name;
            Ok(())
        })
    }

    pub fn save(&mut self) -> io::Result<()> {
        project_file::save(&self.path, &self.project)?;
        self.mark_saved();
        Ok(())
    }

    /// Marks the current project revision as the saved revision.
    ///
    /// Used when a background save completed and the project has not changed
    /// since the snapshot was taken.
    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }

    pub fn validate(&mut self) -> io::Result<()> {
        self.refresh_assets(true);
        project_file::validate(&self.project)?;
        project_file::check_assets(&self.project, &self.path)
    }
}
