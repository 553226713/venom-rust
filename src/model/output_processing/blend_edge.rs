#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl BlendEdge {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Top => 2,
            Self::Bottom => 3,
        }
    }
}
