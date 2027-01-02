//! `Sketch`: a firmware for the simulator alone, written as a `setup` and a loop over `Simulated` itself.

use piperine_embedded::description::ChipDescription;

use crate::firmware::SimulatedFirmware;
use crate::simulated::Simulated;
use crate::tick::CallKind;

/// A firmware as a `setup`, run once, and a loop, run until the analysis ends. A pass of the loop costs a call of the kind
/// loop pass.
///
/// A sketch is not `Send`: its handles share the thread's clock, and the value never leaves the firmware thread.
pub trait Sketch: Sized + 'static {
    /// The chip; the generic one at its full width unless given.
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    /// Takes the pins and peripherals the program uses and returns its state.
    fn setup(chip: &mut Simulated) -> Self;

    /// One pass of the main loop.
    fn loop_once(&mut self, chip: &mut Simulated);
}

impl<Program: Sketch> SimulatedFirmware for Program {
    const DESCRIPTION: &'static ChipDescription = <Program as Sketch>::DESCRIPTION;

    /// `setup`, then the loop, its cost before each pass.
    fn run(mut chip: Simulated) -> ! {
        let mut sketch = Program::setup(&mut chip);
        loop {
            chip.clock().call(CallKind::LoopPass);
            sketch.loop_once(&mut chip);
        }
    }
}
