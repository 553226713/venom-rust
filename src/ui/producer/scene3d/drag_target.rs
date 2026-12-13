use venom::model::{SceneObject, StageOutput};

pub(super) enum DragTarget {
    Object(SceneObject),
    Projector(Box<StageOutput>),
}
