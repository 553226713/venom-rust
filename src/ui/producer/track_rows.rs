use venom::model::ProjectLayer;

pub struct TrackRows {
    starts: Vec<f32>,
}

impl TrackRows {
    pub const HEIGHT: f32 = 42.0;
    const COLLAPSED_HEIGHT: f32 = 25.0;

    pub fn new(tracks: &[ProjectLayer]) -> Self {
        let mut starts = vec![0.0];
        for track in tracks {
            let height = if track.settings.collapsed {
                Self::COLLAPSED_HEIGHT
            } else {
                Self::HEIGHT
            };
            starts.push(starts.last().unwrap() + height);
        }
        if tracks.is_empty() {
            starts.push(Self::HEIGHT);
        }
        Self { starts }
    }

    pub fn index(&self, y: f32) -> Option<usize> {
        if y < 0.0 || y >= self.height() {
            return None;
        }
        self.starts
            .partition_point(|offset| *offset <= y)
            .checked_sub(1)
    }

    pub fn row(&self, index: usize) -> (f32, f32) {
        let top = self.starts[index];
        (top, self.starts[index + 1] - top)
    }

    pub fn height(&self) -> f32 {
        *self.starts.last().unwrap()
    }
}
