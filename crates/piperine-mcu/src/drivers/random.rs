//! The random source: the same bytes at every run.

use std::rc::Rc;

use piperine_embedded::chip::ProvidesRandom;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::random::RandomSource;

use crate::clock::FirmwareClock;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A generator with the seed of the core, the same for every core and every run: a run repeats bit for bit. It is SplitMix64,
/// and no source of secrets.
pub struct SimulatedRandom {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The state.
    state: u64,
}

impl SimulatedRandom {
    /// The seed of the core.
    const SEED: u64 = 0x5049_5045_5249_4E45;

    /// The next 64 bits.
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.state ^ (self.state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
}

impl RandomSource for SimulatedRandom {
    /// Fills `bytes`, in one call.
    fn fill(&mut self, bytes: &mut [u8]) {
        self.clock.call(CallKind::Register);
        for chunk in bytes.chunks_mut(8) {
            let drawn = self.next().to_le_bytes();
            chunk.copy_from_slice(&drawn[..chunk.len()]);
        }
    }
}

impl ProvidesRandom for Simulated {
    type Random = SimulatedRandom;

    /// Takes the source.
    fn random(&mut self) -> Result<SimulatedRandom, ConfigError> {
        self.claim(Claim::Random, "the random source")?;
        Ok(SimulatedRandom { clock: Rc::clone(self.clock()), state: SimulatedRandom::SEED })
    }
}
