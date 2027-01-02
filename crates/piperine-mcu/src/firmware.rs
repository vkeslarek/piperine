//! `SimulatedFirmware`, a firmware bound to the chip it is simulated on, and the library its `cdylib` exports.
//!
//! The firmware itself is a function generic over `Chip`, in a library of its own that a chip's binary links too. The
//! simulator's `cdylib` names the chip, and writes the one exported symbol, which only a library can own:
//!
//! ```text
//! #[unsafe(no_mangle)]
//! pub extern "C" fn piperine_abi_1() -> *const piperine_mcu::piperine_abi::raw::RawLibrary {
//!     Simulated::export::<Supply>()
//! }
//! ```

use std::any::TypeId;
use std::sync::{Mutex, OnceLock, PoisonError};

use piperine_abi::raw::{RawDeviceType, RawLibrary};
use piperine_embedded::description::ChipDescription;

use crate::device::McuDevice;
use crate::simulated::Simulated;

/// A firmware and the chip it is simulated on.
///
/// The firmware runs on a thread of its own, in lockstep with the solver: its time is the simulated time in ticks of the
/// session's resolution, and it moves only through the chip (a call costs what the description gives, a delay its span).
/// Each transient starts it again from `run`, with a new chip.
///
/// Each start of the firmware, at a transient and at a reset, has `static` values of its own, as its library sets them: it
/// runs in a copy of the library, which is closed when it ends. Heap memory it leaks, or holds in a `static` value, is lost
/// with the copy. A firmware that uses threads, channels or `std::thread::current` takes a key of the process at each start,
/// and is refused by name when about a thousand are gone; `isolated: true` has no such limit.
///
/// Two limits are the author's. A run is deterministic, bit for bit, only while the firmware reads nothing but the chip:
/// the wall clock makes it depend on the machine. And a firmware must let the
/// stop through: the end of a run unwinds the firmware from the call it is parked in, so a firmware that catches that
/// unwind (`catch_unwind` around its calls) and goes on without the chip leaves its thread running; the simulator then
/// detaches the thread after the watchdog and says so in the log. A firmware that spins with no call to the chip fails the
/// run at the watchdog, and its thread is detached too: neither can be stopped in-process, so each holds one core until
/// the process exits, and the fault says so ("its thread is detached and holds one core until the process exits (N
/// detached in this firmware library)").
pub trait SimulatedFirmware: 'static {
    /// The chip: the MSL side of the design must have its pads, channels and bits.
    const DESCRIPTION: &'static ChipDescription;

    /// The firmware's entry, which never returns.
    fn run(chip: Simulated) -> !;
}

/// The libraries of the firmware types of a process, one per type, written once and kept to the end of the process
/// (ABI §2.1). Rust has no generic statics, so they are kept by `TypeId`; an entry never changes once written, so
/// the library holds no mutable state a device reads (ABI §12.2).
pub struct McuLibraries;

impl McuLibraries {
    /// The library of the firmware `F`, built at the first call: one device type, `mcu`, its build naming the revision of
    /// `piperine-abi` it was built against.
    pub fn of<F: SimulatedFirmware>() -> &'static RawLibrary {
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
    use super::{McuLibraries, SimulatedFirmware};
    use crate::simulated::Simulated;
    use crate::sketch::Sketch;
    use piperine_abi::caller::DeviceHandle;
    use piperine_abi::raw::{REVISION_BUILD, RawLibrary};
    use piperine_embedded::description::ChipDescription;
    use piperine_embedded::hal::delay::DelayNs;

    /// A firmware that does nothing.
    struct Quiet;

    impl SimulatedFirmware for Quiet {
        const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

        fn run(mut chip: Simulated) -> ! {
            loop {
                chip.delay_ms(1);
            }
        }
    }

    /// Another firmware that does nothing, written as a sketch.
    struct Still;

    impl Sketch for Still {
        fn setup(_chip: &mut Simulated) -> Still {
            Still
        }

        fn loop_once(&mut self, chip: &mut Simulated) {
            chip.delay_ms(1);
        }
    }

    #[test]
    fn export_returns_one_device_type() {
        let library: &RawLibrary = McuLibraries::of::<Quiet>();
        assert!(std::ptr::eq(library, Simulated::export::<Quiet>()), "export returns the library of its type");
        let names: Vec<&str> = library.device_types.iter().map(|device_type| device_type.name().as_str()).collect();
        assert_eq!(names, ["mcu"], "one device type, mcu");
        assert_eq!(library.build.as_str(), REVISION_BUILD, "the build names the ABI revision");
        let device_type = library.device_types.iter().next().expect("the device type mcu");
        assert!(DeviceHandle::create(device_type, &[]).is_ok(), "the device type creates an instance at its defaults");
    }

    #[test]
    fn export_is_stable_per_firmware_type() {
        assert_eq!(Simulated::export::<Quiet>(), Simulated::export::<Quiet>(), "one library per firmware type");
        assert_ne!(Simulated::export::<Quiet>(), Simulated::export::<Still>(), "each firmware type has its own library");
    }
}
