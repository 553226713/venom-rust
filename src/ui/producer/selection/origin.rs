#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionOrigin {
    #[default]
    Navigator,
    Timeline,
    Stage,
    Surfaces,
    MediaLibrary,
    Inspector,
}
