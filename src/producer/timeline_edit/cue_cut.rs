use std::{io, num::NonZeroU64, ops::RangeInclusive, path::Path};

use crate::model::{MediaCue, MediaEnd, Project};

use crate::producer::{EditCommand, EditContext, EditLabel, MergeKey};

use super::{CutAction, batch_cue_move::invalid, validate_source_extension, video_asset};

/// Describes a trim relative to the original edge, also used for drag preview.
#[derive(Clone, Debug)]
pub struct CueCut {
    pub cue_id: String,
    pub action: CutAction,
    pub delta: i128,
}

impl CueCut {
    pub fn bounds(&self, project: &Project) -> io::Result<RangeInclusive<i128>> {
        let (lane, index) = project
            .cue_position(&self.cue_id)
            .ok_or_else(|| invalid("Cue no longer exists"))?;
        let track = &project.layers[lane];
        track.ensure_unlocked()?;
        let tail = &track.cues[index..];
        let cue = &tail[0];
        let duration = i128::from(cue.duration_frames.get());
        match self.action {
            CutAction::Roll => {
                let right = tail
                    .get(1)
                    .filter(|right| right.start_frame == cue.end_frame())
                    .ok_or_else(|| invalid("Roll requires two touching cues on the same track"))?;
                ensure_ungrouped(&tail[..2])?;
                let mut earliest = 1 - duration;
                if video_asset(project, right).is_some() {
                    earliest = earliest.max(-i128::from(right.source_in_frame));
                } else {
                    earliest = earliest.max(
                        i128::from(right.duration_frames.get())
                            - i128::from(maximum_duration(project, right)),
                    );
                }
                let latest = (i128::from(right.duration_frames.get()) - 1)
                    .min(i128::from(maximum_duration(project, cue)) - duration);
                Ok(earliest..=latest)
            }
            CutAction::RippleIn | CutAction::RippleOut => {
                ensure_ungrouped(tail)?;
                let timeline_space = i128::from(u64::MAX - tail.last().unwrap().end_frame());
                if matches!(self.action, CutAction::RippleIn) {
                    let extension = if video_asset(project, cue).is_some() {
                        i128::from(cue.source_in_frame)
                    } else {
                        i128::from(u64::MAX - cue.duration_frames.get())
                            .min(i128::from(maximum_duration(project, cue)) - duration)
                    };
                    Ok(-timeline_space.min(extension)..=duration - 1)
                } else {
                    Ok(1 - duration
                        ..=timeline_space
                            .min(i128::from(maximum_duration(project, cue)) - duration))
                }
            }
        }
    }

    pub fn propose(&self, project: &Project) -> io::Result<Vec<MediaCue>> {
        if !self.bounds(project)?.contains(&self.delta) {
            return Err(invalid("Cut exceeds the source, cue or timeline boundary"));
        }
        let (lane, index) = project.cue_position(&self.cue_id).unwrap();
        let track = &project.layers[lane];
        let original = &track.cues[index];
        let delta = self.delta;
        let mut result = vec![original.clone()];
        match self.action {
            CutAction::Roll => {
                result[0].duration_frames = length(original, delta);
                let right = &track.cues[index + 1];
                let frame = shifted(right.start_frame, delta);
                result.push(super::roll_cut::trim_start(project, right, frame)?);
            }
            CutAction::RippleIn | CutAction::RippleOut => {
                let shift = if matches!(self.action, CutAction::RippleIn) {
                    if video_asset(project, original).is_some() {
                        if original.effects.media_end == MediaEnd::Loop
                            && original.effects.loop_in_frame.is_none()
                        {
                            result[0].effects.loop_in_frame = Some(original.source_in_frame);
                        }
                        result[0].source_in_frame = shifted(original.source_in_frame, delta);
                    }
                    -delta
                } else {
                    delta
                };
                result[0].duration_frames = length(original, shift);
                result.extend(track.cues[index + 1..].iter().cloned().map(|mut cue| {
                    cue.start_frame = shifted(cue.start_frame, shift);
                    cue
                }));
            }
        }
        Ok(result)
    }

    pub(in crate::producer) fn apply(
        &self,
        project: &mut Project,
        path: &Path,
    ) -> io::Result<bool> {
        let cues = self.propose(project)?;
        let (lane, index) = project.cue_position(&self.cue_id).unwrap();
        if self.delta == 0 {
            return Ok(false);
        }
        let range = index..index + cues.len();
        for (original, edited) in project.layers[lane].cues[range.clone()].iter().zip(&cues) {
            validate_source_extension(project, path, original, edited)?;
        }
        project.layers[lane].cues[range].clone_from_slice(&cues);
        Ok(true)
    }
}

impl EditCommand for CueCut {
    type Output = bool;

    fn label(&self) -> EditLabel {
        EditLabel::new(match self.action {
            CutAction::Roll => "Roll cut",
            CutAction::RippleIn => "Trim cue in",
            CutAction::RippleOut => "Trim cue out",
        })
    }

    fn apply(self, project: &mut Project, context: &EditContext<'_>) -> io::Result<Self::Output> {
        CueCut::apply(&self, project, context.path())
    }

    fn merge_key(&self) -> Option<MergeKey> {
        Some(MergeKey::new(
            &self.cue_id,
            match self.action {
                CutAction::Roll => "roll",
                CutAction::RippleIn => "ripple-in",
                CutAction::RippleOut => "ripple-out",
            },
        ))
    }
}

fn ensure_ungrouped(cues: &[MediaCue]) -> io::Result<()> {
    if cues.iter().any(|cue| cue.group_id.is_some()) {
        return Err(invalid(
            "Ungroup the affected cues before trimming with this tool",
        ));
    }
    Ok(())
}

fn maximum_duration(project: &Project, cue: &MediaCue) -> u64 {
    let capacity = (u64::MAX - cue.source_in_frame).saturating_add(1);
    if cue.effects.media_end == MediaEnd::Fit
        && let Some(duration) = video_asset(project, cue).and_then(|asset| asset.duration())
    {
        return u64::try_from(project.frame_rate.covering_frames(duration))
            .unwrap_or(u64::MAX)
            .saturating_sub(cue.source_in_frame)
            .max(cue.duration_frames.get())
            .min(capacity);
    }
    capacity
}

fn shifted(frame: u64, delta: i128) -> u64 {
    u64::try_from(i128::from(frame) + delta).expect("validated frame shift")
}

fn length(cue: &MediaCue, delta: i128) -> NonZeroU64 {
    NonZeroU64::new(shifted(cue.duration_frames.get(), delta)).expect("validated cue length")
}
