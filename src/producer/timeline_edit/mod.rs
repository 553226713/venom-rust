//! Timeline edit commands and reversible layer changes.

mod action;
mod batch_apply;
mod batch_cue_move;
mod cue_batch;
mod cue_cut;
mod cue_placement;
mod cut_action;
mod drag_bounds;
mod edit;
mod history;
mod roll_cut;
mod state;

pub use action::CueAction;
pub(super) use batch_apply::batch_apply;
pub use batch_cue_move::BatchCueMove;
pub use cue_batch::CueBatch;
pub use cue_cut::CueCut;
pub use cue_placement::CuePlacement;
pub use cut_action::CutAction;
pub use drag_bounds::CueDragBounds;
pub use edit::CueEdit;
pub(super) use history::TimelineHistory;
pub(super) use roll_cut::roll_cut;
pub(super) use state::TimelineState;

use std::{io, num::NonZeroU64, path::Path};

use crate::{
    media::VideoProbe,
    model::{AssetRef, MediaCue, MediaEnd, Project, ProjectAsset},
    project_file,
};

fn video_asset<'a>(project: &'a Project, cue: &MediaCue) -> Option<&'a ProjectAsset> {
    project.assets.iter().find(|asset| {
        Some(&asset.id) == cue.asset_id.as_ref() && matches!(asset.content, AssetRef::Media { .. })
    })
}

pub(super) fn apply(project: &mut Project, path: &Path, edit: &CueEdit) -> io::Result<bool> {
    let edited = edit.propose(project)?;
    let (layer, index) = project.cue_position(&edit.cue_id).unwrap();
    let target = edit.target_layer(project, layer)?;
    let original = &project.layers[layer].cues[index];
    if layer == target && original == &edited {
        return Ok(false);
    }

    validate_source_extension(project, path, original, &edited)?;

    if layer != target {
        project.layers[layer].cues.remove(index);
        let track = &mut project.layers[target].cues;
        let insertion = track.partition_point(|cue| cue.start_frame < edited.start_frame);
        track.insert(insertion, edited);
        return Ok(true);
    }

    let track = &mut project.layers[layer].cues;
    if let CueAction::Split { at, right_id } = &edit.action {
        let original = &track[index];
        let mut right = original.clone();
        right.id.clone_from(right_id);
        right.start_frame = *at;
        right.duration_frames = NonZeroU64::new(original.end_frame() - at).unwrap();
        right.source_in_frame = original.source_frame_at(*at).unwrap();
        if right.effects.media_end == MediaEnd::Loop {
            right.effects.loop_in_frame = Some(
                right
                    .effects
                    .loop_in_frame
                    .unwrap_or(original.source_in_frame),
            );
        }
        right.effects.fade_in_frames = 0;
        right.effects.crossfade_frames = 0;
        track[index] = edited;
        track.insert(index + 1, right);
    } else if matches!(edit.action, CueAction::Duplicate { .. }) {
        let insertion = track.partition_point(|cue| cue.start_frame < edited.start_frame);
        track.insert(insertion, edited);
    } else {
        track[index] = edited;
        track.sort_unstable_by_key(|cue| cue.start_frame);
    }
    Ok(true)
}

fn validate_source_extension(
    project: &Project,
    path: &Path,
    original: &MediaCue,
    edited: &MediaCue,
) -> io::Result<()> {
    if edited
        .source_in_frame
        .checked_add(edited.duration_frames.get() - 1)
        .is_none()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Cue exceeds the source frame range",
        ));
    }
    // An existing range may be trimmed while media is offline. Extending its source
    // end requires inspecting the file so an edit cannot run past the media.
    let source_end =
        |cue: &MediaCue| u128::from(cue.source_in_frame) + u128::from(cue.duration_frames.get());
    if edited.effects.media_end == MediaEnd::Fit
        && (source_end(edited) > source_end(original)
            || original.effects.media_end != MediaEnd::Fit)
        && let Some(asset) = video_asset(project, original)
    {
        let duration = match asset.video_duration {
            Some(duration) => duration,
            None => VideoProbe::open(&project_file::asset_path(path, asset))?.duration,
        };
        let limit = project.frame_rate.covering_frames(duration);
        if source_end(edited) > limit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Cue extends past the end of the source video",
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
