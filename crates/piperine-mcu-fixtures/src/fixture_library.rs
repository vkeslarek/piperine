//! `McuFixtureLibrary`: the file of a fixture library, built once per test process (planning decision 1). Each library
//! is an `[[example]]` of this package with `crate-type = ["cdylib"]`; the first request for a name runs
//! `cargo build -p piperine-mcu-fixtures --example <name> --offline --target-dir <target>/mcu-fixtures`, in a target
//! directory of its own so no lock is shared with the running `cargo test`, and later requests return the same file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

/// The fixture libraries built in this process, by name, and how many builds ran.
#[derive(Default)]
struct BuiltLibraries {
    /// The file of each library built, by its example name.
    files: HashMap<String, PathBuf>,
    /// The number of `cargo build` runs this process made, by example name.
    builds: HashMap<String, usize>,
}

/// The file of a fixture library, built on its first request.
pub struct McuFixtureLibrary;

impl McuFixtureLibrary {
    /// The library `cosim_good`: the device of `McuIo`'s shape alone.
    pub const GOOD: &'static str = "cosim_good";
    /// The library `cosim_devices`: every device type, that one and each mismatch device.
    pub const DEVICES: &'static str = "cosim_devices";
    /// The library `cosim_no_entry`: no `piperine_abi_1`.
    pub const NO_ENTRY: &'static str = "cosim_no_entry";
    /// The library `cosim_stale_revision`: a build string naming the revision after this one.
    pub const STALE_REVISION: &'static str = "cosim_stale_revision";
    /// The library `cosim_small_size`: a `Library.size` under the `Library` a loader reads.
    pub const SMALL_SIZE: &'static str = "cosim_small_size";
    /// The library `cosim_newer_minor`: a `Library.minor` newer than this crate's.
    pub const NEWER_MINOR: &'static str = "cosim_newer_minor";
    /// The firmware library `mcu_starts`: the smallest firmware that counts its starts, alone, with a thread or with `thread::current`.
    pub const STARTS: &'static str = "mcu_starts";
    /// The firmware library `mcu_idle`: a sleep, with idle buses, a PWM, or the buses and short delays by the levels of two pads at the start.
    pub const IDLE: &'static str = "mcu_idle";
    /// The library `cosim_level`: the device with real ports, which doubles a level.
    pub const LEVEL: &'static str = "cosim_level";
    /// The firmware library `mcu_blink`: toggles GPIO 0 every 1 ms.
    pub const BLINK: &'static str = "mcu_blink";
    /// The firmware library `mcu_reader`: toggles GPIO 0, reads GPIO 1 and the ADC on GPIO 2 and prints both.
    pub const READER: &'static str = "mcu_reader";
    /// The firmware library `mcu_pwm`: a 1 kHz PWM on GPIO 2 whose duty steps.
    pub const PWM: &'static str = "mcu_pwm";
    /// The firmware library `mcu_serial`: serial lines, one of 300 bytes.
    pub const SERIAL: &'static str = "mcu_serial";
    /// The firmware library `mcu_flex`: GPIO 3 through the modes of a flex pin.
    pub const FLEX: &'static str = "mcu_flex";
    /// The firmware library `mcu_dac`: a ramp of the DAC on GPIO 16.
    pub const DAC: &'static str = "mcu_dac";
    /// The firmware library `mcu_panic`: panics in its third pass.
    pub const PANIC: &'static str = "mcu_panic";
    /// The firmware library `mcu_spin`: spins with no call to the chip.
    pub const SPIN: &'static str = "mcu_spin";
    /// The firmware library `mcu_abort`: `Blink`, built with `panic = "abort"` by `McuFixtureLibrary`.
    pub const ABORT: &'static str = "mcu_abort";
    /// The firmware library `mcu_heartbeat`: the firmware written against the `embedded-hal` traits alone.
    pub const HEARTBEAT: &'static str = "mcu_heartbeat";
    /// The firmware library `mcu_live`: prints how many firmwares of the library are alive in the process.
    pub const LIVE: &'static str = "mcu_live";
    /// The firmware library `mcu_buck`: the control of a synchronous buck: a power PWM with a dead time and a break input, its ADC triggered at the centre.
    pub const BUCK: &'static str = "mcu_buck";
    /// The firmware library `mcu_shared_bus`: devices that share a bus through `embedded-hal-bus`.
    pub const SHARED_BUS: &'static str = "mcu_shared_bus";
    /// The firmware library `mcu_sensor`: a chip that is a sensor: the target side of I2C and of SPI.
    pub const SENSOR: &'static str = "mcu_sensor";
    /// The firmware library `mcu_sht4x`: the crate `sht4x`, unmodified, over I2C.
    pub const SHT4X: &'static str = "mcu_sht4x";
    /// The firmware library `mcu_ina219`: the crate `ina219`, unmodified, over I2C.
    pub const INA219: &'static str = "mcu_ina219";
    /// The firmware library `mcu_w25q32`: the crate `w25q32jv`, unmodified, over SPI.
    pub const W25Q32: &'static str = "mcu_w25q32";
    /// The firmware library `mcu_ds18b20`: the crates `one-wire-bus` and `ds18b20`, unmodified, on one open-drain pin.
    pub const DS18B20: &'static str = "mcu_ds18b20";
    /// The firmware library `mcu_pmsx003`: the crate `pmsx003`, unmodified, over `embedded-io` 0.6.
    pub const PMSX003: &'static str = "mcu_pmsx003";
    /// The firmware library `mcu_legacy`: a driver of `embedded-hal` 0.2 alone, through `embedded-hal-compat`.
    pub const LEGACY: &'static str = "mcu_legacy";
    /// The firmware library `mcu_echo_interrupt`: the serial echo by interrupts.
    pub const ECHO_INTERRUPT: &'static str = "mcu_echo_interrupt";
    /// The firmware library `mcu_echo_polled`: the serial echo by polled calls.
    pub const ECHO_POLLED: &'static str = "mcu_echo_polled";
    /// The firmware library `mcu_echo_async`: the serial echo by futures.
    pub const ECHO_ASYNC: &'static str = "mcu_echo_async";
    /// The firmware library `mcu_conformance`: the conformance suite on the simulated chip.
    pub const CONFORMANCE: &'static str = "mcu_conformance";
    /// The firmware library `mcu_all`: the cases of the kernel, chosen by the levels of the pads at the start, with a peripheral of each kind.
    pub const ALL: &'static str = "mcu_all";
    /// The firmware library `mcu_pins`: the cases of the pins, chosen by the levels of the pads at the start.
    pub const PINS: &'static str = "mcu_pins";
    /// The firmware library `mcu_converters`: the cases of the converters, chosen by the levels of the pads at the start.
    pub const CONVERTERS: &'static str = "mcu_converters";
    /// The firmware library `mcu_supply`: the firmware of the example `bench_supply`.
    pub const SUPPLY: &'static str = "mcu_supply";
    /// The firmware library `mcu_quiet`: a firmware that waits in short polls while the chip listens.
    pub const QUIET: &'static str = "mcu_quiet";
    /// Every firmware library.
    pub const FIRMWARES: [&'static str; 31] = [
        Self::BLINK, Self::READER, Self::PWM, Self::SERIAL, Self::FLEX, Self::DAC,
        Self::PANIC, Self::SPIN, Self::ABORT, Self::HEARTBEAT, Self::LIVE, Self::BUCK,
        Self::SHARED_BUS, Self::SENSOR, Self::SHT4X, Self::INA219, Self::W25Q32, Self::DS18B20,
        Self::PMSX003, Self::LEGACY, Self::ECHO_INTERRUPT, Self::ECHO_POLLED, Self::ECHO_ASYNC, Self::CONFORMANCE,
        Self::ALL, Self::PINS, Self::CONVERTERS, Self::STARTS, Self::IDLE, Self::SUPPLY, Self::QUIET,
    ];

    /// The built file of the library `name` (an example of this package), built once per process. A build that fails
    /// panics with cargo's output: the fixture is broken, and a test of it cannot run.
    pub fn path(name: &str) -> PathBuf {
        let mut built = Self::built().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(file) = built.files.get(name) {
            return file.clone();
        }
        let file = Self::build(name);
        *built.builds.entry(name.to_string()).or_default() += 1;
        built.files.insert(name.to_string(), file.clone());
        file
    }

    /// The libraries built so far in this process.
    fn built() -> &'static Mutex<BuiltLibraries> {
        static BUILT: OnceLock<Mutex<BuiltLibraries>> = OnceLock::new();
        BUILT.get_or_init(|| Mutex::new(BuiltLibraries::default()))
    }

    /// Runs `cargo build` for the example `name` and returns the file it wrote. The library `mcu_abort` is built with
    /// `RUSTFLAGS="-C panic=abort"`, in a target directory of its own, so no other build changes.
    fn build(name: &str) -> PathBuf {
        let target = if name == Self::ABORT { Self::target_directory().with_extension("abort") } else { Self::target_directory() };
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let mut command = Command::new(cargo);
        command
            .current_dir(Self::workspace_root())
            .args(["build", "-p", "piperine-mcu-fixtures", "--example", name, "--offline", "--target-dir"])
            .arg(&target);
        if name == Self::ABORT {
            command.env_remove("CARGO_ENCODED_RUSTFLAGS").env("RUSTFLAGS", "-C panic=abort");
        }
        let output = command.output().unwrap_or_else(|error| panic!("cargo runs to build the fixture library {name}: {error}"));
        assert!(output.status.success(), "the fixture library {name} builds:\n{}", String::from_utf8_lossy(&output.stderr));
        let file = target.join("debug").join("examples").join(format!("{}{name}{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
        assert!(file.is_file(), "the build of {name} wrote {}", file.display());
        file
    }

    /// The root of the workspace, two directories above this crate.
    pub(crate) fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// `<target>/mcu-fixtures`, where `<target>` is `CARGO_TARGET_DIR` when set, else `target` under the workspace
    /// root (cargo's default). The path never derives from the test binary, which cargo may place in a per-crate
    /// directory, so every consumer shares one fixture directory.
    pub(crate) fn target_directory() -> PathBuf {
        let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| Self::workspace_root().join("target"));
        target.join("mcu-fixtures")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl McuFixtureLibrary {
        /// How many builds ran for the library `name`.
        fn builds_of(name: &str) -> usize {
            Self::built().lock().expect("no test panicked holding the lock").builds.get(name).copied().unwrap_or(0)
        }
    }

    #[test]
    fn path_builds_each_library_once() {
        let first = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
        assert!(first.is_file(), "{} is a file", first.display());
        let built_at = std::fs::metadata(&first).and_then(|metadata| metadata.modified()).expect("the file has a modification time");
        let builds = McuFixtureLibrary::builds_of(McuFixtureLibrary::GOOD);
        let second = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
        assert_eq!(second, first, "a second request returns the same file");
        assert_eq!(McuFixtureLibrary::builds_of(McuFixtureLibrary::GOOD), builds, "a second request does not rebuild");
        let modified = std::fs::metadata(&second).and_then(|metadata| metadata.modified()).expect("the file has a modification time");
        assert_eq!(modified, built_at, "the file was not written again");
    }

    #[test]
    fn every_library_builds() {
        for name in [McuFixtureLibrary::GOOD, McuFixtureLibrary::DEVICES, McuFixtureLibrary::NO_ENTRY, McuFixtureLibrary::STALE_REVISION, McuFixtureLibrary::SMALL_SIZE, McuFixtureLibrary::NEWER_MINOR] {
            assert!(McuFixtureLibrary::path(name).is_file(), "{name} builds to a file");
        }
    }

    #[test]
    fn every_firmware_library_builds() {
        for name in McuFixtureLibrary::FIRMWARES {
            assert!(McuFixtureLibrary::path(name).is_file(), "{name} builds to a file");
        }
        let abort = McuFixtureLibrary::path(McuFixtureLibrary::ABORT);
        assert_ne!(abort.parent(), McuFixtureLibrary::path(McuFixtureLibrary::BLINK).parent(), "mcu_abort has a target directory of its own");
    }
}
