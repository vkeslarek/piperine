//! The firmware clock: the firmware time, the outputs kept until the next yield, and the one wait.
//!
//! One `FirmwareClock` lives on each firmware thread, shared by `Simulated`, every driver and every peripheral's handle
//! through an `Rc` (they never leave the thread). Its rules:
//!
//! - a call of a kind acts at the firmware time and then costs what the chip's `CostTable` gives, at least one tick;
//! - an output is a `Commit` at its instant, kept: it never stops the firmware;
//! - `FirmwareClock::block_until` is the only method that yields. Each turn runs the peripherals due, delivers the
//!   interrupts pending, returns if its condition holds, and else yields with the first instant anyone needs and the
//!   pads anyone watches;
//! - past the horizon of the last resume a call waits too; the horizon is the firmware time while a pad is watched.
//!
//! A driver changes its peripheral through the handle `FirmwareClock::attach` gave it, lets the borrow go, and calls
//! `FirmwareClock::touch`: the clock borrows each peripheral while it runs it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::task::Waker;

use piperine_embedded::configuration::Duration;
use piperine_embedded::interrupt::InterruptSource;

use crate::interrupts::InterruptDispatch;
use crate::link::{FirmwarePort, Resume};
use crate::peripheral::{BusOutputs, PadMask, Peripheral, PeripheralBus};
use crate::tick::{CallKind, FirmwareTiming, Tick, TimeUnit};

thread_local! {
    /// The clock of the firmware this thread runs, for the exports that are given no handle.
    static CURRENT: RefCell<Weak<FirmwareClock>> = const { RefCell::new(Weak::new()) };
}

/// What the clock knows between two calls.
struct ClockState {
    /// The firmware time.
    now: Tick,
    /// The inputs of the last resume, and its horizon.
    inputs: Resume,
    /// The outputs since the last yield.
    outputs: BusOutputs,
}

/// The time and the outputs of one firmware, its peripherals, and its way to the device.
pub struct FirmwareClock {
    /// The thread's end of the link.
    port: Rc<FirmwarePort>,
    /// The costs, the lookahead and the resolution.
    timing: FirmwareTiming,
    /// The time, the inputs and the outputs.
    state: RefCell<ClockState>,
    /// The peripherals, in the order they were attached.
    peripherals: RefCell<Vec<Rc<RefCell<dyn Peripheral>>>>,
    /// The handlers and what waits for them.
    interrupts: RefCell<InterruptDispatch>,
}

impl FirmwareClock {
    /// The clock of a firmware that starts at the instant of its first resume; it is the clock of this thread from now on.
    pub fn start(port: Rc<FirmwarePort>, timing: FirmwareTiming, first: Resume) -> Rc<FirmwareClock> {
        port.set_now(first.now);
        let state = ClockState { now: first.now, inputs: first, outputs: BusOutputs::default() };
        let clock = Rc::new(FirmwareClock {
            port,
            timing,
            state: RefCell::new(state),
            peripherals: RefCell::new(Vec::new()),
            interrupts: RefCell::new(InterruptDispatch::default()),
        });
        CURRENT.with(|current| current.replace(Rc::downgrade(&clock)));
        clock
    }

    /// The clock of the firmware this thread runs; `None` on any other thread.
    pub fn current() -> Option<Rc<FirmwareClock>> {
        CURRENT.with(|current| current.borrow().upgrade())
    }

    /// The firmware time.
    pub fn now(&self) -> Tick {
        self.state.borrow().now
    }

    /// The costs, the lookahead and the resolution.
    pub fn timing(&self) -> &FirmwareTiming {
        &self.timing
    }

    /// The ticks of `span`, rounded up. A span past the range of ticks is a panic of the firmware naming it.
    pub fn ticks(&self, span: Duration) -> Tick {
        match self.timing.resolution.units_up(span.nanoseconds, TimeUnit::Nanosecond) {
            Some(ticks) => ticks,
            None => panic!("{} ns is more than {} ticks", span.nanoseconds, u64::MAX),
        }
    }

    /// Whether the firmware runs on without the device, which has stopped it: a destructor's call then neither blocks nor
    /// writes.
    pub fn is_released(&self) -> bool {
        self.port.is_released()
    }

    /// The handlers of the firmware and the interrupts that wait for them.
    pub fn interrupts(&self) -> &RefCell<InterruptDispatch> {
        &self.interrupts
    }

    /// Adds `peripheral` to the kernel, after those already there, and gives the handle its driver keeps.
    pub fn attach<P: Peripheral + 'static>(&self, peripheral: P) -> Rc<RefCell<P>> {
        let handle = Rc::new(RefCell::new(peripheral));
        self.peripherals.borrow_mut().push(handle.clone());
        handle
    }

    /// Reads or writes the pads at the firmware time, with no peripheral and at no cost: what a plain pin and a DAC need. A
    /// level read this way is the one of the last resume; a driver waits for the instant before it reads one.
    pub fn on_bus<R>(&self, act: impl FnOnce(&mut PeripheralBus<'_>) -> R) -> R {
        let mut state = self.state.borrow_mut();
        let ClockState { now, inputs, outputs } = &mut *state;
        act(&mut PeripheralBus::new(*now, inputs.horizon.max(*now), inputs, outputs))
    }

    /// A call of `kind`: gives the instant it acts at, then takes the kind's cost, runs what is due and delivers what is
    /// pending. Past the horizon it waits.
    pub fn call(&self, _kind: CallKind) -> Tick {
        panic!("not built yet (mcu-toolkit T11): a call of the firmware")
    }

    /// Blocks until `done` holds or `deadline` comes, waiting also for the crossings of `pads`. `done` is asked before
    /// anything else and again at each instant the clock stops at, with that instant; the firmware time after the call is
    /// the instant that ended it.
    ///
    /// The clock stops at, and so yields to the solver for: every instant a peripheral asks for, a crossing of a watched
    /// pad, the end of a conversion someone waits for, the horizon, and a `deadline` that is the firmware time itself. To a
    /// `deadline` ahead, with none of these before it, it goes without a yield. So a level of this microstep is read by a
    /// `deadline` of now and a `done` that says no the first time.
    pub fn block_until(&self, _deadline: Option<Tick>, _pads: PadMask, _done: &mut dyn FnMut(Tick) -> bool) {
        panic!("not built yet (mcu-toolkit T11): the wait of the firmware")
    }

    /// Runs the peripherals at the firmware time, after a driver changed one.
    pub fn touch(&self) {
        panic!("not built yet (mcu-toolkit T11): the peripherals at a change of one")
    }

    /// Wakes `waker` when `source` is next raised, enabled or not. A second waker for one source replaces the first when it
    /// would wake the same task, and is kept beside it when not.
    pub fn wake_on(&self, _source: InterruptSource, _waker: Waker) {
        panic!("not built yet (mcu-toolkit T11): a task that waits for an interrupt")
    }

    /// Wakes `waker` at the instant `at`, or at once when it is past.
    pub fn wake_at(&self, _at: Tick, _waker: Waker) {
        panic!("not built yet (mcu-toolkit T11): a task that waits for an instant")
    }
}
