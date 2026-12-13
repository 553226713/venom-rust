use super::{EditCommand, EditContext, EditLabel, MergeKey};
use crate::model::{Project, SceneObject};
use std::io;

pub enum SceneEdit {
    Add(SceneObject),
    Update(SceneObject),
    CommitDrag(SceneObject),
    Delete(String),
}

impl EditCommand for SceneEdit {
    type Output = Option<String>;
    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::Add(_) => "Add 3D object",
            Self::Update(_) | Self::CommitDrag(_) => "Edit 3D object",
            Self::Delete(_) => "Delete 3D object",
        })
    }
    fn merge_key(&self) -> Option<MergeKey> {
        if let Self::Update(o) = self {
            Some(MergeKey::new(&o.id, "scene3d"))
        } else {
            None
        }
    }
    fn apply(self, project: &mut Project, _: &EditContext<'_>) -> io::Result<Option<String>> {
        let objects = &mut project.scene_objects;
        let missing = || io::Error::new(io::ErrorKind::NotFound, "3D object not found");
        match self {
            Self::Add(o) => {
                o.validate()?;
                if objects.iter().any(|other| other.id == o.id) {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "Duplicate 3D object ID",
                    ));
                }
                let id = o.id.clone();
                objects.push(o);
                Ok(Some(id))
            }
            Self::Update(o) | Self::CommitDrag(o) => {
                o.validate()?;
                let target = objects
                    .iter_mut()
                    .find(|x| x.id == o.id)
                    .ok_or_else(missing)?;
                *target = o;
                Ok(Some(target.id.clone()))
            }
            Self::Delete(id) => {
                let index = objects
                    .iter()
                    .position(|x| x.id == id)
                    .ok_or_else(missing)?;
                objects.remove(index);
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Primitive, producer::Document, project_file};
    #[test]
    fn scene_history_and_save_preserve_dual_outputs() {
        let project: Project = serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap();
        let path = std::env::temp_dir().join(format!("scene-{}.venom.json", uuid::Uuid::new_v4()));
        project_file::create(&path, &project).unwrap();
        let mut doc = Document::open(&path).unwrap();
        let mut o = SceneObject::new(Primitive::TEMPLATES[0].clone(), "Arc".into());
        let edge = o.patches()[0][0];
        assert!((edge.x + 4.330127).abs() < 0.0001 && (edge.z - 2.5).abs() < 0.0001);
        doc.execute(SceneEdit::Add(o.clone())).unwrap();
        assert!(doc.execute(SceneEdit::Add(o.clone())).is_err());
        o.scale.x = 0.;
        assert!(doc.execute(SceneEdit::Update(o.clone())).is_err());
        o.scale.x = 2.;
        o.position.y = 3.;
        doc.execute(SceneEdit::Update(o.clone())).unwrap();
        doc.execute(SceneEdit::Delete(o.id.clone())).unwrap();
        doc.undo().unwrap();
        doc.redo();
        assert!(doc.project().scene_objects.is_empty());
        doc.undo().unwrap();
        doc.save().unwrap();
        let loaded = Document::open(&path).unwrap();
        assert_eq!(loaded.project().scene_objects, vec![o]);
        assert_eq!(loaded.project().stage, project.stage);
        std::fs::remove_file(path).unwrap();
    }
}
