//! The fixture library `mcu_abort`: `Blink`, built with `panic = "abort"` by `McuFixtureLibrary`.

use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use piperine_mcu_fixtures::firmwares::Blink;

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Blink>()
}
