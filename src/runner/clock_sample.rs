use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) struct ClockSample {
    midpoint: Instant,
    director_time: Duration,
    round_trip: Duration,
}

impl ClockSample {
    pub(super) fn new(sent: Instant, received: Instant, director_time: Duration) -> Self {
        let round_trip = received.saturating_duration_since(sent);
        Self {
            midpoint: sent + round_trip / 2,
            director_time,
            round_trip,
        }
    }

    pub(super) fn at(self, local: Instant) -> Duration {
        self.director_time
            .saturating_add(local.saturating_duration_since(self.midpoint))
    }

    pub(super) fn prefer_over(self, previous: Self) -> bool {
        self.round_trip <= previous.round_trip
            || self.midpoint.duration_since(previous.midpoint) >= Duration::from_secs(5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_distinct_local_clock_origins_and_round_trip_delays_to_director_time() {
        let local_a = Instant::now();
        let local_b = local_a + Duration::from_secs(120);
        let director_midpoint = Duration::from_secs(4);
        let a = ClockSample::new(
            local_a,
            local_a + Duration::from_millis(10),
            director_midpoint,
        );
        let b = ClockSample::new(
            local_b,
            local_b + Duration::from_millis(50),
            director_midpoint,
        );
        assert_eq!(
            a.at(local_a + Duration::from_millis(105)),
            b.at(local_b + Duration::from_millis(125))
        );
    }

    #[test]
    fn prefers_lower_latency_and_refreshes_an_aging_clock_sample() {
        let start = Instant::now();
        let elapsed = Duration::ZERO;
        let fast = ClockSample::new(start, start + Duration::from_millis(2), elapsed);
        let slow = ClockSample::new(start, start + Duration::from_millis(20), elapsed);
        let next = start + Duration::from_secs(5);
        let refreshed = ClockSample::new(next, next + Duration::from_millis(20), elapsed);
        assert!(!slow.prefer_over(fast));
        assert!(refreshed.prefer_over(fast));
    }
}
