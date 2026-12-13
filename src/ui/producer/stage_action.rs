use venom::{
    model::VisualPlacement,
    producer::{ScreenEdit, VisibilityEdit},
};

pub enum StageAction {
    Projector(String),
    DeleteProjector(String),
    ImportModel,
    Scene(venom::producer::SceneEdit),
    SelectScene(Option<String>),
    Screen(Box<ScreenEdit>),
    Shape(venom::producer::ShapeEdit),
    Surface(String),
    ToggleExpanded,
    ToggleProjectorPreview(String),
    Masks {
        output: String,
        mask: Option<String>,
    },
    DrawMask {
        output: String,
        mask: Option<String>,
    },
    Visibility(VisibilityEdit),
    AssignSurface {
        cue: String,
        surface: String,
    },
    Select(Option<String>),
    Place(String, VisualPlacement),
    DropMedia(String, VisualPlacement, Option<String>),
}
