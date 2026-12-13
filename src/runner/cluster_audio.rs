use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use super::cluster_state::ClusterState;

pub struct ClusterAudio {
    state: Arc<Mutex<ClusterState>>,
}

impl ClusterAudio {
    pub(super) fn new(state: Arc<Mutex<ClusterState>>) -> Self {
        Self { state }
    }

    pub fn samples(
        &self,
        start: Instant,
        rate: u32,
        count: usize,
    ) -> impl Iterator<Item = (f32, f32)> {
        let plan = self
            .state
            .try_lock()
            .ok()
            .and_then(|state| state.audio_plan());
        let director_start = plan
            .as_ref()
            .map(|plan| plan.clock.at(start))
            .unwrap_or_default();
        let mut peaks = [0u8; 2];
        (0..count).map(move |index| {
            let time = director_start
                + Duration::from_nanos(index as u64 * 1_000_000_000 / u64::from(rate));
            let sample = plan
                .as_ref()
                .map(|plan| plan.sample(time, rate))
                .unwrap_or_default();
            for (peak, value) in peaks.iter_mut().zip([sample.0, sample.1]) {
                *peak = (*peak).max((value.abs() * 100.0).round() as u8);
            }
            if index + 1 == count
                && let Ok(mut state) = self.state.try_lock()
            {
                let stored = state.peaks.get_or_insert([0, 0]);
                for i in 0..2 {
                    stored[i] = stored[i].max(peaks[i]);
                }
            }
            sample
        })
    }
}
