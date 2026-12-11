use std::{io, num::NonZeroU64, path::Path};

use crate::model::{MediaCue, MediaEnd, Project};

use super::{CueCut, CutAction, batch_cue_move::invalid, video_asset};

/// Moves a shared cut while fixing the outer points of both touching cues.
pub(in crate::producer) fn roll_cut(
    project: &mut Project,
    path: &Path,
    left: &str,
    frame: u64,
) -> io::Result<bool> {
    let (lane, index) = project
        .cue_position(left)
        .ok_or_else(|| invalid("Cue no longer exists"))?;
    let cue = &project.layers[lane].cues[index];
    CueCut {
        cue_id: left.to_owned(),
        action: CutAction::Roll,
        delta: i128::from(frame) - i128::from(cue.end_frame()),
    }
    .apply(project, path)
}

pub(super) fn trim_start(
    project: &Project,
    original: &MediaCue,
    start: u64,
) -> io::Result<MediaCue> {
    let mut cue = original.clone();
    cue.duration_frames = original
        .end_frame()
        .checked_sub(start)
        .and_then(NonZeroU64::new)
        .ok_or_else(|| invalid("Cue must be at least one frame long"))?;
    if video_asset(project, original).is_some() {
        if cue.effects.media_end == MediaEnd::Loop && cue.effects.loop_in_frame.is_none() {
            cue.effects.loop_in_frame = Some(original.source_in_frame);
        }
        let delta = i128::from(start) - i128::from(original.start_frame);
        cue.source_in_frame = u64::try_from(i128::from(original.source_in_frame) + delta)
            .map_err(|_| invalid("Trim would move the cue outside the source media"))?;
    }
    cue.start_frame = start;
    Ok(cue)
}
