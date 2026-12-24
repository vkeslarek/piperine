//! The device's end of the link to a firmware in a process of its own: `piperine-mcu runner <library>`, which loads the
//! library and runs the firmware's thread, its messages over a pair of sockets.
//!
//! The runner is the program `PIPERINE_MCU_RUNNER` names, else one beside the running program, else one on `PATH`. The
//! child is killed by its own process id at the watchdog and at the drop, and waited for: no process of the firmware
//! outlives its instance. Off Unix the param `isolated` is refused by name.

use std::path::Path;
use std::time::Duration;

use crate::link::{LinkFault, Resume, Yield};

/// The link to one firmware in a process of its own.
pub struct IsolatedLink;

impl IsolatedLink {
    /// Starts the runner on `library` for the instance `instance`; the firmware runs at the first `resume` and never
    /// before. A runner that is not found, or does not start, is the error, naming the places looked in.
    pub fn spawn(_library: &Path, _instance: &str, _watchdog: Duration) -> std::io::Result<IsolatedLink> {
        panic!("not built yet (mcu-toolkit T19): a firmware in a process of its own")
    }

    /// Lets the firmware run from `resume` to its next yield, as `FirmwareLink::resume` does.
    pub fn resume(&mut self, _resume: Resume) -> Result<Yield, LinkFault> {
        panic!("not built yet (mcu-toolkit T19): the resume of a firmware in a process of its own")
    }
}
