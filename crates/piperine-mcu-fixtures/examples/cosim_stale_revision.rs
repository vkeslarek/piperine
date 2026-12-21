//! The fixture library `cosim_stale_revision`: the device of `McuIo`'s shape, its build naming the revision after this one.

use piperine_abi::raw::RawLibrary;
use piperine_mcu_fixtures::fixture_libraries::FixtureLibraries;

/// The library's one entry (ABI §2.1).
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    FixtureLibraries::stale_revision()
}
