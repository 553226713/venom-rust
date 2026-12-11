use std::{collections::VecDeque, sync::Arc, time::Duration};

use super::VideoFrame;

#[derive(Default)]
pub(super) struct FrameBuffer {
    pub(super) target: Duration,
    pub(super) frames: VecDeque<Arc<VideoFrame>>,
    pub(super) window_start: Duration,
    pub(super) eof: bool,
    pub(super) closed: bool,
    pub(super) error: Option<String>,
}

impl FrameBuffer {
    pub(super) fn frame_at(&self, target: Duration) -> Option<Arc<VideoFrame>> {
        let newest = self.frames.back()?;
        if target < self.window_start || (target > newest.timestamp && !self.eof) {
            return None;
        }
        let index = self
            .frames
            .partition_point(|frame| frame.timestamp <= target);
        self.frames.get(index.saturating_sub(1)).cloned()
    }

    pub(super) fn trim(&mut self) {
        while self
            .frames
            .get(1)
            .is_some_and(|frame| frame.timestamp <= self.target)
        {
            self.frames.pop_front();
            self.window_start = self.frames[0].timestamp;
        }
    }

    pub(super) fn should_seek(&self) -> bool {
        const SEEK_GAP: Duration = Duration::from_millis(400);
        self.target < self.window_start
            || (!self.eof
                && self
                    .frames
                    .back()
                    .is_some_and(|last| self.target > last.timestamp.saturating_add(SEEK_GAP)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ms: u64) -> Arc<VideoFrame> {
        Arc::new(VideoFrame {
            timestamp: Duration::from_millis(ms),
            size: [1, 1],
            rgba: vec![0; 4],
        })
    }

    #[test]
    fn selects_the_latest_frame_at_or_before_target_and_waits_for_future_data() {
        let mut buffer = FrameBuffer {
            frames: [frame(0), frame(33), frame(100)].into(),
            ..Default::default()
        };
        assert_eq!(
            buffer
                .frame_at(Duration::from_millis(99))
                .unwrap()
                .timestamp,
            Duration::from_millis(33)
        );
        assert!(buffer.frame_at(Duration::from_millis(101)).is_none());
        buffer.eof = true;
        assert_eq!(
            buffer.frame_at(Duration::from_secs(1)).unwrap().timestamp,
            Duration::from_millis(100)
        );
        buffer.target = Duration::from_millis(100);
        buffer.trim();
        assert!(buffer.frame_at(Duration::from_millis(99)).is_none());
        buffer.target = Duration::from_millis(99);
        assert!(buffer.should_seek());
    }
}
