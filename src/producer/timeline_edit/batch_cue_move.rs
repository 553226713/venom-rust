use std::{collections::HashSet, io};

use crate::model::Project;

use super::CuePlacement;

#[derive(Clone)]
pub struct BatchCueMove {
    pub ids: Vec<String>,
    pub frame_delta: i128,
    pub track_delta: i64,
}

impl BatchCueMove {
    /// Plans every destination against stationary and moving cues before an edit commits.
    pub fn propose(&self, project: &Project) -> io::Result<Vec<CuePlacement>> {
        let ids = selected(project, &self.ids)?;
        let mut placements = Vec::with_capacity(ids.len());
        for (index, track) in project.layers.iter().enumerate() {
            for cue in &track.cues {
                if !ids.contains(&cue.id) {
                    continue;
                }
                track.ensure_unlocked()?;
                let lane = usize::try_from(index as i128 + i128::from(self.track_delta))
                    .ok()
                    .filter(|index| *index < project.layers.len())
                    .ok_or_else(|| invalid("The selection would move outside the track list"))?;
                project.layers[lane].ensure_unlocked()?;
                let mut cue = cue.clone();
                cue.start_frame = i128::from(cue.start_frame)
                    .checked_add(self.frame_delta)
                    .and_then(|frame| u64::try_from(frame).ok())
                    .ok_or_else(|| invalid("The selection would move outside the timeline"))?;
                let end = cue
                    .start_frame
                    .checked_add(cue.duration_frames.get())
                    .ok_or_else(|| invalid("The selection would move outside the timeline"))?;
                // Translating every source row by the same offset preserves
                // spacing among moving cues. Check only stationary neighbors.
                let neighbors = &project.layers[lane].cues;
                let first = neighbors.partition_point(|entry| entry.end_frame() <= cue.start_frame);
                if neighbors[first..]
                    .iter()
                    .take_while(|entry| entry.start_frame < end)
                    .any(|entry| !ids.contains(&entry.id))
                {
                    return Err(invalid(
                        "The selection overlaps another cue on the destination track",
                    ));
                }
                placements.push(CuePlacement { lane, cue });
            }
        }
        Ok(placements)
    }

    pub(super) fn apply(&self, project: &mut Project) -> io::Result<bool> {
        if self.frame_delta == 0 && self.track_delta == 0 {
            return Ok(false);
        }
        let placements = self.propose(project)?;
        let moving: HashSet<_> = placements.iter().map(|item| item.cue.id.as_str()).collect();
        let mut changed = HashSet::new();
        for (index, track) in project.layers.iter_mut().enumerate() {
            let len = track.cues.len();
            track.cues.retain(|cue| !moving.contains(cue.id.as_str()));
            if track.cues.len() != len {
                changed.insert(index);
            }
        }
        for item in placements {
            project.layers[item.lane].cues.push(item.cue);
            changed.insert(item.lane);
        }
        for index in changed {
            project.layers[index]
                .cues
                .sort_unstable_by_key(|cue| cue.start_frame);
        }
        Ok(true)
    }
}

pub(super) fn selected(project: &Project, ids: &[String]) -> io::Result<HashSet<String>> {
    let expanded: HashSet<_> = project
        .expand_cue_groups(ids.iter().map(String::as_str))
        .into_iter()
        .collect();
    if ids.is_empty() || ids.iter().any(|id| !expanded.contains(id)) {
        return Err(invalid("The selection is no longer on the timeline"));
    }
    Ok(expanded)
}

pub(super) fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
