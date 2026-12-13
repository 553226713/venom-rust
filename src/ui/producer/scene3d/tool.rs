#[derive(Default, PartialEq)]
pub(super) enum Tool {
    #[default]
    Select,
    Lens(String),
    Geometry(String),
    Masks(String),
    PlaceProjector(String),
    Placement,
    Surfaces,
}
impl Tool {
    pub fn output(&self) -> Option<&str> {
        match self {
            Self::Lens(s) | Self::Geometry(s) | Self::Masks(s) | Self::PlaceProjector(s) => Some(s),
            _ => None,
        }
    }
}
