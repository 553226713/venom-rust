use std::io;

use crate::model::Project;

use super::EditContext;
use crate::producer::{EditLabel, MergeKey};

pub trait EditCommand {
    type Output;

    fn label(&self) -> EditLabel;

    fn apply(self, project: &mut Project, context: &EditContext<'_>) -> io::Result<Self::Output>;

    fn merge_key(&self) -> Option<MergeKey> {
        None
    }
}
