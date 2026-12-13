use venom::{model::VisualPlacement, producer::ScreenEdit};

pub enum StageAction {
    Projector(String),
    DeleteProjector(String),
    ImportModel,
    Scene(venom::producer::SceneEdit),
    SelectScene(Option<String>),
    Screen(Box<ScreenEdit>),
    OpenCanvasSettings,
    Shape(venom::producer::ShapeEdit),
    AssignSurface { cue: String, surface: String },
    Select(Option<String>),
    Place(String, VisualPlacement),
    DropMedia(String, VisualPlacement, Option<String>),
}
