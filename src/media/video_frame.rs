use std::time::Duration;

pub struct VideoFrame {
    pub(super) timestamp: Duration,
    pub(super) size: [usize; 2],
    pub(super) rgba: Vec<u8>,
}

impl VideoFrame {
    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}
