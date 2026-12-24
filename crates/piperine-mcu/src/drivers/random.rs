//! The random source: the same bytes at every run.

use piperine_embedded::chip::ProvidesRandom;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::random::RandomSource;

use crate::simulated::Simulated;

/// A generator with the seed of the core.
pub struct SimulatedRandom;

impl RandomSource for SimulatedRandom {
    /// Fills `bytes`.
    fn fill(&mut self, _bytes: &mut [u8]) {
        panic!("not built yet (mcu-toolkit T55): the random source")
    }
}

impl ProvidesRandom for Simulated {
    type Random = SimulatedRandom;

    /// Takes the source.
    fn random(&mut self) -> Result<SimulatedRandom, ConfigError> {
        panic!("not built yet (mcu-toolkit T55): the random source")
    }
}
