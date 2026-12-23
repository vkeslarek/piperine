//! The fixture library `cosim_small_size`: the device of `McuIo`'s shape, its `Library.size` under the `Library` a loader reads.

use piperine_abi::raw::RawLibrary;
use piperine_mcu_fixtures::fixture_libraries::FixtureLibraries;

/// The library's one entry (ABI §2.1).
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    FixtureLibraries::small_size()
}
