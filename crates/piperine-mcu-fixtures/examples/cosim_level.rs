//! The fixture library `cosim_level`: the cosim device with real ports, whose reaction doubles a level.

use piperine_abi::raw::RawLibrary;
use piperine_mcu_fixtures::doubled_level::DoubledLevel;

/// The library's one entry (ABI §2.1).
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    DoubledLevel::library()
}
