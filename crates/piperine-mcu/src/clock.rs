//! The firmware clock: the firmware time, the outputs kept until the next yield, and the one wait.
//!
//! One `FirmwareClock` lives on each firmware thread, shared by `Simulated`, every driver and every peripheral's handle
//! through an `Rc` (they never leave the thread). Its rules:
//!
//! - a call of a kind acts at the firmware time and then costs what the chip's `CostTable` gives, at least one tick;
//! - an output is a `Commit` at its instant, kept: it never stops the firmware;
//! - the firmware meets the solver in one place, `FirmwareClock::meet`: it yields with the first instant anyone needs and
//!   the pads anyone watches, then runs the peripherals. `FirmwareClock::block_until` goes from stop to stop until its
//!   condition holds, and serves the interrupts at each;
//! - past the horizon of the last resume a call meets the solver too; the horizon is the firmware time while a pad is
//!   watched or a conversion is waited for, so no crossing is older than the firmware that is told of it;
//! - a pad is watched from a meeting on: a firmware ahead of the solver meets it before the first watch.
//!
//! No wake-up is lost. What a condition asks (a level, a count of crossings, the number of a conversion) stays on the ports
//! after its event, a yield is made in the microstep the inputs were read in, and a change after that microstep fires an
//! event the core answers.
//!
//! A driver changes its peripheral through the handle `FirmwareClock::attach` gave it, lets the borrow go, and calls
//! `FirmwareClock::touch`: the clock borrows each peripheral while it runs it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::task::Waker;
use std::thread;

use piperine_embedded::configuration::Duration;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::interrupt::InterruptSource;

use crate::critical_section::SectionLock;
use crate::interrupts::{InterruptDispatch, InterruptHandler};
use crate::limits::{LimitMarks, LimitRecord};
use crate::link::{Commit, FirmwarePort, PAD_COUNT, RecordStream, Resume, Site, SiteBytes, Wake, Yield};
use crate::peripheral::{Attention, BusOutputs, PadMask, Peripheral, PeripheralBus};
use crate::reset::{ResetCause, ResetRecord};
use crate::tick::{CallKind, FirmwareTiming, Tick, TimeUnit};

thread_local! {
    /// The clock of the firmware this thread runs, for the exports that are given no handle.
    static CURRENT: RefCell<Weak<FirmwareClock>> = const { RefCell::new(Weak::new()) };
}

/// The rounds in which the peripherals must agree at one instant. Each round is a peripheral that answered another one; a
/// count past this is a defect that would never end.
const ROUND_LIMIT: usize = 1_000;

/// What the clock knows between two calls.
struct ClockState {
    /// The firmware time.
    now: Tick,
    /// The instant of the first resume.
    started: Tick,
    /// The inputs of the last resume, and its horizon; `edges` counted from `edge_base`.
    inputs: Resume,
    /// The counts of the crossings at the first resume. A pad may be counted once while the operating point settles.
    edge_base: [u32; PAD_COUNT],
    /// The outputs since the last yield.
    outputs: BusOutputs,
    /// The pads the last yield told the core to watch.
    told: PadMask,
}

/// A peripheral and what it last asked for.
struct AttachedPeripheral {
    /// The peripheral, shared with its driver.
    peripheral: Rc<RefCell<dyn Peripheral>>,
    /// Its attention.
    attention: Attention,
}

/// The tasks that wait: for an interrupt's cause, or for an instant.
#[derive(Default)]
struct WaitingTasks {
    /// Those that wait for a source to be raised.
    raised: Vec<(InterruptSource, Waker)>,
    /// Those that wait for an instant.
    timed: Vec<(Tick, Waker)>,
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
    peripherals: RefCell<Vec<AttachedPeripheral>>,
    /// The handlers and what waits for them.
    interrupts: RefCell<InterruptDispatch>,
    /// The tasks that wait.
    tasks: RefCell<WaitingTasks>,
    /// The marks of the memory the firmware takes; `None` where nobody asked for them.
    limits: RefCell<Option<LimitMarks>>,
}

impl FirmwareClock {
    /// The clock of a firmware that starts at the instant of its first resume; it is the clock of this thread from now on.
    pub fn start(port: Rc<FirmwarePort>, timing: FirmwareTiming, first: Resume) -> Rc<FirmwareClock> {
        port.set_now(first.now);
        let (now, edge_base) = (first.now, first.edges);
        let inputs = Resume { edges: [0; PAD_COUNT], ..first };
        let clock = Rc::new(FirmwareClock {
            port,
            timing,
            state: RefCell::new(ClockState { now, started: now, inputs, edge_base, outputs: BusOutputs::default(), told: PadMask::NONE }),
            peripherals: RefCell::new(Vec::new()),
            interrupts: RefCell::new(InterruptDispatch::default()),
            tasks: RefCell::new(WaitingTasks::default()),
            limits: RefCell::new(None),
        });
        CURRENT.with(|current| current.replace(Rc::downgrade(&clock)));
        clock
    }

    /// The clock of the firmware this thread runs; `None` on any other thread.
    pub fn current() -> Option<Rc<FirmwareClock>> {
        CURRENT.with(|current| current.borrow().upgrade())
    }

    /// Records from now on what the firmware takes of the memory of `description`: what its library takes at once, the marks
    /// of the stack and the heap at each call that raises one.
    pub fn watch_limits(&self, description: &'static ChipDescription) {
        let (marks, records) = LimitMarks::start(description);
        self.limits.replace(Some(marks));
        self.record_limits(records);
    }

    /// Records the marks that rose since the last call.
    fn mark_limits(&self) {
        let risen = self.limits.borrow_mut().as_mut().map(LimitMarks::risen).unwrap_or_default();
        self.record_limits(risen);
    }

    /// Writes `records` at the instant of the last meeting: a memory has no instant of its own, and one ahead of the solver
    /// would make the core run there for nothing else.
    fn record_limits(&self, records: Vec<LimitRecord>) {
        let mut state = self.state.borrow_mut();
        let at = state.inputs.now;
        for record in records {
            let bytes = SiteBytes::Record(record.bytes());
            state.outputs.commits.push(Commit { site: Site::Record(RecordStream::Limits), element: 0, bytes, at });
        }
    }

    /// The firmware time.
    pub fn now(&self) -> Tick {
        self.state.borrow().now
    }

    /// The instant this run of the firmware started at: 0, or that of the last restart.
    pub fn started(&self) -> Tick {
        self.state.borrow().started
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

    /// Adds `peripheral` to the kernel, after those already there, runs it at the firmware time, and gives the handle its
    /// driver keeps.
    pub fn attach<P: Peripheral + 'static>(&self, peripheral: P) -> Rc<RefCell<P>> {
        self.see_crossings();
        let handle = Rc::new(RefCell::new(peripheral));
        self.peripherals.borrow_mut().push(AttachedPeripheral { peripheral: handle.clone(), attention: Attention::IDLE });
        self.touch();
        handle
    }

    /// Reads or writes the pads at the firmware time, with no peripheral and at no cost: what a plain pin and a DAC need. A
    /// level read this way is the one of the last resume; a driver waits for the instant before it reads one.
    pub fn on_bus<R>(&self, act: impl FnOnce(&mut PeripheralBus<'_>) -> R) -> R {
        self.bus_at(self.now(), act)
    }

    /// The pads at the instant `at`: the firmware time, or that of a crossing it has run ahead of.
    fn bus_at<R>(&self, at: Tick, act: impl FnOnce(&mut PeripheralBus<'_>) -> R) -> R {
        let window = self.window();
        let released = self.is_released();
        let mut state = self.state.borrow_mut();
        let ClockState { inputs, outputs, .. } = &mut *state;
        let result = act(&mut PeripheralBus::new(at, window, inputs, outputs));
        // A released firmware runs on alone: what it writes reaches no device.
        if released {
            outputs.commits.clear();
        }
        result
    }

    /// A call of `kind`: gives the instant it acts at, then takes the kind's cost, runs what is due and delivers what is
    /// pending. Past the horizon it meets the solver.
    pub fn call(&self, kind: CallKind) -> Tick {
        self.mark_limits();
        let at = self.now();
        let end = at.after(self.timing.costs.cost(kind));
        while self.now() < end {
            self.advance(Some(end), PadMask::NONE);
        }
        self.deliver();
        at
    }

    /// Blocks until `done` holds or `deadline` comes, waiting also for the crossings of `pads`. `done` is asked at once,
    /// after the interrupts already pending, and again at each instant the clock stops at, with that instant, after the
    /// peripherals, the wakers and the handlers of that instant ran; the firmware time after the call is the instant that
    /// ended it.
    ///
    /// The clock stops at, and yields to the solver for: every instant a peripheral asks for, a crossing of a watched pad,
    /// the end of a conversion someone waits for, and a `deadline` that is the firmware time itself or past the horizon. To
    /// a `deadline` ahead within the horizon, with none of these before it, it goes without a yield, and so it does to the
    /// instant of `wake_at`. So a level of this microstep is read by a `deadline` of now and a `done` that says no the
    /// first time. A `deadline` already past is now.
    ///
    /// A firmware the device has stopped returns at once, whether or not `done` holds.
    pub fn block_until(&self, deadline: Option<Tick>, pads: PadMask, done: &mut dyn FnMut(Tick) -> bool) {
        self.mark_limits();
        self.deliver();
        let now = self.now();
        let deadline = deadline.map(|deadline| deadline.max(now));
        if done(now) {
            return;
        }
        loop {
            self.advance(deadline, pads);
            if self.is_released() {
                return;
            }
            self.deliver();
            let now = self.now();
            if done(now) || deadline.is_some_and(|deadline| now >= deadline) {
                return;
            }
        }
    }

    /// Runs the peripherals at the firmware time, after a driver changed one: again and again, in the order they were
    /// attached, until a whole round changes no attention. Then it wakes the tasks that waited for what was raised and
    /// marks the interrupts pending. It neither yields nor runs a handler, unless a peripheral restarts the firmware.
    pub fn touch(&self) {
        self.touch_at(self.now());
    }

    /// `touch`, with the peripherals run at `instant`: the firmware time, or that of a crossing it has run ahead of.
    fn touch_at(&self, instant: Tick) {
        if self.is_released() {
            return;
        }
        for round in 0.. {
            if !self.run_round(instant) {
                break;
            }
            if round == ROUND_LIMIT {
                return self.fail(format!("the peripherals did not settle at tick {} in {ROUND_LIMIT} rounds", instant.0));
            }
        }
        let (raised, reset, now) = {
            let mut state = self.state.borrow_mut();
            (std::mem::take(&mut state.outputs.raised), state.outputs.reset.take(), state.now)
        };
        if let Some(cause) = reset {
            return self.restart(cause);
        }
        for source in raised {
            self.wake_raised(source);
            self.interrupts.borrow_mut().pend(source, now);
        }
    }

    /// Runs the handlers of the pending interrupts at the firmware time, at no cost of its own, one after another; none
    /// inside a handler or a critical section, nor while the firmware unwinds. No borrow of the clock is held while one
    /// runs.
    pub fn deliver(&self) {
        while !self.is_released() && !thread::panicking() {
            let next = self.interrupts.borrow_mut().begin();
            let Some((source, handler)) = next else { return };
            self.port.set_interrupt(Some(source));
            let _served = ServedInterrupt { clock: self };
            match handler {
                InterruptHandler::Function(function) => function(source),
                InterruptHandler::Closure(closure) => closure(source),
            }
        }
    }

    /// Wakes `waker` when `source` is next raised, enabled or not. A second waker for one source replaces the first when it
    /// would wake the same task, and is kept beside it when not.
    pub fn wake_on(&self, source: InterruptSource, waker: Waker) {
        let mut tasks = self.tasks.borrow_mut();
        if !tasks.raised.iter().any(|(held, other)| *held == source && other.will_wake(&waker)) {
            tasks.raised.push((source, waker));
        }
    }

    /// Wakes `waker` at the instant `at`, or at once when it is past.
    pub fn wake_at(&self, at: Tick, waker: Waker) {
        if at <= self.now() {
            return waker.wake();
        }
        let mut tasks = self.tasks.borrow_mut();
        if !tasks.timed.iter().any(|(held, other)| *held == at && other.will_wake(&waker)) {
            tasks.timed.push((at, waker));
        }
    }

    /// What everyone waits for: the peripherals, and the enabled edges of the interrupts.
    fn attention(&self) -> Attention {
        let watched = Attention::pads(self.interrupts.borrow().watched());
        self.peripherals.borrow().iter().fold(watched, |all, attached| all.union(attached.attention))
    }

    /// The latest instant an output may be written for: the horizon of the last resume, or the firmware time while a pad is
    /// watched.
    fn window(&self) -> Tick {
        let watched = !self.attention().pads.is_empty();
        let state = self.state.borrow();
        if watched { state.now } else { state.inputs.horizon.max(state.now) }
    }

    /// Runs each peripheral once at `instant`; whether one of them now asks for something else. One run for a crossing
    /// the firmware has passed may neither ask for an instant nor write an output that the firmware has passed too.
    fn run_round(&self, instant: Tick) -> bool {
        let count = self.peripherals.borrow().len();
        let mut changed = false;
        for index in 0..count {
            let peripheral = Rc::clone(&self.peripherals.borrow()[index].peripheral);
            let written = self.state.borrow().outputs.commits.len();
            let attention = self.bus_at(instant, |bus| peripheral.borrow_mut().advance(bus));
            let now = self.now();
            if let Some(at) = attention.at.filter(|at| *at <= now) {
                self.fail(if instant < now {
                    format!(
                        "the peripheral {index} ran for a crossing at tick {} and asked to run at tick {}, which is not after the firmware's tick {}",
                        instant.0, at.0, now.0
                    )
                } else {
                    format!("the peripheral {index} asked at tick {} to run at tick {}, which is not after it", now.0, at.0)
                });
                return false;
            }
            let early = self.state.borrow().outputs.commits.iter().skip(written).map(|commit| commit.at).find(|at| instant < now && *at < now);
            if let Some(at) = early {
                self.fail(format!(
                    "the peripheral {index} ran for a crossing at tick {} and wrote an output for tick {}, before the firmware's tick {}",
                    instant.0, at.0, now.0
                ));
                return false;
            }
            let held = &mut self.peripherals.borrow_mut()[index].attention;
            changed |= *held != attention;
            *held = attention;
        }
        changed
    }

    /// Goes to the next stop: the first of `target`, the instants the peripherals ask for and those of the waiting tasks.
    /// It meets the solver there when a peripheral asked for the instant, when it is now or past the horizon, when a
    /// conversion may end the wait before it, and while a pad (of `pads` too) is watched and the stop is further from the
    /// last meeting than the watchers' latency.
    fn advance(&self, target: Option<Tick>, pads: PadMask) {
        if self.is_released() {
            return self.pass_to(target);
        }
        let attention = self.attention();
        let waited = !pads.is_empty();
        let pads = attention.pads.union(pads);
        let timed = self.tasks.borrow().timed.iter().map(|(at, _)| *at).min();
        let (now, met, horizon, told) = {
            let state = self.state.borrow();
            (state.now, state.inputs.now, state.inputs.horizon, state.told)
        };
        // A driver that waits for a pad, a conversion that is waited for and a pad the core does not watch yet have no
        // latency.
        let in_step = waited || attention.conversions || !pads.without(told).is_empty();
        let reach = if pads.is_empty() { horizon } else { met.after(if in_step { Tick::ZERO } else { attention.latency }).min(horizon) };
        if !pads.is_empty() && now > reach {
            // Watched from here, a pad not watched until now would tell of crossings older than the firmware.
            return self.meet(Wake { at: Some(now), pads: pads.intersection(told), conversions: false });
        }
        let stop = [target, attention.at, timed].into_iter().flatten().min();
        match stop {
            Some(at) if !attention.conversions && attention.at != Some(at) && at > now && at <= reach => self.pass_to(Some(at)),
            at => self.meet(Wake { at, pads, conversions: attention.conversions }),
        }
    }

    /// Meets the solver before a driver changes what runs on the watched pads, when the firmware is ahead of it: a
    /// crossing it has passed comes first.
    pub(crate) fn see_crossings(&self) {
        if self.is_released() {
            return;
        }
        let pads = self.attention().pads;
        let (now, met, told) = {
            let state = self.state.borrow();
            (state.now, state.inputs.now, state.told)
        };
        if !pads.is_empty() && met < now {
            self.meet(Wake { at: Some(now), pads: pads.intersection(told), conversions: false });
        }
    }

    /// Takes the firmware time to `target`, if any, with no meeting, and wakes the tasks that waited for an instant up to it.
    fn pass_to(&self, target: Option<Tick>) {
        let now = {
            let mut state = self.state.borrow_mut();
            state.now = target.unwrap_or(state.now).max(state.now);
            state.now
        };
        // The time the device reports of a released firmware stays that of its last call.
        if !self.is_released() {
            self.port.set_now(now);
            self.wake_timed(now);
        }
    }

    /// Waits for the circuit to reach the firmware time, with no cost: on return the inputs are those of this instant. A
    /// handler served in the meantime may take the firmware time further, and then the circuit is waited for again.
    pub(crate) fn catch_up(&self) {
        loop {
            let instant = self.now();
            let mut met = false;
            self.block_until(Some(instant), PadMask::NONE, &mut |_| std::mem::replace(&mut met, true));
            if self.now() == instant {
                return;
            }
        }
    }

    /// The one place the firmware's thread yields: hands `answer` to the device and blocks, the lock of the critical sections
    /// lent, until it is resumed; `None` when the port is released.
    fn hand_over(&self, answer: Yield) -> Option<Resume> {
        self.state.borrow_mut().told = answer.wake.pads;
        SectionLock::lent(|| self.port.yield_until_resumed(answer))
    }

    /// The meeting with the solver: hands the outputs and `wake` to the device, blocks until it resumes the firmware, then
    /// runs the peripherals at that instant. A resume before the firmware time runs the peripherals with its own instant
    /// when a watched pad crossed (the firmware was ahead by less than their latency), and nothing else is told of it: the
    /// firmware waits on to its own time. A resume after the instant waited for is a panic of the firmware naming both.
    fn meet(&self, wake: Wake) {
        let now = self.now();
        let mut wake = wake;
        loop {
            let commits = std::mem::take(&mut self.state.borrow_mut().outputs.commits);
            let Some(resume) = self.hand_over(Yield { commits, wake }) else {
                return self.pass_to(wake.at);
            };
            let instant = resume.now;
            if let Some(at) = wake.at.filter(|at| *at < instant) {
                self.fail(format!("the firmware waits for tick {} and was resumed at tick {}", at.0, instant.0));
                return self.pass_to(wake.at);
            }
            let crossed = resume.cause.edge;
            self.take_inputs(resume);
            if instant >= now {
                break self.pass_to(Some(instant));
            }
            if crossed {
                self.touch_at(instant);
            }
            wake = Wake { at: Some(now), pads: self.attention().pads, conversions: false };
        }
        self.touch();
    }

    /// Keeps the inputs of `resume`, the crossings counted from the first resume's.
    fn take_inputs(&self, mut resume: Resume) {
        let mut state = self.state.borrow_mut();
        for (count, base) in resume.edges.iter_mut().zip(state.edge_base) {
            *count = count.wrapping_sub(base);
        }
        state.inputs = resume;
    }

    /// Asks the core to start the firmware again: a request on `reset`, which the core reads, and a yield it never answers.
    /// The stop unwinds the firmware from here. A firmware ahead of the solver meets it first, so what it did before the
    /// restart is done.
    fn restart(&self, cause: ResetCause) {
        let now = self.now();
        if self.state.borrow().inputs.now < now {
            self.meet(Wake { at: Some(now), pads: PadMask::NONE, conversions: false });
        }
        let mut commits = std::mem::take(&mut self.state.borrow_mut().outputs.commits);
        commits.push(ResetRecord::request(cause, now));
        let answer = Yield { commits, wake: Wake::default() };
        if self.hand_over(answer).is_some() {
            self.fail(format!("the firmware asked to start again at tick {} and was resumed", now.0));
        }
    }

    /// Wakes the tasks that wait for `source`.
    fn wake_raised(&self, source: InterruptSource) {
        let woken = self.tasks.borrow_mut().take_raised(source);
        woken.into_iter().for_each(Waker::wake);
    }

    /// Wakes the tasks that wait for an instant up to `now`, the earliest first.
    fn wake_timed(&self, now: Tick) {
        let woken = self.tasks.borrow_mut().take_timed(now);
        woken.into_iter().for_each(Waker::wake);
    }

    /// A defect or an answer the firmware cannot go on from: a panic of the firmware with `message`. When the firmware
    /// already unwinds from a panic (a destructor's call), a second panic would abort the process, so the port is released
    /// instead and the message logged; the first panic is the fault.
    fn fail(&self, message: String) {
        if !thread::panicking() {
            panic!("{message}");
        }
        eprintln!("piperine-mcu: {message}, while the firmware unwinds from a panic; the port is released and the panic is the fault");
        self.port.release();
    }
}

impl WaitingTasks {
    /// Takes out the wakers of `source`, in the order they came.
    fn take_raised(&mut self, source: InterruptSource) -> Vec<Waker> {
        let (woken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.raised).into_iter().partition(|(held, _)| *held == source);
        self.raised = kept;
        woken.into_iter().map(|(_, waker)| waker).collect()
    }

    /// Takes out the wakers of the instants up to `now`, in the order of their instants.
    fn take_timed(&mut self, now: Tick) -> Vec<Waker> {
        let (mut woken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.timed).into_iter().partition(|(at, _)| *at <= now);
        self.timed = kept;
        woken.sort_by_key(|(at, _)| *at);
        woken.into_iter().map(|(_, waker)| waker).collect()
    }
}

/// A handler that runs: at its end, or when it unwinds, the next one may begin.
struct ServedInterrupt<'a> {
    /// The firmware's clock.
    clock: &'a FirmwareClock,
}

impl Drop for ServedInterrupt<'_> {
    /// Ends the handler.
    fn drop(&mut self) {
        self.clock.port.set_interrupt(None);
        self.clock.interrupts.borrow_mut().end();
    }
}

#[cfg(test)]
mod tests {
    use super::FirmwareClock;
    use crate::link::{Commit, LinkFault, PAD_COUNT, Site, SiteBytes, Wake, Yield};
    use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
    use crate::reset::{ResetCause, ResetRecord};
    use crate::scripted::ScriptedSolver;
    use crate::simulated::Simulated;
    use crate::tick::{CallKind, FirmwareTiming, Tick, TickLength, TimingParams};
    use piperine_embedded::description::{CostTable, PinId};
    use piperine_embedded::hal::delay::DelayNs;
    use piperine_embedded::interrupt::InterruptSource;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::task::{Wake as WakeTask, Waker};

    /// The calls of a firmware with no driver: each on the clock alone.
    struct PlainCalls;

    impl PlainCalls {
        /// Pad `pin`.
        fn pad(pin: u8) -> PadIndex {
            PadIndex::of(PinId(pin))
        }

        /// A write of `code` to pad `pin`.
        fn write(clock: &FirmwareClock, pin: u8, code: DriveCode) {
            clock.on_bus(|bus| bus.drive(PlainCalls::pad(pin), code, bus.now()));
            clock.call(CallKind::PinWrite);
        }

        /// A read of pad `pin`, at the level of this instant.
        fn read(clock: &FirmwareClock, pin: u8) -> PadLevel {
            let mut met = false;
            clock.block_until(Some(clock.now()), PadMask::NONE, &mut |_| std::mem::replace(&mut met, true));
            let level = clock.on_bus(|bus| bus.level(PlainCalls::pad(pin)));
            clock.call(CallKind::PinRead);
            level
        }
    }

    /// What the tests expect of a yield.
    struct Expected;

    impl Expected {
        /// Pad `pin` driven with `code` at `at`.
        fn drive(pin: u16, code: u8, at: u64) -> Commit {
            Commit { site: Site::Drive, element: pin, bytes: SiteBytes::Byte(code), at: Tick(at) }
        }

        /// The yield of `commits` that waits for `at` alone.
        fn until(commits: Vec<Commit>, at: u64) -> Yield {
            Yield { commits, wake: Wake { at: Some(Tick(at)), pads: PadMask::NONE, conversions: false } }
        }

        /// The set of the pads `pins`.
        fn pads(pins: &[u8]) -> PadMask {
            pins.iter().fold(PadMask::NONE, |set, pin| set.union(PadMask::of(PlainCalls::pad(*pin))))
        }

        /// The yield with no commit that waits for `at` and the crossings of `pins`.
        fn watching(at: u64, pins: &[u8]) -> Yield {
            Yield { commits: Vec::new(), wake: Wake { at: Some(Tick(at)), pads: Expected::pads(pins), conversions: false } }
        }
    }

    /// A peripheral that asks for each of its instants in turn, always watches its pads, and notes when it ran.
    struct Asker {
        /// The instants, increasing.
        instants: Vec<Tick>,
        /// The pads.
        pads: PadMask,
        /// The instants it ran at, each once.
        ran: Arc<Mutex<Vec<u64>>>,
        /// What it raises at each of its instants.
        raises: Option<InterruptSource>,
    }

    impl Asker {
        /// The peripheral of `instants` and `pads`.
        fn of(instants: &[u64], pins: &[u8], ran: &Arc<Mutex<Vec<u64>>>) -> Asker {
            Asker { instants: instants.iter().map(|at| Tick(*at)).collect(), pads: Expected::pads(pins), ran: Arc::clone(ran), raises: None }
        }
    }

    impl Peripheral for Asker {
        /// Notes the instant, raises its source at an instant of its own, and asks for the next.
        fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
            let now = bus.now();
            let mut ran = self.ran.lock().expect("one thread");
            if ran.last() != Some(&now.0) {
                ran.push(now.0);
                if let Some(source) = self.raises.filter(|_| self.instants.contains(&now)) {
                    bus.raise(source);
                }
            }
            Attention { at: self.instants.iter().copied().find(|at| *at > now), pads: self.pads, ..Attention::IDLE }
        }
    }

    /// A task that notes that it was woken.
    struct Flag(AtomicBool);

    impl WakeTask for Flag {
        /// Notes it.
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// A guard that writes pad 0 low and reads pad 1 when dropped, then raises its flag.
    struct LowOnDrop {
        /// The firmware's clock.
        clock: Rc<FirmwareClock>,
        /// Raised once both calls returned.
        done: Arc<AtomicBool>,
    }

    impl LowOnDrop {
        /// The guard over the pads of `chip`.
        fn over(chip: &Simulated, done: &Arc<AtomicBool>) -> LowOnDrop {
            LowOnDrop { clock: Rc::clone(chip.clock()), done: Arc::clone(done) }
        }
    }

    impl Drop for LowOnDrop {
        /// Writes pad 0 low, reads pad 1, then raises the flag.
        fn drop(&mut self) {
            PlainCalls::write(&self.clock, 0, DriveCode::Low);
            PlainCalls::read(&self.clock, 1);
            self.done.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_call_acts_at_its_instant_and_returns_after_call_cost() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            PlainCalls::write(&clock, 0, DriveCode::High);
            PlainCalls::write(&clock, 1, DriveCode::High);
            let code = if PlainCalls::read(&clock, 2) == PadLevel::Unknown { DriveCode::Released } else { DriveCode::Low };
            PlainCalls::write(&clock, 3, code);
            assert_eq!(clock.call(CallKind::Register), Tick(40), "a call acts at its instant");
            PlainCalls::read(&clock, 2);
        });
        // Ten ticks a call: writes at 0 and 10, the read at 20.
        let first = solver.resume(solver.resume_at(0)).expect("the firmware yields");
        assert_eq!(first, Expected::until(vec![Expected::drive(0, 1, 0), Expected::drive(1, 1, 10)], 20));
        // The write at 30 follows the level read; the question is at 40 and the second read at 50.
        let mut resume = solver.resume_at(20);
        resume.levels[2] = 2;
        assert_eq!(solver.resume(resume), Ok(Expected::until(vec![Expected::drive(3, 2, 30)], 50)));
    }

    #[test]
    fn delay_returns_after_its_span_with_no_other_cost() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            PlainCalls::write(&clock, 0, DriveCode::High);
            chip.delay_ns(25);
            PlainCalls::write(&clock, 0, DriveCode::High);
            chip.delay_ns(0);
            PlainCalls::read(&clock, 0);
        });
        // 0 + 10 + 25 = 35, + 10 = 45.
        let first = solver.resume(solver.resume_at(0)).expect("the firmware yields");
        assert_eq!(first, Expected::until(vec![Expected::drive(0, 1, 0), Expected::drive(0, 1, 35)], 45));
    }

    #[test]
    fn each_pass_of_the_loop_costs_loop_cost() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            clock.call(CallKind::LoopPass);
            PlainCalls::write(&clock, 0, DriveCode::High);
            clock.call(CallKind::LoopPass);
            clock.call(CallKind::LoopPass);
            PlainCalls::read(&clock, 0);
        });
        // 3, then 3 + 10 + 3 + 3 = 19.
        let first = solver.resume(solver.resume_at(0)).expect("the firmware yields");
        assert_eq!(first, Expected::until(vec![Expected::drive(0, 1, 3)], 19));
    }

    #[test]
    fn a_firmware_with_no_call_passes_its_horizon_by_loop_costs() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |_chip: &mut Simulated| {});
        // Passes at 3, 6, ..., 99, 102: the first time past the horizon 100 is 102, and past 202 it is 204.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(Vec::new(), 102)));
        assert_eq!(solver.resume(solver.resume_at(102)), Ok(Expected::until(Vec::new(), 204)));
    }

    #[test]
    fn outputs_never_stop_the_firmware_until_it_passes_its_horizon() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            for _ in 0..20 {
                PlainCalls::write(chip.clock(), 4, DriveCode::High);
            }
        });
        // Writes at 0, 10, ..., 100 (eleven), then the time is 110, past the horizon 100.
        let first = solver.resume(solver.resume_at(0));
        assert_eq!(first, Ok(Expected::until((0..=10).map(|k| Expected::drive(4, 1, k * 10)).collect(), 110)));
        // From 110 (horizon 210): nine writes at 110..=190, then passes at 203, 206, 209, 212.
        let second = solver.resume(solver.resume_at(110));
        assert_eq!(second, Ok(Expected::until((11..=19).map(|k| Expected::drive(4, 1, k * 10)).collect(), 212)));
    }

    #[test]
    fn a_resume_after_the_instant_waited_for_panics_the_firmware() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            PlainCalls::read(chip.clock(), 0);
        });
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(Vec::new(), 0)));
        let message = "the firmware waits for tick 0 and was resumed at tick 7".to_string();
        assert_eq!(solver.resume(solver.resume_at(7)), Err(LinkFault::Panicked { message, at: Tick(0) }));
    }

    #[test]
    fn every_wait_yields_the_earliest_instant_and_the_union_of_the_pads() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (firmware_ran, firmware_asked) = (Arc::clone(&ran), Arc::clone(&asked));
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            clock.attach(Asker::of(&[70], &[], &Arc::new(Mutex::new(Vec::new()))));
            clock.attach(Asker::of(&[40], &[5], &firmware_ran));
            clock.block_until(Some(Tick(90)), Expected::pads(&[7]), &mut |now| {
                firmware_asked.lock().expect("one thread").push(now.0);
                false
            });
            clock.call(CallKind::Register);
        });
        // The instants asked for are 40 and 70 and the deadline is 90; the pads are 5, always, and 7, during the wait.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::watching(40, &[5, 7])));
        assert_eq!(solver.resume(solver.resume_at(40)), Ok(Expected::watching(70, &[5, 7])));
        // A crossing at 55, before the instant waited for: every condition is asked again, and the wait goes on.
        assert_eq!(solver.resume(solver.resume_at(55)), Ok(Expected::watching(70, &[5, 7])));
        assert_eq!(solver.resume(solver.resume_at(70)), Ok(Expected::watching(90, &[5, 7])));
        // The deadline ends the wait; the call after it, from 90 to 100, is a meeting too, since pad 5 is still watched.
        assert_eq!(solver.resume(solver.resume_at(90)), Ok(Expected::watching(100, &[5])));
        assert_eq!(*asked.lock().expect("one thread"), [0, 40, 55, 70, 90]);
        assert_eq!(*ran.lock().expect("one thread"), [0, 40, 55, 70, 90]);
    }

    #[test]
    fn a_firmware_ahead_of_the_solver_meets_it_before_it_watches_a_pad() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            PlainCalls::write(&clock, 0, DriveCode::High);
            clock.block_until(Some(Tick(50)), Expected::pads(&[7]), &mut |_| false);
        });
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(vec![Expected::drive(0, 1, 0)], 10)));
        assert_eq!(solver.resume(solver.resume_at(10)), Ok(Expected::watching(50, &[7])));
    }

    /// A peripheral that waits for a crossing of its pad with a latency of 100 ticks, then asks for the end of a frame of
    /// `frame` ticks counted from the instant it saw it.
    struct Framer {
        /// The pad, watched until it crosses.
        pad: PadIndex,
        /// The ticks of the frame.
        frame: Tick,
        /// Whether it also drives pad 0 at the instant it sees the crossing.
        drives: bool,
        /// The end of the frame, once the pad crossed.
        end: Option<Tick>,
        /// The instants it ran at, each once.
        ran: Arc<Mutex<Vec<u64>>>,
    }

    impl Framer {
        /// Runs a firmware that polls every 10 ticks, and changes a peripheral at tick 50, over this peripheral on pad 5;
        /// the crossing of tick 100 is told once the firmware has passed it. Gives the yields.
        fn polled(frame: u64, drives: bool, ran: &Arc<Mutex<Vec<u64>>>) -> Vec<Result<Yield, LinkFault>> {
            let framer = Framer { pad: PlainCalls::pad(5), frame: Tick(frame), drives, end: None, ran: Arc::clone(ran) };
            let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
                let clock = Rc::clone(chip.clock());
                clock.attach(framer);
                for poll in 0..22 {
                    if poll == 5 {
                        clock.see_crossings();
                    }
                    let end = clock.now().after(Tick(10));
                    clock.block_until(Some(end), PadMask::NONE, &mut |now| now >= end);
                }
            });
            let mut crossed = solver.resume_at(100);
            (crossed.cause.wake, crossed.cause.edge, crossed.edges[5]) = (false, true, 1);
            let resumes = [solver.resume_at(0), solver.resume_at(10), solver.resume_at(50), crossed, solver.resume_at(150), solver.resume_at(200)];
            resumes.into_iter().map(|resume| solver.resume(resume)).collect()
        }
    }

    impl Peripheral for Framer {
        /// Notes the instant, starts the frame at the first crossing it sees, and asks for its end.
        fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
            let now = bus.now();
            let mut ran = self.ran.lock().expect("one thread");
            if ran.last() != Some(&now.0) {
                ran.push(now.0);
            }
            if self.end.is_none() && bus.edges(self.pad) > 0 {
                self.end = Some(now.after(self.frame));
                if self.drives {
                    bus.drive(PlainCalls::pad(0), DriveCode::High, now);
                }
            }
            match self.end {
                Some(end) if end > now => Attention::at(end),
                Some(_) => Attention::IDLE,
                None => Attention::pads(PadMask::of(self.pad)).with_latency(Tick(100)),
            }
        }
    }

    #[test]
    fn polls_run_ahead_by_the_latency_and_a_crossing_behind_them_runs_at_its_own_instant() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let yields = Framer::polled(100, false, &ran);
        // The first poll meets, for pad 5 is not watched yet; the next four pass. The change at 50 meets first. Polls pass
        // up to 150, and the one to 160 would go past the meeting of tick 50 by more than 100 ticks. The crossing of tick
        // 100 starts the frame there; the firmware waits on to 150 with the pad no longer watched, then runs to the end of
        // the frame, tick 200.
        let expected = [
            Expected::watching(10, &[5]),
            Expected::watching(50, &[5]),
            Expected::watching(160, &[5]),
            Expected::until(Vec::new(), 150),
            Expected::until(Vec::new(), 200),
        ];
        assert_eq!(yields[..5], expected.map(Ok));
        assert_eq!(*ran.lock().expect("one thread"), [0, 10, 50, 100, 150, 200]);
    }

    #[test]
    fn a_peripheral_that_needs_less_than_its_latency_fails_the_run() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let asked = "the peripheral 0 ran for a crossing at tick 100 and asked to run at tick 140, which is not after the firmware's tick 150";
        let wrote = "the peripheral 0 ran for a crossing at tick 100 and wrote an output for tick 100, before the firmware's tick 150";
        for (frame, drives, message) in [(40, false, asked), (100, true, wrote)] {
            let failed = Framer::polled(frame, drives, &ran).swap_remove(3);
            assert_eq!(failed, Err(LinkFault::Panicked { message: message.to_string(), at: Tick(150) }));
        }
    }

    #[test]
    fn a_peripheral_runs_at_each_of_its_instants_inside_a_call() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let firmware_ran = Arc::clone(&ran);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            clock.attach(Asker::of(&[3, 6, 25], &[], &firmware_ran));
            PlainCalls::write(&clock, 0, DriveCode::High);
            PlainCalls::write(&clock, 0, DriveCode::Low);
            PlainCalls::write(&clock, 0, DriveCode::High);
            PlainCalls::read(&clock, 0);
        });
        // The first call lasts from 0 to 10 and meets the solver at 3 and 6; the third, from 20 to 30, at 25.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(vec![Expected::drive(0, 1, 0)], 3)));
        assert_eq!(solver.resume(solver.resume_at(3)), Ok(Expected::until(Vec::new(), 6)));
        assert_eq!(solver.resume(solver.resume_at(6)), Ok(Expected::until(vec![Expected::drive(0, 0, 10), Expected::drive(0, 1, 20)], 25)));
        assert_eq!(solver.resume(solver.resume_at(25)), Ok(Expected::until(Vec::new(), 30)));
        assert_eq!(*ran.lock().expect("one thread"), [0, 3, 6, 25]);
    }

    #[test]
    fn every_kind_of_call_costs_at_least_one_tick() {
        let resolution = TickLength::new(1e-9).expect("1 ns is a resolution");
        let costs = CostTable { pin_write: 0, pin_read: 1, register: 4, poll: 0, loop_pass: 7 };
        let timing = FirmwareTiming::of(resolution, TimingParams { lookahead: 100e-9, watchdog: 30.0 }, &costs).expect("the timing runs");
        let instants = Arc::new(Mutex::new(Vec::new()));
        let firmware_instants = Arc::clone(&instants);
        let mut solver = ScriptedSolver::run(timing, move |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            let kinds = [CallKind::PinWrite, CallKind::PinRead, CallKind::Register, CallKind::Poll, CallKind::LoopPass, CallKind::Poll];
            firmware_instants.lock().expect("one thread").extend(kinds.map(|kind| clock.call(kind).0));
            loop {
                clock.call(CallKind::Poll);
            }
        });
        // Costs of 0 are one tick: 0 + 1, + 1, + 4, + 1, + 7, + 1 = 15; then a loop of polls passes the horizon 100 at 101.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(Vec::new(), 101)));
        assert_eq!(*instants.lock().expect("one thread"), [0, 1, 2, 6, 7, 14]);
    }

    /// A peripheral that waits for the end of conversion 1 of channel 0.
    struct Converting;

    impl Peripheral for Converting {
        /// Waits until the conversion ended.
        fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
            Attention { conversions: bus.converted(0, 1).is_none(), ..Attention::IDLE }
        }
    }

    #[test]
    fn a_conversion_that_ends_behind_the_firmware_is_seen_at_the_firmware_time() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            PlainCalls::write(&clock, 0, DriveCode::High);
            clock.attach(Converting);
            let mut code = None;
            clock.block_until(None, PadMask::NONE, &mut |_| {
                code = clock.on_bus(|bus| bus.converted(0, 1));
                code.is_some()
            });
            assert_eq!((code, clock.now()), (Some(77), Tick(10)));
            PlainCalls::read(&clock, 0);
        });
        let first = solver.resume(solver.resume_at(0)).expect("the firmware yields");
        assert_eq!(first.wake, Wake { at: None, pads: PadMask::NONE, conversions: true });
        // The code comes at 4 while the firmware is at 10: it waits on to 10, and reads it there.
        let mut early = solver.resume_at(4);
        (early.done[0], early.codes[0]) = (1, 77);
        let mut later = early.clone();
        assert_eq!(solver.resume(early), Ok(Expected::until(Vec::new(), 10)));
        later.now = Tick(10);
        assert_eq!(solver.resume(later), Ok(Expected::until(Vec::new(), 10)), "the read at 10");
    }

    #[test]
    fn the_same_script_gives_the_same_yields_bit_for_bit() {
        let mut runs = Vec::new();
        for _ in 0..3 {
            let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
                let clock = Rc::clone(chip.clock());
                clock.attach(Asker::of(&(1..200).map(|k| k * 37).collect::<Vec<u64>>(), &[5], &Arc::new(Mutex::new(Vec::new()))));
                for round in 0..40_u8 {
                    if PlainCalls::read(&clock, round % 16) == PadLevel::High {
                        clock.on_bus(|bus| {
                            let number = bus.convert(1, bus.now());
                            bus.output(1, number, bus.now());
                        });
                    }
                    chip.delay_ns(u32::from(round) * 7);
                    PlainCalls::write(&clock, 0, if round % 2 == 0 { DriveCode::High } else { DriveCode::Low });
                    clock.call(CallKind::LoopPass);
                }
            });
            let mut exchange = Vec::new();
            let mut now = 0;
            for _ in 0..200 {
                let mut resume = solver.resume_at(now);
                resume.levels = [(now % 2) as u8; PAD_COUNT];
                let answer = solver.resume(resume).expect("the firmware yields");
                now = answer.wake.at.expect("the firmware waits for an instant").0;
                exchange.push(answer);
            }
            runs.push(exchange);
        }
        let converts = |answer: &Yield| answer.commits.iter().any(|commit| commit.site == Site::AdcConvert);
        assert!(runs[0].iter().any(converts), "the script asks for conversions");
        assert_eq!(runs[0], runs[1]);
        assert_eq!(runs[1], runs[2]);
    }

    /// A peripheral that restarts the firmware as soon as it runs.
    struct RestartingAtOnce;

    impl Peripheral for RestartingAtOnce {
        /// Restarts the firmware.
        fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
            bus.reset(ResetCause::Watchdog);
            Attention::IDLE
        }
    }

    #[test]
    fn a_restart_is_asked_at_the_instant_of_the_solver() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            PlainCalls::write(&clock, 0, DriveCode::High);
            clock.attach(RestartingAtOnce);
            PlainCalls::write(&clock, 0, DriveCode::Low);
        });
        // The firmware is at 10 and the solver at 0: what came before is given first, and the request at 10 waits for nothing.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(vec![Expected::drive(0, 1, 0)], 10)));
        let request = Yield { commits: vec![ResetRecord::request(ResetCause::Watchdog, Tick(10))], wake: Wake::default() };
        assert_eq!(solver.resume(solver.resume_at(10)), Ok(request));
        // A core that resumes it all the same is told so.
        let message = "the firmware asked to start again at tick 10 and was resumed".to_string();
        assert_eq!(solver.resume(solver.resume_at(12)), Err(LinkFault::Panicked { message, at: Tick(10) }));
    }

    #[test]
    fn a_waker_is_woken_at_its_instant_and_at_its_cause() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            let flag = Arc::new(Flag(AtomicBool::new(false)));
            clock.wake_at(Tick(25), Waker::from(Arc::clone(&flag)));
            clock.block_until(None, PadMask::NONE, &mut |_| flag.0.swap(false, Ordering::SeqCst));
            assert_eq!(clock.now(), Tick(25));
            clock.wake_at(Tick(25), Waker::from(Arc::clone(&flag)));
            assert!(flag.0.swap(false, Ordering::SeqCst), "an instant that is past wakes at once");
            let mut alarm = Asker::of(&[60, 80], &[], &Arc::new(Mutex::new(Vec::new())));
            alarm.raises = Some(InterruptSource::Alarm);
            clock.attach(alarm);
            clock.wake_on(InterruptSource::Alarm, Waker::from(Arc::clone(&flag)));
            clock.block_until(None, PadMask::NONE, &mut |_| flag.0.swap(false, Ordering::SeqCst));
            assert_eq!(clock.now(), Tick(60));
            clock.block_until(Some(Tick(90)), PadMask::NONE, &mut |_| flag.0.load(Ordering::SeqCst));
            assert_eq!(clock.now(), Tick(90), "a waker is woken once");
            PlainCalls::read(&clock, 0);
        });
        // To 25 the firmware goes alone; the alarm at 60 and its second instant at 80 are the peripheral's.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(Vec::new(), 60)));
        assert_eq!(solver.resume(solver.resume_at(60)), Ok(Expected::until(Vec::new(), 80)));
        assert_eq!(solver.resume(solver.resume_at(80)), Ok(Expected::until(Vec::new(), 90)));
    }

    #[test]
    fn an_idle_wait_yields_nothing_to_wait_for() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            chip.clock().block_until(None, PadMask::NONE, &mut |_| false);
        });
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Yield { commits: Vec::new(), wake: Wake::default() }));
    }

    #[test]
    fn the_crossings_are_counted_from_the_first_resume() {
        let counts = Arc::new(Mutex::new(Vec::new()));
        let firmware_counts = Arc::clone(&counts);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            for _ in 0..2 {
                let count = clock.on_bus(|bus| [bus.edges(PlainCalls::pad(3)), bus.edges(PlainCalls::pad(4))]);
                firmware_counts.lock().expect("one thread").push(count);
                PlainCalls::read(&clock, 0);
                PlainCalls::read(&clock, 0);
            }
        });
        // Pad 3 was counted once while the operating point settled, pad 4 wraps past the end of its count.
        let mut resume = solver.resume_at(0);
        (resume.edges[3], resume.edges[4]) = (1, u32::MAX);
        solver.resume(resume).expect("the firmware yields");
        for now in [0, 10] {
            let mut resume = solver.resume_at(now);
            (resume.edges[3], resume.edges[4]) = (3, 1);
            solver.resume(resume).expect("the firmware yields");
        }
        assert_eq!(*counts.lock().expect("one thread"), [[0, 0], [2, 2]]);
    }

    #[test]
    fn a_hal_call_in_a_destructor_during_the_stop_neither_blocks_nor_aborts() {
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let _guard = LowOnDrop::over(chip, &firmware_done);
            loop {
                chip.delay_us(1);
            }
        });
        // The delay passes the horizon: the firmware parks at 1000.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(Vec::new(), 1_000)));
        drop(solver);
        assert!(done.load(Ordering::SeqCst), "the stop unwound the guard, whose calls returned, and the thread was joined");
    }

    #[test]
    fn a_panic_keeps_its_tick_when_destructors_call_the_hal() {
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let _guard = LowOnDrop::over(chip, &firmware_done);
            chip.delay_ns(30);
            panic!("boom at 30");
        });
        // The unwinding firmware's guard still reaches the circuit: its write at 30, then its read waits at 40.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(vec![Expected::drive(0, 0, 30)], 40)));
        assert_eq!(solver.resume(solver.resume_at(40)), Err(LinkFault::Panicked { message: "boom at 30".to_string(), at: Tick(30) }));
        assert!(done.load(Ordering::SeqCst), "the guard's calls returned during the unwind");
    }

    #[test]
    fn a_wrong_answer_to_a_read_while_a_panic_unwinds_releases_the_port() {
        // The guard's read at 10 is answered at 11: a second panic would abort the process, so the first is the fault.
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let _guard = LowOnDrop::over(chip, &firmware_done);
            panic!("boom at 0");
        });
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(vec![Expected::drive(0, 0, 0)], 10)));
        assert_eq!(solver.resume(solver.resume_at(11)), Err(LinkFault::Panicked { message: "boom at 0".to_string(), at: Tick(0) }));
        assert!(done.load(Ordering::SeqCst), "the guard's calls returned");
    }

    #[test]
    fn a_stop_while_a_panic_unwinds_releases_the_port_without_aborting() {
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let _guard = LowOnDrop::over(chip, &firmware_done);
            panic!("boom at 0");
        });
        // The guard's read waits at 10, during the unwind; the device stops the firmware there.
        assert_eq!(solver.resume(solver.resume_at(0)), Ok(Expected::until(vec![Expected::drive(0, 0, 0)], 10)));
        drop(solver);
        assert!(done.load(Ordering::SeqCst), "the stop released the port, the read returned and the thread was joined");
    }

    #[test]
    fn a_panic_the_firmware_catches_leaves_its_calls_real() {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let clock = Rc::clone(chip.clock());
            PlainCalls::write(&clock, 2, DriveCode::High);
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _guard = LowOnDrop::over(chip, &Arc::new(AtomicBool::new(false)));
                panic!("a driver call failed");
            }));
            assert!(caught.is_err(), "the panic was caught");
            firmware_reads.lock().expect("one thread").push(PlainCalls::read(&clock, 3));
            loop {
                chip.delay_us(1);
            }
        });
        // Pad 2 at 0; the guard writes pad 0 at 10 and reads at 20; after the catch the firmware reads at 30.
        let guard = solver.resume(solver.resume_at(0));
        assert_eq!(guard, Ok(Expected::until(vec![Expected::drive(2, 1, 0), Expected::drive(0, 0, 10)], 20)));
        assert_eq!(solver.resume(solver.resume_at(20)), Ok(Expected::until(Vec::new(), 30)));
        let mut high = solver.resume_at(30);
        high.levels = [1; PAD_COUNT];
        assert_eq!(solver.resume(high), Ok(Expected::until(Vec::new(), 1_040)), "the delay yields at its end");
        assert_eq!(*reads.lock().expect("one thread"), [PadLevel::High], "the read after the catch is the circuit's level");
    }
}
