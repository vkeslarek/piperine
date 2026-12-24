//! `piperine-mcu runner`: the child of an isolated firmware.

use std::path::Path;

/// The process that loads a firmware's library and runs its thread, one message of the link after another.
pub struct FirmwareRunner;

impl FirmwareRunner {
    /// Runs the firmware of `library` until its link stops it.
    pub fn run(_library: &Path) -> Result<(), String> {
        panic!("not built yet (mcu-toolkit T19): the process of an isolated firmware")
    }
}
