//! The interrupts of the simulated chip: the handler of each source, which sources are enabled, and those that wait to be
//! served.
//!
//! A peripheral raises a source on its bus; the clock marks it pending here and serves it at the end of the present call,
//! or inside the wait at the instant of the cause. Handlers run on the firmware's thread, one after another in the order
//! of their causes: a handler does not interrupt a handler, and none runs inside a critical section. An enabled edge of
//! a pin watches the pin.

use std::rc::Rc;

use piperine_embedded::chip::ProvidesInterrupts;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};

use crate::clock::FirmwareClock;
use crate::peripheral::PadMask;
use crate::simulated::Simulated;
use crate::tick::Tick;

/// What serves an interrupt.
#[derive(Clone)]
pub enum InterruptHandler {
    /// A plain function, as on a chip.
    Function(fn(InterruptSource)),
    /// A closure of the firmware's thread, which only the simulator takes.
    Closure(Rc<dyn Fn(InterruptSource)>),
}

/// The handlers and the pending interrupts of one firmware, held by its clock.
#[derive(Default)]
pub struct InterruptDispatch;

impl InterruptDispatch {
    /// Sets the handler of `source`, in place of the one before.
    pub fn set(&mut self, _source: InterruptSource, _handler: InterruptHandler) {
        panic!("not built yet (mcu-toolkit T49): the handler of an interrupt")
    }

    /// Enables or disables `source`; disabling it drops what of it is pending.
    pub fn enable(&mut self, _source: InterruptSource, _enabled: bool) {
        panic!("not built yet (mcu-toolkit T49): the enabling of an interrupt")
    }

    /// Marks `source` pending at the instant `at` of its cause, if it is enabled.
    pub fn pend(&mut self, _source: InterruptSource, _at: Tick) {
        panic!("not built yet (mcu-toolkit T49): a pending interrupt")
    }

    /// Takes the next interrupt to serve, the earliest cause first, and marks its handler running; `None` when none is
    /// pending, a handler runs or a critical section holds.
    pub fn begin(&mut self) -> Option<(InterruptSource, InterruptHandler)> {
        panic!("not built yet (mcu-toolkit T49): the delivery of an interrupt")
    }

    /// The handler `begin` gave has returned.
    pub fn end(&mut self) {
        panic!("not built yet (mcu-toolkit T49): the end of a handler")
    }

    /// The source whose handler runs, for the message of a watchdog.
    pub fn running(&self) -> Option<InterruptSource> {
        panic!("not built yet (mcu-toolkit T49): the handler that runs")
    }

    /// Enters a critical section; sections nest.
    pub fn mask(&mut self) {
        panic!("not built yet (mcu-toolkit T50): the start of a critical section")
    }

    /// Leaves a critical section; true when it was the outermost, after which the clock delivers.
    pub fn unmask(&mut self) -> bool {
        panic!("not built yet (mcu-toolkit T50): the end of a critical section")
    }

    /// The pads of the enabled edges, which the clock watches.
    pub fn watched(&self) -> PadMask {
        panic!("not built yet (mcu-toolkit T49): the pads of the enabled edges")
    }
}

/// The table of handlers as a firmware sees it.
pub struct SimulatedInterrupts {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
}

impl SimulatedInterrupts {
    /// The table of the firmware whose clock is `clock`.
    pub(crate) fn over(clock: Rc<FirmwareClock>) -> SimulatedInterrupts {
        SimulatedInterrupts { clock }
    }

    /// Sets a closure as the handler of `source`: what a chip cannot take, for a firmware of the simulator alone.
    pub fn on_closure(&mut self, source: InterruptSource, handler: impl Fn(InterruptSource) + 'static) {
        self.clock.interrupts().borrow_mut().set(source, InterruptHandler::Closure(Rc::new(handler)));
    }
}

impl InterruptTable for SimulatedInterrupts {
    /// Sets the function as the handler of `source`.
    fn on(&mut self, source: InterruptSource, handler: fn(InterruptSource)) {
        self.clock.interrupts().borrow_mut().set(source, InterruptHandler::Function(handler));
    }

    /// Enables `source`.
    fn enable(&mut self, source: InterruptSource) {
        self.clock.interrupts().borrow_mut().enable(source, true);
    }

    /// Disables `source`.
    fn disable(&mut self, source: InterruptSource) {
        self.clock.interrupts().borrow_mut().enable(source, false);
    }
}

impl ProvidesInterrupts for Simulated {
    type Interrupts = SimulatedInterrupts;

    /// The table of this firmware.
    fn interrupts(&mut self) -> &mut SimulatedInterrupts {
        &mut self.interrupts
    }
}
