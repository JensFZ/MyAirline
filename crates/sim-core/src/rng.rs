//! Deterministic randomness.
//!
//! Each domain gets its own stream derived from the campaign seed. Adding a
//! new random draw in, say, the weather system then cannot shift the numbers
//! the aircraft market draws — which is what keeps old saves and replays
//! reproducible as the game grows.

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stream {
    Demand,
    Weather,
    Market,
    Staff,
    Events,
    Ai,
    Maintenance,
    Fuel,
    Charter,
}

impl Stream {
    /// Stable per-variant salt. Never renumber these — doing so invalidates
    /// every existing save's future random sequence.
    fn salt(self) -> u64 {
        match self {
            Stream::Demand => 0x01,
            Stream::Weather => 0x02,
            Stream::Market => 0x03,
            Stream::Staff => 0x04,
            Stream::Events => 0x05,
            Stream::Ai => 0x06,
            Stream::Maintenance => 0x07,
            Stream::Fuel => 0x08,
            Stream::Charter => 0x09,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rngs {
    seed: u64,
    /// Draw counter per stream, so state survives save/load without
    /// serialising the generators themselves.
    draws: [u64; 9],
}

impl Rngs {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            draws: [0; 9],
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Returns a generator positioned at the stream's current draw count and
    /// advances that count, so consecutive calls never repeat a sequence.
    pub fn stream(&mut self, stream: Stream) -> Pcg64Mcg {
        let idx = stream.salt() as usize - 1;
        let draw = self.draws[idx];
        self.draws[idx] = draw.wrapping_add(1);
        Pcg64Mcg::seed_from_u64(
            self.seed.rotate_left(17)
                ^ stream.salt().wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ draw.wrapping_mul(0xBF58_476D_1CE4_E5B9),
        )
    }

    pub fn gen_range_f32(&mut self, stream: Stream, lo: f32, hi: f32) -> f32 {
        self.stream(stream).gen_range(lo..hi)
    }

    pub fn chance(&mut self, stream: Stream, probability: f32) -> bool {
        self.stream(stream).gen::<f32>() < probability
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_yields_same_sequence() {
        let mut a = Rngs::new(42);
        let mut b = Rngs::new(42);
        let seq_a: Vec<f32> = (0..8)
            .map(|_| a.gen_range_f32(Stream::Demand, 0.0, 1.0))
            .collect();
        let seq_b: Vec<f32> = (0..8)
            .map(|_| b.gen_range_f32(Stream::Demand, 0.0, 1.0))
            .collect();
        assert_eq!(seq_a, seq_b);
    }

    #[test]
    fn consecutive_draws_differ() {
        let mut r = Rngs::new(7);
        let first = r.gen_range_f32(Stream::Demand, 0.0, 1.0);
        let second = r.gen_range_f32(Stream::Demand, 0.0, 1.0);
        assert_ne!(first, second);
    }

    #[test]
    fn streams_are_independent() {
        // Drawing from Weather must not shift what Demand produces next.
        let mut a = Rngs::new(99);
        let baseline = a.gen_range_f32(Stream::Demand, 0.0, 1.0);

        let mut b = Rngs::new(99);
        let _ = b.gen_range_f32(Stream::Weather, 0.0, 1.0);
        assert_eq!(b.gen_range_f32(Stream::Demand, 0.0, 1.0), baseline);
    }
}
