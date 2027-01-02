//! The cosim device libraries the loader, descriptor-check and records tests open as files (design §8). A dev-only
//! crate: no product crate depends on it, and the test crates take it as a dev-dependency for `McuFixtureLibrary`
//! alone. A `cdylib` cannot be a Rust dependency of a test, so each library is one `[[example]]` of this package built
//! as a `cdylib`, and `McuFixtureLibrary::path` builds it once per test process in its own target directory.
//!
//! - `mcu_io_shape`: the hand-written shape of `McuIo`'s interface and `McuIoDifference`, the one way each mismatch
//!   device differs from it (one per `E0373` cause).
//! - `cosim_device`: `CosimDevice`, the one factory type of every device, whose reaction commits one serial record.
//! - `doubled_level`: `DoubledLevel`, the device with real ports, whose reaction may be called once only.
//! - `fixture_libraries`: `FixtureLibraries`, the `Library` each example exports.
//! - `fixture_library`: `McuFixtureLibrary`, the path of a built library.
//! - `runner_program`: `McuRunnerProgram`, the program an isolated firmware runs in, placed beside the running test.
//! - `firmwares`: the test firmwares for the generic chip `FixtureChip` (`Blink`, `InputReport`, `PwmSweep`, `SerialHello`,
//!   `FlexToggle`, `DacRamp`, `PanicAtPass`, `Spinner`), each exported by an example `mcu_<name>`.
//! - `heartbeat`: `Heartbeat`, a firmware generic over the `embedded-hal` traits, run against a mock in its tests.
//! - `trait_table`: `TraitTable`, the one list of the traits a driver may ask for, each with the handle that has it.
//! - `bench_designs`: `BenchDesigns`, the MSL sources of the end-to-end designs over a firmware library.
//!
//! Data path: `McuIoShape` (one difference) → `CosimDevice` (its factory) → `FixtureLibraries` (the exported library)
//! → an example's `piperine_abi_1` → `McuFixtureLibrary::path` (the built file a test opens). A test firmware (one of
//! `firmwares`, or `Heartbeat`) → `Simulated::export` → an example's `piperine_abi_1` → `McuFixtureLibrary::path`.

#![deny(missing_docs)]

pub mod bench_designs;
pub mod cosim_device;
pub mod doubled_level;
pub mod fixture_libraries;
pub mod firmwares;
pub mod fixture_library;
pub mod heartbeat;
pub mod mcu_io_shape;
pub mod runner_program;
pub mod trait_table;
