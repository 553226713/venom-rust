use venom::{model::VisualPlacement, producer::ScreenEdit};

pub enum StageAction {
    Screen(ScreenEdit),
    ResizeStage(ScreenEdit),
    Shape(venom::producer::ShapeEdit),
    AssignSurface { cue: String, surface: String },
    Select(Option<String>),
    Place(String, VisualPlacement),
    DropMedia(String, VisualPlacement, Option<String>),
}
