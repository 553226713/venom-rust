use super::BatchCueMove;

pub enum CueBatch {
    Move(BatchCueMove),
    Delete { ids: Vec<String>, close_gap: bool },
    Group(Vec<String>),
    Ungroup(Vec<String>),
}
