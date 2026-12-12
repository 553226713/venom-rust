use std::io;

use crate::model::Project;

use super::{EditCommand, EditContext, EditLabel, MergeKey, TrackEdit};

pub struct TrackCommand {
    pub id: String,
    pub edit: TrackEdit,
}

impl EditCommand for TrackCommand {
    type Output = bool;

    fn label(&self) -> EditLabel {
        self.edit.label()
    }

    fn apply(self, project: &mut Project, _context: &EditContext<'_>) -> io::Result<bool> {
        let Self { id, edit } = self;
        edit.apply_to(&id, project)
    }

    fn merge_key(&self) -> Option<MergeKey> {
        self.edit.merge_key(&self.id)
    }
}
