use std::time::Duration;

pub trait Clock {
    /// Elapsed time from a fixed origin, nondecreasing across calls.
    fn now(&self) -> Duration;
}
