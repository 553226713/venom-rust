#[derive(Clone)]
pub enum ClipboardTarget {
    MediaLibrary,
    Timeline { track: Option<String>, frame: u64 },
}
