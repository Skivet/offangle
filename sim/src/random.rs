//! Small deterministic random numbers.

/// Scrambles a number into one that looks random.
pub fn hash(value: u64) -> u64 {
    let mut x = value.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Two numbers from 0 to 1.
pub fn pair(value: u64) -> [f32; 2] {
    let x = hash(value);
    [
        (x >> 40) as f32 / (1u64 << 24) as f32,
        (x & 0xFF_FFFF) as f32 / (1u64 << 24) as f32,
    ]
}

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(hash(seed))
    }

    /// From 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        pair(self.0)[0]
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }

    pub fn index(&mut self, len: usize) -> usize {
        ((self.unit() * len as f32) as usize).min(len.saturating_sub(1))
    }
}
