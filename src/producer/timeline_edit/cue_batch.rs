use std::io;

use crate::{
    model::Project,
    producer::{EditCommand, EditContext, EditLabel, MergeKey},
};

use super::BatchCueMove;

#[derive(Clone)]
pub enum CueBatch {
    Move(BatchCueMove),
    Delete { ids: Vec<String>, close_gap: bool },
    Group(Vec<String>),
    Ungroup(Vec<String>),
}

impl EditCommand for CueBatch {
    type Output = bool;

    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::Move(_) => "Move cues",
            Self::Delete {
                close_gap: true, ..
            } => "Delete cues and close the gap",
            Self::Delete { .. } => "Delete cues",
            Self::Group(_) => "Group cues",
            Self::Ungroup(_) => "Ungroup cues",
        })
    }

    fn apply(self, project: &mut Project, _context: &EditContext<'_>) -> io::Result<Self::Output> {
        super::batch_apply(project, &self)
    }

    fn merge_key(&self) -> Option<MergeKey> {
        match self {
            Self::Move(movement) => Some(MergeKey::new(movement.ids.join(","), "move")),
            _ => None,
        }
    }
}
