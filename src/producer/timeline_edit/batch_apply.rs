use std::io;

use crate::model::{MediaCue, Project};

use super::{
    CueBatch,
    batch_cue_move::{invalid, selected},
};

pub(in crate::producer) fn batch_apply(project: &mut Project, edit: &CueBatch) -> io::Result<bool> {
    let ids = match edit {
        CueBatch::Move(movement) => return movement.apply(project),
        CueBatch::Delete { ids, .. } | CueBatch::Group(ids) | CueBatch::Ungroup(ids) => {
            selected(project, ids)?
        }
    };
    for track in &project.layers {
        if track.cues.iter().any(|cue| ids.contains(&cue.id)) {
            track.ensure_unlocked()?;
        }
    }
    let affected = project
        .layers
        .iter_mut()
        .flat_map(|track| &mut track.cues)
        .filter(|cue| ids.contains(&cue.id));
    let changed = match edit {
        CueBatch::Move(_) => unreachable!(),
        CueBatch::Group(_) => {
            if ids.len() < 2 {
                return Err(invalid("Select at least two cues to group"));
            }
            adjust_groups(affected, Some(uuid::Uuid::new_v4().to_string()))
        }
        CueBatch::Ungroup(_) => adjust_groups(affected, None),
        CueBatch::Delete { close_gap, .. } => {
            for track in &mut project.layers {
                let mut shift = 0;
                track.cues.retain_mut(|cue| {
                    if ids.contains(&cue.id) {
                        if *close_gap {
                            shift += cue.duration_frames.get();
                        }
                        false
                    } else {
                        cue.start_frame -= shift;
                        true
                    }
                });
            }
            true
        }
    };
    Ok(changed)
}

fn adjust_groups<'a>(cues: impl Iterator<Item = &'a mut MediaCue>, group: Option<String>) -> bool {
    let mut changed = false;
    for cue in cues {
        if cue.group_id != group {
            cue.group_id.clone_from(&group);
            changed = true;
        }
    }
    changed
}
