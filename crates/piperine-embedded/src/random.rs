//! The random source, which `embedded-hal` 1.0 leaves out.

/// A source of random bytes. The simulator's is seeded, so a run repeats.
pub trait RandomSource {
    /// Fills `bytes`.
    fn fill(&mut self, bytes: &mut [u8]);
}
