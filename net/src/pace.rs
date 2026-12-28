//! Keeps two clocks in step by running one of them slightly faster or slower.

const WINDOW: f64 = 0.5;

/// Watches a safety margin, in seconds, and keeps the smallest one that occurs
/// close to a goal. A shaky connection has a wider spread, so it automatically
/// gets more margin on average, and a good one gets hardly any.
#[derive(Debug)]
pub struct Pace {
    goal: f64,
    /// How much faster or slower the clock may run.
    limit: f64,
    lowest: f64,
    since: f64,
    /// Multiply the time that passes by this.
    pub rate: f64,
}

impl Pace {
    pub fn new(goal: f64, limit: f64) -> Self {
        Self {
            goal,
            limit,
            lowest: f64::INFINITY,
            since: 0.0,
            rate: 1.0,
        }
    }

    pub fn measure(&mut self, margin: f64) {
        self.lowest = self.lowest.min(margin);
    }

    /// Call once per frame. A rate above 1 makes the margin grow.
    pub fn pass(&mut self, seconds: f64) {
        self.since += seconds;
        // Running out is urgent; having too much is not.
        let urgent = self.lowest < 0.0 && self.since > WINDOW * 0.2;
        if self.since < WINDOW && !urgent {
            return;
        }
        if self.lowest.is_finite() {
            let missing = self.goal - self.lowest;
            let share = if missing > 0.0 { 0.7 } else { 0.35 };
            self.rate = 1.0 + (missing * share / WINDOW).clamp(-self.limit, self.limit);
        }
        self.lowest = f64::INFINITY;
        self.since = 0.0;
    }
}
