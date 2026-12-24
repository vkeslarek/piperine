//! The fixture library `mcu_pwm`: a 1 kHz PWM on GPIO 2 whose duty steps.

use piperine_mcu::firmware::Firmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu_fixtures::firmwares::PwmSweep;

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    PwmSweep::export()
}
