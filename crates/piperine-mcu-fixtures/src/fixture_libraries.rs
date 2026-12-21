//! The `Library` each example of the package exports from `piperine_abi_1`: the device of `McuIo`'s shape alone; every
//! device type (that one and each mismatch); and that device in a library whose build names another revision of
//! `piperine-abi` (D7); that device in a library whose `size` is under the `Library` a loader reads, and in one whose
//! `minor` is newer than this crate's (ABI §11.3). The library with no `piperine_abi_1` exports none of these.

use std::sync::OnceLock;

use piperine_abi::raw::{MINOR, REVISION, RawDeviceType, RawLibrary};

use crate::cosim_device::CosimDevice;
use crate::mcu_io_shape::McuIoDifference;

/// The libraries the examples export, each built once per process.
pub struct FixtureLibraries;

impl FixtureLibraries {
    /// The library of the device of `McuIo`'s shape alone, named `mcu_io`, built against this revision.
    pub fn good() -> &'static RawLibrary {
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| RawLibrary::revised("cosim_good", Self::good_device_types()))
    }

    /// The library of every device type: the device of `McuIo`'s shape and each mismatch device, in the order of
    /// `McuIoDifference::ALL`.
    pub fn every_device() -> &'static RawLibrary {
        static DEVICE_TYPES: OnceLock<Vec<RawDeviceType>> = OnceLock::new();
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| {
            let device_types = DEVICE_TYPES.get_or_init(|| McuIoDifference::ALL.iter().map(|difference| CosimDevice::device_type(*difference)).collect());
            RawLibrary::revised("cosim_devices", device_types)
        })
    }

    /// The library of the device of `McuIo`'s shape whose build names the revision after this one.
    pub fn stale_revision() -> &'static RawLibrary {
        static BUILD: OnceLock<String> = OnceLock::new();
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| {
            let build = BUILD.get_or_init(|| Self::stale_build());
            RawLibrary::of("cosim_stale_revision", build, Self::good_device_types())
        })
    }

    /// The library of the device of `McuIo`'s shape whose `size` is 8 bytes, under every field a loader reads.
    pub fn small_size() -> &'static RawLibrary {
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| RawLibrary { size: Self::SMALL_SIZE, ..*Self::good() })
    }

    /// The library of the device of `McuIo`'s shape whose `minor` is the one after this crate's.
    pub fn newer_minor() -> &'static RawLibrary {
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| RawLibrary { minor: MINOR + 1, ..*Self::good() })
    }

    /// The `size` of the library of `small_size`.
    pub const SMALL_SIZE: u32 = 8;

    /// The build string of the stale library: `piperine-abi r<REVISION + 1>`.
    pub fn stale_build() -> String {
        format!("{}{}", RawLibrary::REVISION_PREFIX, REVISION + 1)
    }

    /// The one device type of `McuIo`'s shape, built once.
    fn good_device_types() -> &'static [RawDeviceType] {
        static DEVICE_TYPES: OnceLock<[RawDeviceType; 1]> = OnceLock::new();
        DEVICE_TYPES.get_or_init(|| [CosimDevice::device_type(McuIoDifference::None)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_abi::raw::REVISION_BUILD;

    #[test]
    fn each_library_holds_its_device_types_and_build() {
        let good = FixtureLibraries::good();
        let names: Vec<&str> = good.device_types.iter().map(|device_type| device_type.name().as_str()).collect();
        assert_eq!(names, ["mcu_io"], "the good library holds the device of McuIo's shape alone");
        assert_eq!(good.build.as_str(), REVISION_BUILD, "the good library names this revision");

        let every = FixtureLibraries::every_device();
        let names: Vec<&str> = every.device_types.iter().map(|device_type| device_type.name().as_str()).collect();
        let expected: Vec<&str> = McuIoDifference::ALL.iter().map(|difference| difference.device_name()).collect();
        assert_eq!(names, expected, "every device type, in the order of McuIoDifference::ALL");
        let mut distinct = names.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), names.len(), "no two device types share a name");

        assert_eq!(FixtureLibraries::small_size().size, FixtureLibraries::SMALL_SIZE, "the small library's size is under a Library");
        assert_eq!(FixtureLibraries::newer_minor().minor, MINOR + 1, "the newer library's minor is the next one");
        let stale = FixtureLibraries::stale_revision();
        assert_eq!(RawLibrary::build_revision(stale.build.as_str()), Some(REVISION + 1), "the stale library names the revision after this one");
    }
}
