use venom::model::VisualPlacement;

pub enum PlacementChange {
    Cue(Option<VisualPlacement>),
    Track(Option<VisualPlacement>),
}
