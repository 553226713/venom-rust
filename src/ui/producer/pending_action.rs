use std::path::PathBuf;

pub enum PendingAction {
    Open(PathBuf),
    Create(PathBuf),
    Home,
    Close,
}
