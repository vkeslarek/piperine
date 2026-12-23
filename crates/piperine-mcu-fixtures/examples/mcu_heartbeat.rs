//! The fixture library `mcu_heartbeat`: the firmware written against the `embedded-hal` traits alone.

use piperine_mcu::firmware::Firmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu_fixtures::heartbeat::Heartbeat;
use piperine_mcu::digital::{InputPin, OutputPin};
use piperine_mcu::serial::McuDelay;

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Heartbeat::<OutputPin, InputPin, McuDelay>::export()
}
