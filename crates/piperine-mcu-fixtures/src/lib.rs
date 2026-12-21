//! The cosim device libraries the loader, descriptor-check and records tests open as files (design §8). A dev-only
//! crate: no product crate depends on it, and the test crates take it as a dev-dependency for `McuFixtureLibrary`
//! alone. A `cdylib` cannot be a Rust dependency of a test, so each library is one `[[example]]` of this package built
//! as a `cdylib`, and `McuFixtureLibrary::path` builds it once per test process in its own target directory.
//!
//! - `mcu_io_shape`: the hand-written shape of `McuIo`'s interface and `McuIoDifference`, the one way each mismatch
//!   device differs from it (one per `E0373` cause).
//! - `cosim_device`: `CosimDevice`, the one factory type of every device, whose reaction commits one serial record.
//! - `fixture_libraries`: `FixtureLibraries`, the `Library` each example exports.
//! - `fixture_library`: `McuFixtureLibrary`, the path of a built library.
//!
//! Data path: `McuIoShape` (one difference) → `CosimDevice` (its factory) → `FixtureLibraries` (the exported library)
//! → an example's `piperine_abi_1` → `McuFixtureLibrary::path` (the built file a test opens).

#![deny(missing_docs)]

pub mod cosim_device;
pub mod fixture_libraries;
pub mod fixture_library;
pub mod mcu_io_shape;
