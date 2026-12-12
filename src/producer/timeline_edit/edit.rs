use std::{io, num::NonZeroU64};

use crate::model::{MediaCue, Project};

use crate::producer::{EditCommand, EditContext, EditLabel, MergeKey};

use super::{CueAction, roll_cut::trim_start};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueEdit {
    pub cue_id: String,
    pub action: CueAction,
}

impl CueEdit {
    pub fn duplicate(project: &Project, id: &str) -> Option<(Self, u64)> {
        let (layer, index) = project.cue_position(id)?;
        let track = &project.layers[layer].cues;
        let original = &track[index];
        let length = original.duration_frames.get();
        let mut start = original.end_frame();
        for next in &track[index + 1..] {
            if start.checked_add(length)? <= next.start_frame {
                break;
            }
            start = next.end_frame();
        }
        start.checked_add(length)?;
        Some((
            Self {
                cue_id: id.to_owned(),
                action: CueAction::Duplicate {
                    start,
                    copy_id: uuid::Uuid::new_v4().to_string(),
                },
            },
            start,
        ))
    }

    pub fn split(id: &str, frame: u64) -> Self {
        Self {
            cue_id: id.to_owned(),
            action: CueAction::Split {
                at: frame,
                right_id: uuid::Uuid::new_v4().to_string(),
            },
        }
    }

    pub fn selection_after(&self) -> &str {
        match &self.action {
            CueAction::Split { right_id, .. } => right_id,
            CueAction::Duplicate { copy_id, .. } => copy_id,
            _ => &self.cue_id,
        }
    }

    pub(super) fn target_layer(&self, project: &Project, source: usize) -> io::Result<usize> {
        let CueAction::MoveToTrack { track_id, .. } = &self.action else {
            return Ok(source);
        };
        project
            .layers
            .iter()
            .position(|layer| &layer.id == track_id)
            .ok_or_else(|| invalid("Target track no longer exists"))
    }

    /// Computes the edited cue without changing the project. A split proposes its left half.
    pub fn propose(&self, project: &Project) -> io::Result<MediaCue> {
        let (layer, index) = project
            .cue_position(&self.cue_id)
            .ok_or_else(|| invalid("The selected cue is no longer on the timeline"))?;
        let original = &project.layers[layer].cues[index];
        if original.group_id.is_some()
            && !matches!(
                self.action,
                CueAction::SetEffects(_)
                    | CueAction::SetPlacement(_)
                    | CueAction::SetSurface(_)
                    | CueAction::SetOutput(_)
            )
        {
            return Err(invalid(
                "Move the group together or ungroup it before editing this cue",
            ));
        }
        let target = self.target_layer(project, layer)?;
        project.layers[layer].ensure_unlocked()?;
        if target != layer {
            project.layers[target].ensure_unlocked()?;
        }
        let mut edited = original.clone();
        let end = original.end_frame();

        match self.action {
            CueAction::SetSurface(ref surface) => {
                if let Some(id) = surface
                    && !project.stage.surfaces.iter().any(|shape| shape.id == *id)
                {
                    return Err(invalid("Projection surface no longer exists"));
                }
                edited.surface_id.clone_from(surface);
            }
            CueAction::SetOutput(ref output) => {
                if let Some(id) = output
                    && !project.stage.outputs.iter().any(|screen| screen.id == *id)
                {
                    return Err(invalid("Output no longer exists"));
                }
                edited.output_id.clone_from(output);
            }
            CueAction::SetEffects(effects) => edited.effects = effects,
            CueAction::SetPlacement(placement) => {
                if let Some(placement) = placement {
                    placement.validate()?;
                }
                edited.placement = placement;
            }
            CueAction::Move(start) | CueAction::MoveToTrack { start, .. } => {
                edited.start_frame = start
            }
            CueAction::Duplicate { start, ref copy_id } => {
                if copy_id.is_empty() || project.cue(copy_id).is_some() {
                    return Err(invalid("The duplicate cue ID is already in use"));
                }
                edited.start_frame = start;
                edited.id.clone_from(copy_id);
                edited.group_id = None;
            }
            CueAction::TrimStart(start) => edited = trim_start(project, original, start)?,
            CueAction::TrimEnd(new_end) => {
                edited.duration_frames = duration(new_end.checked_sub(original.start_frame))?;
            }
            CueAction::SetRange {
                start,
                duration: length,
                source_in,
            } => {
                edited.start_frame = start;
                edited.duration_frames = duration(Some(length))?;
                if source_in != edited.source_in_frame {
                    edited.effects.loop_in_frame = None;
                }
                edited.source_in_frame = source_in;
            }
            CueAction::Split { at, ref right_id } => {
                if at <= original.start_frame || at >= end {
                    return Err(invalid("Move the playhead inside the cue to split it"));
                }
                if right_id.is_empty() || project.cue(right_id).is_some() {
                    return Err(invalid("The split cue ID is already in use"));
                }
                edited.duration_frames = duration(at.checked_sub(original.start_frame))?;
                edited.effects.fade_out_frames = 0;
            }
        }

        let new_end = edited
            .start_frame
            .checked_add(edited.duration_frames.get())
            .ok_or_else(|| invalid("Cue exceeds the timeline range"))?;
        if edited
            .source_in_frame
            .checked_add(edited.duration_frames.get() - 1)
            .is_none()
        {
            return Err(invalid("Cue exceeds the source frame range"));
        }
        let track = &project.layers[target].cues;
        let first = track.partition_point(|cue| cue.end_frame() <= edited.start_frame);
        if track[first..]
            .iter()
            .take_while(|cue| cue.start_frame < new_end)
            .any(|cue| cue.id != edited.id)
        {
            return Err(invalid("Cue overlaps another cue on this track"));
        }
        Ok(edited)
    }
}

impl EditCommand for CueEdit {
    type Output = bool;

    fn label(&self) -> EditLabel {
        EditLabel::new(match self.action {
            CueAction::Move(_) => "Move cue",
            CueAction::SetEffects(_) => "Change cue effects",
            CueAction::SetSurface(_) => "Change cue projection surface",
            CueAction::SetOutput(_) => "Change cue output",
            CueAction::SetPlacement(_) => "Change cue placement",
            CueAction::MoveToTrack { .. } => "Move cue to track",
            CueAction::TrimStart(_) | CueAction::TrimEnd(_) => "Trim cue",
            CueAction::SetRange { .. } => "Set cue range",
            CueAction::Split { .. } => "Split cue",
            CueAction::Duplicate { .. } => "Duplicate cue",
        })
    }

    fn apply(self, project: &mut Project, context: &EditContext<'_>) -> io::Result<Self::Output> {
        super::apply(project, context.path(), &self)
    }

    fn merge_key(&self) -> Option<MergeKey> {
        let field = match self.action {
            CueAction::Move(_) => "move",
            CueAction::SetEffects(_) => "effects",
            CueAction::SetSurface(_) => "surface",
            CueAction::SetOutput(_) => "output",
            CueAction::SetPlacement(_) => "placement",
            CueAction::MoveToTrack { .. } => "track",
            CueAction::TrimStart(_) | CueAction::TrimEnd(_) => "trim",
            CueAction::SetRange { .. } => "range",
            CueAction::Split { .. } | CueAction::Duplicate { .. } => return None,
        };
        Some(MergeKey::new(&self.cue_id, field))
    }
}

fn duration(value: Option<u64>) -> io::Result<NonZeroU64> {
    value
        .and_then(NonZeroU64::new)
        .ok_or_else(|| invalid("Cue must be at least one frame long"))
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
