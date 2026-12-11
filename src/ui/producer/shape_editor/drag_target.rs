#[derive(Clone, Copy)]
pub enum DragTarget {
    Move,
    Node(usize, usize),
    Handle(usize, usize, usize),
    Resize(usize),
    Rotate,
    Box,
}
