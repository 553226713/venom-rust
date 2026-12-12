use std::io;

use crate::model::{Project, ProjectionShape};

use super::{EditCommand, EditContext, EditLabel, MergeKey};

pub enum ShapeEdit {
    Save {
        output: Option<String>,
        shape: ProjectionShape,
    },
    Delete {
        output: Option<String>,
        id: String,
    },
}

impl ShapeEdit {
    pub(super) fn apply(self, project: &mut Project) -> io::Result<()> {
        let (output, id, replacement) = match self {
            Self::Save { output, shape } => {
                shape.validate()?;
                (output, shape.id.clone(), Some(shape))
            }
            Self::Delete { output, id } => (output, id, None),
        };
        let shapes = if let Some(output) = output.as_ref() {
            &mut project
                .stage
                .outputs
                .iter_mut()
                .find(|screen| screen.id == *output)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Screen no longer exists"))?
                .masks
        } else {
            &mut project.stage.surfaces
        };
        let index = shapes.iter().position(|shape| shape.id == id);
        match (index, replacement) {
            (Some(index), Some(shape)) => shapes[index] = shape,
            (None, Some(shape)) => shapes.push(shape),
            (Some(index), None) => {
                shapes.remove(index);
                if output.is_none() {
                    for cue in project.layers.iter_mut().flat_map(|layer| &mut layer.cues) {
                        if cue.surface_id.as_deref() == Some(&id) {
                            cue.surface_id = None;
                        }
                    }
                }
            }
            (None, None) => {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "Shape no longer exists",
                ));
            }
        }
        Ok(())
    }
}

impl EditCommand for ShapeEdit {
    type Output = ();

    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::Save { .. } => "Update projection shape",
            Self::Delete { .. } => "Delete projection shape",
        })
    }

    fn apply(self, project: &mut Project, _context: &EditContext<'_>) -> io::Result<()> {
        ShapeEdit::apply(self, project)
    }

    fn merge_key(&self) -> Option<MergeKey> {
        match self {
            Self::Save { shape, .. } => Some(MergeKey::new(&shape.id, "shape")),
            Self::Delete { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests;
