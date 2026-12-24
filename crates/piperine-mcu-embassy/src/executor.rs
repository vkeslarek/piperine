//! Embassy's executor on the firmware's thread.

use embassy_executor::Spawner;

/// The executor of the firmware on this thread.
pub struct Executor;

impl Executor {
    /// Gives the spawner to `initialise`, then runs the tasks for ever. It is called from a firmware, once.
    pub fn run(_initialise: impl FnOnce(Spawner)) -> ! {
        panic!("not built yet (mcu-toolkit T54): the tasks of Embassy")
    }
}

/// What the raw executor calls when a task is ready.
#[unsafe(export_name = "__pender")]
fn pender(_context: *mut ()) {
    panic!("not built yet (mcu-toolkit T54): the pender of Embassy")
}
