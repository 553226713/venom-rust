use std::io;

use crate::model::{Project, TrackColor, VisualPlacement};

use super::{EditLabel, MergeKey};

pub enum TrackEdit {
    SetLocked(bool),
    SetHidden(bool),
    SetCollapsed(bool),
    SetColor(Option<TrackColor>),
    SetPlacement(Option<VisualPlacement>),
    Reorder { target: String },
}

impl TrackEdit {
    pub(super) fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::SetLocked(true) => "Lock track",
            Self::SetLocked(false) => "Unlock track",
            Self::SetHidden(true) => "Hide track",
            Self::SetHidden(false) => "Show track",
            Self::SetCollapsed(true) => "Collapse track",
            Self::SetCollapsed(false) => "Expand track",
            Self::SetColor(_) => "Change track color",
            Self::SetPlacement(_) => "Change track placement",
            Self::Reorder { .. } => "Reorder track",
        })
    }

    pub(super) fn merge_key(&self, id: &str) -> Option<MergeKey> {
        match self {
            Self::SetPlacement(_) => Some(MergeKey::new(id, "placement")),
            _ => None,
        }
    }

    pub(super) fn apply_to(self, id: &str, project: &mut Project) -> io::Result<bool> {
        let tracks = &mut project.layers;
        let position = |tracks: &[crate::model::ProjectLayer], id: &str| {
            tracks
                .iter()
                .position(|track| track.id == id)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Track no longer exists"))
        };
        let index = position(tracks, id)?;

        if let TrackEdit::Reorder { target } = self {
            tracks[index].ensure_unlocked()?;
            let target = position(tracks, &target)?;
            if target == index {
                return Ok(false);
            }
            let moved = tracks.remove(index);
            tracks.insert(target, moved);
            return Ok(true);
        }

        let mut settings = tracks[index].settings.clone();
        match self {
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
        Ok(true)
    }
}
