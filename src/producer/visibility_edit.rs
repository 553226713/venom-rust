use std::io;

use crate::model::Project;

use super::{EditCommand, EditContext, EditLabel};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibilityTarget {
    Everything,
    Outputs,
    Objects,
    Surfaces,
    Output(String),
    Object(String),
    Surface(String),
}

pub struct VisibilityEdit {
    pub target: VisibilityTarget,
    pub visible: bool,
}

impl EditCommand for VisibilityEdit {
    type Output = ();

    fn label(&self) -> EditLabel {
        EditLabel::new("Show or hide stage items")
    }

    fn apply(self, project: &mut Project, _: &EditContext<'_>) -> io::Result<()> {
        let visible = self.visible;
        let missing = || io::Error::new(io::ErrorKind::NotFound, "Stage item not found");
        match self.target {
            VisibilityTarget::Everything => {
                for output in &mut project.stage.outputs {
                    output.visible = visible;
                }
                for object in &mut project.scene_objects {
                    object.visible = visible;
                }
                for surface in &mut project.stage.surfaces {
                    surface.visible = visible;
                }
            }
            VisibilityTarget::Outputs => {
                for output in &mut project.stage.outputs {
                    output.visible = visible;
                }
            }
            VisibilityTarget::Objects => {
                for object in &mut project.scene_objects {
                    object.visible = visible;
                }
            }
            VisibilityTarget::Surfaces => {
                for surface in &mut project.stage.surfaces {
                    surface.visible = visible;
                }
            }
            VisibilityTarget::Output(id) => {
                project
                    .stage
                    .outputs
                    .iter_mut()
                    .find(|output| output.id == id)
                    .ok_or_else(missing)?
                    .visible = visible;
            }
            VisibilityTarget::Object(id) => {
                project
                    .scene_objects
                    .iter_mut()
                    .find(|object| object.id == id)
                    .ok_or_else(missing)?
                    .visible = visible;
            }
            VisibilityTarget::Surface(id) => {
                project
                    .stage
                    .surfaces
                    .iter_mut()
                    .find(|surface| surface.id == id)
                    .ok_or_else(missing)?
                    .visible = visible;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{producer::Document, project_file};

    #[test]
    fn visibility_edits_are_undoable_and_persisted() {
        let project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
        let path =
            std::env::temp_dir().join(format!("visible-{}.venom.json", uuid::Uuid::new_v4()));
        project_file::create(&path, &project).unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.execute(VisibilityEdit {
            target: VisibilityTarget::Everything,
            visible: false,
        })
        .unwrap();
        assert!(doc.project().stage.outputs.iter().all(|o| !o.visible));
        doc.undo().unwrap();
        assert!(doc.project().stage.outputs.iter().all(|o| o.visible));
        doc.execute(VisibilityEdit {
            target: VisibilityTarget::Output("left".into()),
            visible: false,
        })
        .unwrap();
        doc.save().unwrap();
        let loaded = Document::open(&path).unwrap();
        let outputs = &loaded.project().stage.outputs;
        assert!(!outputs.iter().find(|o| o.id == "left").unwrap().visible);
        assert!(outputs.iter().find(|o| o.id == "right").unwrap().visible);
        std::fs::remove_file(path).unwrap();
    }
}
