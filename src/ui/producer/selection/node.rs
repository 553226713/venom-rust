#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeRef {
    pub contour: usize,
    pub index: usize,
}

impl From<(usize, usize)> for NodeRef {
    fn from((contour, index): (usize, usize)) -> Self {
        Self { contour, index }
    }
}
