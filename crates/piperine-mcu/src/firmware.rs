//! The firmware author's trait: a program for the generic MCU, in the `setup`/`loop` style.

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
/// running; the simulator then detaches the thread after the watchdog and says so in the log.
pub trait Firmware: Sized + 'static {
    /// Takes the pins and channels the program uses and returns its state.
    fn setup(mcu: &mut Mcu) -> Self;

    /// One pass of the main loop.
    fn loop_once(&mut self, mcu: &mut Mcu);
}
