//! `piperine-mcu runner`: the child of an isolated firmware.
//!
//! `IsolatedLink` starts it with the link as its standard input. It opens the library, holds it to the checks of ABI §11.3 and
//! §11.5 and asks its device type for an instance; the library's own `create` finds the link asked for and serves it
//! (`ServedFirmware`) until the process ends. Opening is behind the feature `runner`, which the program asks for, so that a
//! firmware's library does not carry a loader.

use std::path::Path;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::RawLibrary;

use crate::isolated_link::{RunnerProgram, ServedFirmware};

/// The process that loads a firmware's library and runs its thread, one message of the link after another.
pub struct FirmwareRunner;

impl FirmwareRunner {
    /// Runs the firmware of `library` until its link stops it, which ends the process: what returns is an error.
    pub fn run(library: &Path) -> Result<(), String> {
        if !ServedFirmware::is_asked() {
            return Err(format!("`{} runner` is started by the simulator, for a core with `isolated: true`", RunnerProgram::NAME));
        }
        let refused = |cause: String| format!("the library {}: {cause}", library.display());
        let opened = FirmwareRunner::open(library).map_err(refused)?;
        let device_type = opened.device_types.get(0).ok_or_else(|| refused("it has no device type".to_string()))?;
        match DeviceHandle::create(device_type, &[]) {
            Ok(_) => Err(refused("it made a device and served no link: its piperine-mcu knows no isolated firmware".to_string())),
            Err(error) => Err(refused(error.to_string())),
        }
    }

    /// Refuses by name: this build has no loader.
    #[cfg(not(feature = "runner"))]
    fn open(_library: &Path) -> Result<&'static RawLibrary, String> {
        Err("piperine-mcu was built without the feature `runner`".to_string())
    }
}

#[cfg(feature = "runner")]
impl FirmwareRunner {
    /// Opens `library` and calls its one export; the handle is leaked, so what the export returned lives to the end of the
    /// process (ABI §2.1).
    fn open(library: &Path) -> Result<&'static RawLibrary, String> {
        // SAFETY: opening a library runs its initializers, the contract of loading any device library: it is the user's own
        // file, which the simulator that started this process already opened.
        let handle = unsafe { libloading::Library::new(library) }.map_err(|error| format!("it cannot be opened: {error}"))?;
        // SAFETY: ABI §2.1 gives `piperine_abi_1` this type; the version is part of the symbol's name.
        let export = unsafe { handle.get::<extern "C" fn() -> *const RawLibrary>(piperine_abi::raw::SYMBOL.as_bytes()) }
            .map(|symbol| *symbol)
            .map_err(|_| format!("it has no symbol `{}`", piperine_abi::raw::SYMBOL))?;
        std::mem::forget(handle);
        FirmwareRunner::checked(export())
    }

    /// The library, once its size and minor version are accepted (ABI §11.3), its revision is this program's (ABI §11.5) and
    /// its device types can be read: nothing of it is called before.
    fn checked(library: *const RawLibrary) -> Result<&'static RawLibrary, String> {
        use piperine_abi::raw::{MINOR, REVISION, SYMBOL};
        if library.is_null() || !library.is_aligned() {
            return Err(format!("{SYMBOL} returned no library"));
        }
        // SAFETY: ABI §2.1: the pointer is to a library that lives until the process ends. Only its first two fields are read,
        // which every version has.
        let (size, minor) = unsafe { ((*library).size, (*library).minor) };
        if (size as usize) < size_of::<RawLibrary>() || minor > MINOR {
            return Err(format!("its descriptor has {size} bytes and the minor version {minor}; this program reads {} bytes and up to {MINOR}", size_of::<RawLibrary>()));
        }
        // SAFETY: the same pointer, whose size was just checked to cover every field; the handle is leaked, so it is `'static`.
        let library: &'static RawLibrary = unsafe { &*library };
        if let Some(revision) = RawLibrary::build_revision(library.build.as_str()).filter(|revision| *revision != REVISION) {
            return Err(format!("it was built against piperine-abi r{revision}, and this program reads piperine-abi r{REVISION}"));
        }
        if !library.device_types.is_readable() {
            return Err("its device types are not readable".to_string());
        }
        Ok(library)
    }
}
