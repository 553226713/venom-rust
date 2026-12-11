use std::{io, time::Duration};

const MAX_SAMPLES: usize = 96 * 1024 * 1024 / std::mem::size_of::<(f32, f32)>();

#[derive(Default)]
pub(crate) struct PcmTrack {
    frames: Vec<(f32, f32)>,
}

impl PcmTrack {
    pub(crate) fn sample(&self, index: usize) -> (f32, f32) {
        self.frames.get(index).copied().unwrap_or_default()
    }

    pub(crate) fn insert(&mut self, start: i64, frames: &[(f32, f32)]) -> io::Result<()> {
        let skip = usize::try_from(start.min(0).unsigned_abs()).unwrap_or(usize::MAX);
        let Some(frames) = frames.get(skip..) else {
            return Ok(());
        };
        if frames.is_empty() {
            return Ok(());
        }
        let start = usize::try_from(start.max(0)).map_err(io::Error::other)?;
        let end = start
            .checked_add(frames.len())
            .filter(|end| *end <= MAX_SAMPLES)
            .ok_or_else(|| io::Error::other("decoded audio exceeds the 96 MiB preload limit"))?;
        if end > self.frames.len() {
            if end > self.frames.capacity() {
                let capacity = end
                    .max(self.frames.capacity().saturating_mul(2))
                    .clamp(4096, MAX_SAMPLES);
                self.frames
                    .try_reserve_exact(capacity - self.frames.len())
                    .map_err(io::Error::other)?;
            }
            self.frames.resize(end, (0.0, 0.0));
        }
        self.frames[start..end].copy_from_slice(frames);
        Ok(())
    }
}

pub(crate) fn sample_at(time: Duration, rate: u32) -> usize {
    usize::try_from((time.as_nanos() * u128::from(rate) + 500_000_000) / 1_000_000_000)
        .unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_samples_before_video_origin_and_preserves_silence_in_gaps() {
        let mut pcm = PcmTrack::default();
        pcm.insert(-1, &[(1.0, 1.0), (0.25, 0.5)]).unwrap();
        pcm.insert(3, &[(0.6, 0.9)]).unwrap();
        assert_eq!(pcm.sample(0), (0.25, 0.5));
        assert_eq!(pcm.sample(1), (0.0, 0.0));
        assert_eq!(pcm.sample(3), (0.6, 0.9));
        assert_eq!(pcm.sample(4), (0.0, 0.0));
    }
}
