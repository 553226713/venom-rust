use std::ops::RangeInclusive;

use crate::model::{MediaEnd, Project, ProjectLayer};

use super::video_asset;

/// Limits for dragging a cue within its current gap on a validated track.
pub struct CueDragBounds {
    pub start: RangeInclusive<u64>,
    pub end: RangeInclusive<u64>,
    pub position: RangeInclusive<u64>,
    pub source_in: Option<RangeInclusive<u64>>,
}

impl CueDragBounds {
    pub fn new(project: &Project, track: &ProjectLayer, index: usize) -> Self {
        let cue = &track.cues[index];
        let previous_end = index
            .checked_sub(1)
            .map_or(0, |previous| track.cues[previous].end_frame());
        let next_start = track
            .cues
            .get(index + 1)
            .map_or(u64::MAX, |next| next.start_frame);
        let source_capacity = (u64::MAX - cue.source_in_frame).saturating_add(1);
        let end = cue.end_frame();
        let video = video_asset(project, cue);
        let source_start = if video.is_some() {
            cue.start_frame.saturating_sub(cue.source_in_frame)
        } else {
            end.saturating_sub(source_capacity)
        };

        let media_end = video
            .and_then(|asset| asset.duration())
            .filter(|_| cue.effects.media_end == MediaEnd::Fit)
            .map_or(u64::MAX, |duration| {
                let frames =
                    u64::try_from(project.frame_rate.covering_frames(duration)).unwrap_or(u64::MAX);
                cue.start_frame
                    .saturating_add(frames.saturating_sub(cue.source_in_frame))
                    .max(end)
            });
        let source_in = video.map(|asset| {
            let maximum =
                asset
                    .duration()
                    .map_or(u64::MAX - (cue.duration_frames.get() - 1), |duration| {
                        let frames = u64::try_from(project.frame_rate.covering_frames(duration))
                            .unwrap_or(u64::MAX);
                        let used = if cue.effects.media_end == MediaEnd::Fit {
                            cue.duration_frames.get()
                        } else {
                            1
                        };
                        frames.saturating_sub(used)
                    });
            0..=maximum.max(cue.source_in_frame)
        });
        Self {
            start: previous_end.max(source_start)..=end - 1,
            end: cue.start_frame + 1
                ..=next_start
                    .min(media_end)
                    .min(cue.start_frame.saturating_add(source_capacity)),
            source_in,
            position: previous_end..=next_start - cue.duration_frames.get(),
        }
    }
}
