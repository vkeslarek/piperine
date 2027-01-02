//! The fixture library `mcu_heartbeat`: `Heartbeat`, written against the `embedded-hal` traits, on the simulated chip.

use piperine_mcu::drivers::gpio::{SimulatedInput, SimulatedOutput};
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::{Simulated, SimulatedDelay};
use piperine_mcu_fixtures::heartbeat::Heartbeat;

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Heartbeat<SimulatedOutput, SimulatedInput, SimulatedDelay>>()
}
