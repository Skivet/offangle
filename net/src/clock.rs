//! Works out when a player really clicked.
//!
//! Every packet says what the player's own clock showed when it left. The two
//! clocks run equally fast, so all that is missing is how far they are apart.
//! That is found like in NTP: the packet with the shortest round trip was held
//! up the least, and spent half of that trip on each way.

use std::collections::VecDeque;

/// Measurements are kept for this long, in seconds.
const WINDOW: f64 = 2.0;

#[derive(Debug, Default)]
pub struct Clock {
    /// When it came, how long the round trip took, and how far the clocks
    /// were apart. Each has a shorter trip than all before it.
    trips: VecDeque<(f64, f64, f64)>,
}

impl Clock {
    /// A packet that arrived `at`, sent when the player's clock showed
    /// `theirs`, in answer to one that left here at `sent` and had been with
    /// them for `kept`.
    pub fn measure(&mut self, at: f64, theirs: f64, sent: f64, kept: f64) {
        let trip = (at - sent - kept).max(0.0);
        let apart = at - trip / 2.0 - theirs;
        while self.trips.back().is_some_and(|(_, t, _)| *t >= trip) {
            self.trips.pop_back();
        }
        self.trips.push_back((at, trip, apart));
        while self.trips.front().is_some_and(|t| at - t.0 > WINDOW) {
            self.trips.pop_front();
        }
    }

    /// The server's time when the player's clock showed `theirs`.
    pub fn here(&self, theirs: f64) -> Option<f64> {
        self.trips.front().map(|(_, _, apart)| theirs + apart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_moment_on_a_shaky_line() {
        // Their clock is 100 s ahead; 20 ms each way and up to 15 ms more.
        let mut clock = Clock::default();
        let mut rng = sim::random::Rng::new(3);
        let mut wait = || 0.02 + rng.unit() as f64 * 0.015;
        for i in 0..400 {
            let sent = i as f64 / 128.0;
            let there = sent + wait();
            let left = there + 0.004;
            clock.measure(left + wait(), left + 100.0, sent, 0.004);
        }
        let error = clock.here(150.0).unwrap() - 50.0;
        assert!(error.abs() < 0.002, "{error}");
    }
}
