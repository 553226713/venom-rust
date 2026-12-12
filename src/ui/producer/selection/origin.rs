#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionOrigin {
    #[default]
    Navigator,
    Timeline,
    Stage,
    Layout,
    Surfaces,
    MediaLibrary,
    Inspector,
}
