//! The firmware author's trait: a program for the generic MCU, in the `setup`/`loop` style, and the library a
//! firmware's `cdylib` exports.
//!
//! The user's crate writes the one exported symbol, which only a library can own:
//!
//! ```text
//! #[unsafe(no_mangle)]
//! pub extern "C" fn piperine_abi_1() -> *const piperine_mcu::piperine_abi::raw::RawLibrary {
//!     Blink::export()
//! }
//! ```

use std::any::TypeId;
use std::sync::{Mutex, OnceLock, PoisonError};

use piperine_abi::raw::{RawDeviceType, RawLibrary};

use crate::device::McuDevice;
use crate::mcu::Mcu;

/// A program for the generic MCU: `setup` once, then `loop_once` until the analysis ends.
///
/// The firmware runs on a thread of its own, in lockstep with the solver: its time is the simulated time in ticks
/// of the session's resolution, and it moves only through the HAL (a call costs `call_cost`, a delay its span, a pass
/// of the loop `loop_cost`). Each transient starts it again from `setup`, with a new value.
///
/// A firmware is not `Send`: its handles share the thread's clock, and the value never leaves the firmware thread.
///
/// Two limits are the author's. A run is deterministic, bit for bit, only while the firmware reads nothing but the
/// HAL: the wall clock, randomness, or global state another instance shares make it depend on the machine. And a
/// firmware must let the stop through: the end of a run unwinds the firmware from the HAL call it is parked in, so a
/// firmware that catches that unwind (`catch_unwind` around its calls) and goes on without the HAL leaves its thread
/// running; the simulator then detaches the thread after the watchdog and says so in the log. A firmware that spins
/// with no HAL call fails the run at the watchdog, and its thread is detached too: neither can be stopped in-process,
/// so each holds one core until the process exits, and the fault says so ("its thread is detached and holds one core
/// until the process exits (N detached in this firmware library)").
pub trait Firmware: Sized + 'static {
    /// Takes the pins and channels the program uses and returns its state.
    fn setup(mcu: &mut Mcu) -> Self;

    /// One pass of the main loop.
    fn loop_once(&mut self, mcu: &mut Mcu);

    /// The library `piperine_abi_1` returns: one device type, `mcu`, running this firmware, its build naming the
    /// revision of `piperine-abi` it was built against. The same library at every call.
    fn export() -> *const RawLibrary {
        McuLibraries::of::<Self>()
    }
}

/// The libraries of the firmware types of a process, one per type, written once and kept to the end of the process
/// (ABI §2.1). Rust has no generic statics, so they are kept by `TypeId`; an entry never changes once written, so
/// the library holds no mutable state a device reads (ABI §12.2).
pub struct McuLibraries;

impl McuLibraries {
    /// The library of the firmware `F`, built at the first call.
    pub fn of<F: Firmware>() -> &'static RawLibrary {
        static LIBRARIES: OnceLock<Mutex<Vec<(TypeId, &'static RawLibrary)>>> = OnceLock::new();
        let mut libraries = LIBRARIES.get_or_init(|| Mutex::new(Vec::new())).lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, library)) = libraries.iter().find(|(firmware, _)| *firmware == TypeId::of::<F>()) {
            return library;
        }
        let device_types: &'static [RawDeviceType] = Box::leak(Box::new([RawDeviceType::implemented_by::<McuDevice<F>>("mcu")]));
        let library: &'static RawLibrary = Box::leak(Box::new(RawLibrary::revised(std::any::type_name::<F>(), device_types)));
        libraries.push((TypeId::of::<F>(), library));
        library
    }
}

#[cfg(test)]
mod tests {
    use super::{Firmware, McuLibraries};
    use crate::mcu::Mcu;
    use piperine_abi::caller::DeviceHandle;
    use piperine_abi::raw::{REVISION_BUILD, RawLibrary};

    /// A firmware that does nothing.
    struct Quiet;

    impl Firmware for Quiet {
        fn setup(_mcu: &mut Mcu) -> Quiet {
            Quiet
        }

        fn loop_once(&mut self, mcu: &mut Mcu) {
            mcu.delay_ms(1);
        }
    }

    /// Another firmware that does nothing.
    struct Still;

    impl Firmware for Still {
        fn setup(_mcu: &mut Mcu) -> Still {
            Still
        }

        fn loop_once(&mut self, mcu: &mut Mcu) {
            mcu.delay_ms(1);
        }
    }

    #[test]
    fn export_returns_one_device_type() {
        let library: &RawLibrary = McuLibraries::of::<Quiet>();
        assert!(std::ptr::eq(library, Quiet::export()), "export returns the library of its type");
        let names: Vec<&str> = library.device_types.iter().map(|device_type| device_type.name().as_str()).collect();
        assert_eq!(names, ["mcu"], "one device type, mcu");
        assert_eq!(library.build.as_str(), REVISION_BUILD, "the build names the ABI revision");
        let device_type = library.device_types.iter().next().expect("the device type mcu");
        assert!(DeviceHandle::create(device_type, &[]).is_ok(), "the device type creates an instance at its defaults");
    }

    #[test]
    fn export_is_stable_per_firmware_type() {
        assert_eq!(Quiet::export(), Quiet::export(), "one library per firmware type");
        assert_ne!(Quiet::export(), Still::export(), "each firmware type has its own library");
    }
}
