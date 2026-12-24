//! The timer behind the PWM channels and the power PWM: one counter, its outputs, and their edges committed ahead.
//!
//! The counter starts at the first `configure` and never stops: a duty, a pair held at its idle levels and a break leave its
//! phase as it is. A period is a whole number of counts, the timer's clock over the frequency without its remainder, as on a
//! chip; each edge is the exact instant of its count, rounded on its own to the nearest tick, so no error adds up. The edges
//! are a function of the periods and duties known at an instant: at each run the timer works out those up to its window and
//! commits what differs from what it committed before, so a duty, a stop and a new frequency replace the edges they change
//! and no other.

use std::cell::RefCell;

use piperine_embedded::configuration::{Hertz, Level};
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{PeripheralKind, TimerId};
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::power_pwm::{Alignment, IdleLevels, PwmEvent, TriggerSource, UpdatePoint};

use crate::peripheral::{Attention, EventListener, PadIndex, Peripheral, PeripheralBus};
use crate::peripherals::pwm_timer::count_clock::CountClock;
use crate::peripherals::pwm_timer::event_schedule::EventSchedule;
use crate::peripherals::pwm_timer::pwm_side::{PwmSide, SideRequest};
use crate::peripherals::pwm_timer::pwm_wave::{DutyPlan, PwmPeriods, PwmProgram};
use crate::peripherals::pwm_timer::steady_pad::SteadyPad;
use crate::tick::{Tick, TickLength};

pub(crate) mod count_clock;
mod event_schedule;
mod pwm_side;
mod pwm_wave;
pub(crate) mod steady_pad;

/// How the counter runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PwmTiming {
    /// The frequency of the period.
    pub frequency: Hertz,
    /// How a pulse sits in the period.
    pub alignment: Alignment,
    /// When a duty takes effect.
    pub update: UpdatePoint,
}

/// What an output drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PwmOutput {
    /// One pad, high for the duty.
    Single(PadIndex),
    /// Two pads, the second the complement of the first less the dead time.
    Pair {
        /// The high side.
        high: PadIndex,
        /// The low side.
        low: PadIndex,
        /// From the low side off to the high side on.
        rising: Tick,
        /// From the high side off to the low side on.
        falling: Tick,
        /// The levels while the outputs are disabled or the break holds.
        idle: IdleLevels,
    },
}

/// A pad that stops the outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakPad {
    /// The pad.
    pub pad: PadIndex,
    /// The level that stops them.
    pub active: Level,
    /// How long it must hold.
    pub filter: Tick,
}

/// The break pad under watch.
struct BreakWatch {
    /// The pad, its level counted after the break's filter.
    pad: SteadyPad,
    /// The level that stops the outputs, true for high.
    active: bool,
    /// Whether one crossing is enough: the break has no filter.
    is_immediate: bool,
}

impl BreakWatch {
    /// Reads the pad at the instant of `bus`: whether the break is active. With no filter a pulse that came and went within
    /// one instant is active too.
    fn is_active(&mut self, bus: &PeripheralBus<'_>) -> bool {
        let is_pulse = self.pad.observe(bus) > 1 && self.is_immediate;
        is_pulse || self.pad.steady(bus.now()) == Some(self.active)
    }
}

/// One output: its duty and the one or two pads it drives.
struct DrivenOutput {
    /// What it drives.
    output: PwmOutput,
    /// Its duty.
    duty: DutyPlan,
    /// A duty written since the last run.
    written: Option<u32>,
    /// The high side, or the single pad.
    main: PwmSide,
    /// The low side of a pair.
    complement: Option<PwmSide>,
}

impl DrivenOutput {
    /// The output `output`, at duty 0, which drives nothing yet.
    fn new(output: PwmOutput) -> DrivenOutput {
        let (main, complement) = match output {
            PwmOutput::Single(pad) => (PwmSide::new(pad, Tick::ZERO), None),
            PwmOutput::Pair { high, low, rising, falling, .. } => (PwmSide::new(high, rising), Some(PwmSide::new(low, falling))),
        };
        DrivenOutput { output, duty: DutyPlan::default(), written: None, main, complement }
    }

    /// Runs `act` on each side with what `program` asks of it, a pair by its idle levels unless it is `switching`. Gives the
    /// first of the instants `act` gives.
    fn each_side(&mut self, program: &PwmProgram, switching: bool, mut act: impl FnMut(&mut PwmSide, &SideRequest<'_>) -> Option<Tick>) -> Option<Tick> {
        let idle = match self.output {
            PwmOutput::Pair { idle, .. } if !switching => Some(idle),
            _ => None,
        };
        let request = |active: bool, held: Option<Level>| SideRequest { program, duty: &self.duty, active, held: held.map(|level| level == Level::High) };
        let main = act(&mut self.main, &request(true, idle.map(|levels| levels.high)));
        let complement = self.complement.as_mut().and_then(|side| act(side, &request(false, idle.map(|levels| levels.low))));
        [main, complement].into_iter().flatten().min()
    }
}

/// One counter and its outputs, which share its period and phase. An output is named by the index `add` gave.
pub struct PwmTimer {
    /// The timer.
    timer: TimerId,
    /// The clock it counts.
    counter: Hertz,
    /// The session's resolution.
    resolution: TickLength,
    /// How the counter runs, or is to run from the next period on.
    timing: Option<PwmTiming>,
    /// Whether `timing` changed since the last run.
    reconfigured: bool,
    /// The periods; `None` until the counter starts.
    program: Option<PwmProgram>,
    /// The outputs, by index.
    outputs: Vec<DrivenOutput>,
    /// Whether the pairs are let switch.
    enabled: bool,
    /// Whether the pairs have switched since the last run.
    switching: bool,
    /// The break pad; `None` when the timer has no break input.
    guard: Option<BreakWatch>,
    /// Whether the break has tripped and was not cleared.
    has_tripped: bool,
    /// Who is told of the events.
    listeners: Vec<(EventSchedule, Box<dyn EventListener>)>,
    /// The events whose interrupt was asked for: no other is raised, for each costs a meeting with the solver.
    raised: RefCell<Vec<EventSchedule>>,
}

impl PwmTimer {
    /// The most counts of a period: a duty of `embedded-hal` is a `u16`.
    const MOST_COUNTS: u64 = 65_535;

    /// The counter of `timer`, clocked at `counter`, stopped and with no output.
    pub fn new(timer: TimerId, counter: Hertz, resolution: TickLength) -> PwmTimer {
        PwmTimer {
            timer,
            counter,
            resolution,
            timing: None,
            reconfigured: false,
            program: None,
            outputs: Vec::new(),
            enabled: false,
            switching: false,
            guard: None,
            has_tripped: false,
            listeners: Vec::new(),
            raised: RefCell::new(Vec::new()),
        }
    }

    /// Whether the counter can run at `frequency`: its period must have at least two counts and last at least two ticks of
    /// the resolution. A power timer has no prescaler, so that a count is one of its clock: its period must also fit 65535.
    pub fn check_frequency(&self, frequency: Hertz) -> Result<(), ConfigError> {
        let counter = u64::from(self.counter.0);
        let least = CountClock::at(counter, 1, self.resolution).counts_over(2).max(2);
        let highest = (u128::from(counter) / least) as u64;
        let lowest = if self.timer.kind() == PeripheralKind::PowerTimer { counter / (PwmTimer::MOST_COUNTS + 1) + 1 } else { 1 };
        let asked = u64::from(frequency.0);
        let refused = |limit: u64| Err(ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked, limit });
        if asked < lowest {
            return refused(lowest);
        }
        if asked > highest {
            return refused(highest);
        }
        Ok(())
    }

    /// The divider of the clock and the counts of a period at `frequency`: the least divider with which they fit 65535.
    fn scale(&self, frequency: Hertz) -> (u64, u32) {
        let (counter, frequency) = (u64::from(self.counter.0), u64::from(frequency.0));
        let divider = counter / (frequency * (PwmTimer::MOST_COUNTS + 1)) + 1;
        (divider, (counter / (divider * frequency)) as u32)
    }

    /// Sets how the counter runs; from the next period on when it already does. A frequency `check_frequency` refuses, and
    /// one whose period no longer reaches a compare event someone waits for, are a panic of the firmware.
    pub fn configure(&mut self, timing: PwmTiming) {
        if let Err(refused) = self.check_frequency(timing.frequency) {
            panic!("the PWM of {} {}: {refused}", self.timer.kind().name(), self.timer.index());
        }
        self.timing = Some(timing);
        self.reconfigured = true;
        let raised = self.raised.borrow();
        let waited = self.listeners.iter().map(|(schedule, _)| schedule.event).chain(raised.iter().map(|schedule| schedule.event));
        waited.for_each(|event| self.check_event(event));
    }

    /// How the counter runs; `None` before `configure`: the drivers of one timer must agree.
    pub fn timing(&self) -> Option<PwmTiming> {
        self.timing
    }

    /// Adds an output, at duty 0, and gives its index. A single one runs at once, a pair after `enable`.
    pub fn add(&mut self, output: PwmOutput) -> usize {
        self.outputs.push(DrivenOutput::new(output));
        self.outputs.len() - 1
    }

    /// The counts of a period, those of the last `configure`. Before one it is a panic of the firmware.
    pub fn period_counts(&self) -> u32 {
        match self.timing {
            Some(timing) => self.scale(timing.frequency).1,
            None => panic!("the PWM of {} {} has no frequency yet", self.timer.kind().name(), self.timer.index()),
        }
    }

    /// Sets the duty of output `output` to `counts` of the period, at the first update point after the instant of the call:
    /// one written on a boundary waits for the next. The duty an output is given before it first runs is in force at once.
    /// The counts of a period or more are the full duty.
    pub fn set_duty(&mut self, output: usize, counts: u32) {
        self.outputs[output].written = Some(counts);
    }

    /// Lets the pairs switch, or puts them to their idle levels. The counter runs on either way. A side turns on a dead time
    /// after the call, never at once.
    pub fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Tells `listener` of each `event` at its instant, from now on. An event past the period is a panic of the firmware: it
    /// would never come.
    pub fn subscribe(&mut self, event: PwmEvent, listener: Box<dyn EventListener>) {
        self.check_event(event);
        self.listeners.push((EventSchedule::of(event), listener));
    }

    /// Refuses a compare event the counter never reaches.
    fn check_event(&self, event: PwmEvent) {
        if let PwmEvent::Compare(count) = event
            && self.timing.is_some()
        {
            let counts = self.period_counts();
            assert!(count < counts, "count {count} never comes: a period of {} {} has {counts}", self.timer.kind().name(), self.timer.index());
        }
    }

    /// Watches the break pad: while it holds its active level every pair is at its idle levels, and stays there until `clear`.
    /// A side goes to an idle level that is low at the tick of the break; one whose idle level is high waits for its dead time
    /// after the other side, which was perhaps on. A level that is already active stops the pairs at once, filter or not.
    pub fn watch_break(&mut self, pad: BreakPad) {
        self.guard = Some(BreakWatch { pad: SteadyPad::new(pad.pad, pad.filter), active: pad.active == Level::High, is_immediate: pad.filter == Tick::ZERO });
    }

    /// Whether the break has tripped.
    pub fn tripped(&self) -> bool {
        self.has_tripped
    }

    /// Lets the pairs switch again after a break. One whose input is still active trips again at the same instant.
    pub fn clear(&mut self) {
        self.has_tripped = false;
    }

    /// The interrupt of `event`, raised at each of its instants from the timer's next run on. An event nobody asked the
    /// interrupt of is not raised. One past the period is a panic of the firmware.
    pub fn source(&self, event: PwmEvent) -> InterruptSource {
        self.check_event(event);
        let mut raised = self.raised.borrow_mut();
        if !raised.iter().any(|schedule| schedule.event == event) {
            raised.push(EventSchedule::of(event));
        }
        InterruptSource::Pwm(TriggerSource::of(self.timer, event))
    }

    /// Takes every side to `now` by what was asked of it since the last run.
    fn settle(&mut self, now: Tick) {
        let Some(program) = &self.program else { return };
        for output in &mut self.outputs {
            output.each_side(program, self.switching, |side, request| {
                side.settle(request, now);
                None
            });
        }
    }

    /// Starts the counter at `now`, or gives it its new periods from the next boundary on.
    fn reach_periods(&mut self, now: Tick) {
        if let Some(program) = &mut self.program {
            program.reach(now);
        }
        let Some(timing) = self.timing.filter(|_| self.reconfigured) else { return };
        self.reconfigured = false;
        let (divider, counts) = self.scale(timing.frequency);
        let halves = CountClock::at(2 * u64::from(self.counter.0), divider, self.resolution);
        let periods = PwmPeriods { epoch: now, halves, counts, alignment: timing.alignment };
        match &mut self.program {
            Some(program) => program.follow_with(now, periods),
            None => self.program = Some(PwmProgram::starting(periods)),
        }
    }

    /// Puts the duties whose instant came in force, and gives those written since the last run their instant.
    fn reach_duties(&mut self, now: Tick) {
        let (Some(program), Some(timing)) = (&self.program, self.timing) else { return };
        for output in &mut self.outputs {
            output.duty.reach(now);
            let Some(duty) = output.written.take() else { continue };
            let after = now.after(Tick(1));
            let update = match timing.update {
                _ if !output.main.is_driven() => Some(now),
                UpdatePoint::Immediate => Some(now),
                UpdatePoint::PeriodStart => program.event_from(PwmEvent::PeriodStart, after),
                UpdatePoint::PeriodCentre => program.event_from(PwmEvent::PeriodCentre, after),
            };
            if let Some(at) = update {
                output.duty.write(duty, at);
                output.duty.reach(now);
            }
        }
    }

    /// Reads the break pad and trips when it is active; gives when it must be read again.
    fn serve_break(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let Some(guard) = &mut self.guard else { return Attention::IDLE };
        if guard.is_active(bus) && !self.has_tripped {
            self.has_tripped = true;
            bus.raise(InterruptSource::Break(self.timer));
        }
        guard.pad.attention(bus.now())
    }

    /// Commits the edges of every output up to the window; gives the first instant after it one may have an edge at.
    fn commit_edges(&mut self, bus: &mut PeripheralBus<'_>) -> Option<Tick> {
        let program = self.program.as_ref()?;
        let switching = self.switching;
        self.outputs.iter_mut().filter_map(|output| output.each_side(program, switching, |side, request| side.commit(request, bus))).min()
    }

    /// Tells of the events of this instant; gives the first instant after it one happens at.
    fn tell_events(&mut self, bus: &mut PeripheralBus<'_>) -> Option<Tick> {
        let (now, program) = (bus.now(), self.program.as_ref()?);
        let mut next: Vec<Tick> = Vec::new();
        for (schedule, listener) in &mut self.listeners {
            if schedule.take(program, now) {
                listener.on_event(schedule.event, now);
            }
            next.extend(schedule.after(program, now));
        }
        for schedule in self.raised.get_mut() {
            if schedule.take(program, now) {
                bus.raise(InterruptSource::Pwm(TriggerSource::of(self.timer, schedule.event)));
            }
            next.extend(schedule.after(program, now));
        }
        next.into_iter().min()
    }
}

impl Peripheral for PwmTimer {
    /// Commits the edges up to the window, tells the listeners of the events, and serves the break.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let now = bus.now();
        self.settle(now);
        self.reach_periods(now);
        self.reach_duties(now);
        // The break comes before the edges: one of this very instant is not committed.
        let watch = self.serve_break(bus);
        self.switching = self.enabled && !self.has_tripped;
        let edge = self.commit_edges(bus);
        let event = self.tell_events(bus);
        watch.union(Attention { at: [edge, event].into_iter().flatten().min(), ..Attention::IDLE })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use piperine_embedded::configuration::{Hertz, Level};
    use piperine_embedded::description::{ChipDescription, PinId};
    use piperine_embedded::interrupt::InterruptSource;
    use piperine_embedded::power_pwm::{Alignment, IdleLevels, PwmEvent, UpdatePoint};

    use super::{BreakPad, PwmOutput, PwmTimer, PwmTiming};
    use crate::link::{ADC_CHANNELS, Cause, PAD_COUNT, Resume, SiteBytes};
    use crate::peripheral::{Attention, BusOutputs, EventListener, PadIndex, Peripheral, PeripheralBus};
    use crate::tick::{Tick, TickLength};

    /// The seconds per tick of the tests at 1 ns.
    const NANOSECOND: f64 = 1e-9;

    /// A listener that keeps the instants it is told.
    struct Told(Rc<RefCell<Vec<(PwmEvent, u64)>>>);

    impl EventListener for Told {
        fn on_event(&mut self, event: PwmEvent, at: Tick) {
            self.0.borrow_mut().push((event, at.0));
        }
    }

    /// A timer run as the kernel runs it, at each instant it asks for, with the commits resolved as the engine resolves them:
    /// one at an instant removes those of its pad due then or later.
    struct TimerTrial {
        /// The timer.
        timer: PwmTimer,
        /// How far ahead of the instant the window is.
        lookahead: u64,
        /// The inputs of the pads.
        inputs: Resume,
        /// What the timer asked at its last run.
        attention: Attention,
        /// The commits of each pad that stood: instant and byte.
        drives: Vec<Vec<(u64, u8)>>,
        /// The interrupts raised.
        raised: Vec<(u64, InterruptSource)>,
    }

    impl TimerTrial {
        /// Timer 0 clocked at `counter`, at `resolution` seconds a tick, run with a window `lookahead` ticks wide.
        fn of(counter: Hertz, resolution: f64, lookahead: u64) -> TimerTrial {
            let resolution = TickLength::new(resolution).expect("the resolution of the test is one");
            TimerTrial {
                timer: PwmTimer::new(ChipDescription::GENERIC.timer(0), counter, resolution),
                lookahead,
                inputs: Resume {
                    now: Tick::ZERO,
                    cause: Cause::default(),
                    levels: [0; PAD_COUNT],
                    edges: [0; PAD_COUNT],
                    done: [0; ADC_CHANNELS],
                    codes: [0; ADC_CHANNELS],
                    horizon: Tick::ZERO,
                },
                attention: Attention::IDLE,
                drives: vec![Vec::new(); PAD_COUNT],
                raised: Vec::new(),
            }
        }

        /// One pad on timer 0 at 1 ns a tick, the counter at `counter` and the period at `frequency`, with duty `duty`
        /// before the counter starts.
        fn single(counter: Hertz, frequency: Hertz, duty: u32, lookahead: u64) -> TimerTrial {
            let mut trial = TimerTrial::of(counter, NANOSECOND, lookahead);
            trial.timer.configure(TimerTrial::timing(frequency, UpdatePoint::PeriodStart));
            trial.timer.add(PwmOutput::Single(TimerTrial::pad(0)));
            trial.timer.set_duty(0, duty);
            trial
        }

        /// An edge-aligned timing.
        fn timing(frequency: Hertz, update: UpdatePoint) -> PwmTiming {
            PwmTiming { frequency, alignment: Alignment::Edge, update }
        }

        /// Pad `pin`.
        fn pad(pin: u8) -> PadIndex {
            PadIndex::of(PinId(pin))
        }

        /// Runs the timer at `now`.
        fn run_at(&mut self, now: u64) {
            let window = now.saturating_add(self.lookahead);
            let mut outputs = BusOutputs::default();
            self.inputs.now = Tick(now);
            self.attention = self.timer.advance(&mut PeripheralBus::new(Tick(now), Tick(window), &self.inputs, &mut outputs));
            assert!(self.attention.at.is_none_or(|at| at.0 > now), "an instant after the present one is asked for");
            for commit in outputs.commits {
                let SiteBytes::Byte(byte) = commit.bytes else { panic!("a PWM writes bytes: {commit:?}") };
                let pad = &mut self.drives[usize::from(commit.element)];
                pad.retain(|(at, _)| *at < commit.at.0);
                pad.push((commit.at.0, byte));
            }
            self.raised.extend(outputs.raised.into_iter().map(|source| (now, source)));
        }

        /// Runs the timer at each instant it asks for, up to `end`.
        fn run_until(&mut self, end: u64) {
            while let Some(at) = self.attention.at.filter(|at| at.0 <= end) {
                self.run_at(at.0);
            }
        }

        /// A leg on pads 0 and 1 at 100 MHz over 1 MHz, a duty of 40 counts, 50 ticks of dead time before the high side and 30
        /// before the low one, `idle` its idle levels, enabled; and a break on pad 8, active high, with the filter `filter`.
        fn guarded(idle: IdleLevels, filter: u64, lookahead: u64) -> TimerTrial {
            let mut trial = TimerTrial::of(Hertz::mega(100), NANOSECOND, lookahead);
            trial.timer.configure(TimerTrial::timing(Hertz::mega(1), UpdatePoint::PeriodStart));
            trial.timer.add(PwmOutput::Pair { high: TimerTrial::pad(0), low: TimerTrial::pad(1), rising: Tick(50), falling: Tick(30), idle });
            trial.timer.set_duty(0, 40);
            trial.timer.watch_break(BreakPad { pad: TimerTrial::pad(8), active: Level::High, filter: Tick(filter) });
            trial
        }

        /// Runs to `at` and there puts the break pad to `level`, by `crossings` crossings, before the timer's own run of that
        /// instant.
        fn cross_at(&mut self, at: u64, level: u8, crossings: u32) {
            self.run_until(at - 1);
            self.inputs.levels[8] = level;
            self.inputs.edges[8] += crossings;
            self.run_at(at);
        }

        /// The changes of pad `pin` up to `end`: each instant and the level from it.
        fn edges(&self, pin: usize, end: u64) -> Vec<(u64, u8)> {
            let mut edges: Vec<(u64, u8)> = Vec::new();
            for (at, byte) in self.drives[pin].iter().filter(|(at, _)| *at <= end) {
                if edges.last().is_none_or(|(_, last)| last != byte) {
                    edges.push((*at, *byte));
                }
            }
            edges
        }
    }

    #[test]
    fn edges_at_k_over_f_and_duty_until_next_write() {
        // 120 MHz over 30 MHz: 4 counts of 25/3 ticks, a period of 100/3. One count is a quarter duty, from 1000: highs at
        // 1000 + round(k·33.33…) = 1000, 1033, 1067, 1100; lows at 1000 + round((k + 0.25)·33.33…) = 1008, 1042, 1075, 1108.
        let expected = [(1_000, 1), (1_008, 0), (1_033, 1), (1_042, 0), (1_067, 1), (1_075, 0), (1_100, 1), (1_108, 0)];
        for lookahead in [0, 1, 50, 1_000] {
            let mut trial = TimerTrial::single(Hertz::mega(120), Hertz::mega(30), 1, lookahead);
            trial.run_at(1_000);
            trial.run_until(1_120);
            assert_eq!(trial.edges(0, 1_120), expected, "a window of {lookahead} ticks gives the same edges");
        }
        // A quarter duty until a write of a half (2 counts) at 1040: in force at the boundary 1067, so it falls at
        // 1067 + 16.67, that is 1000 + round(2.5·33.33…) = 1083, though 1075 was committed.
        let mut trial = TimerTrial::single(Hertz::mega(120), Hertz::mega(30), 1, 50);
        trial.run_at(1_000);
        trial.run_until(1_040);
        trial.timer.set_duty(0, 2);
        trial.run_at(1_040);
        trial.run_until(1_110);
        assert_eq!(trial.edges(0, 1_110), [(1_000, 1), (1_008, 0), (1_033, 1), (1_042, 0), (1_067, 1), (1_083, 0), (1_100, 1)]);
    }

    #[test]
    fn duty_zero_or_full_holds_a_level() {
        // 100 MHz over 2 MHz: 50 counts. Duty 0 and full: one level at the start and no instant asked for after it.
        for (duty, level) in [(0, 0), (50, 1)] {
            let mut trial = TimerTrial::single(Hertz::mega(100), Hertz::mega(2), duty, 100);
            trial.run_at(10);
            assert_eq!(trial.drives[0], [(10, level)]);
            assert_eq!(trial.attention, Attention::IDLE, "a duty of {duty} asks for no wake");
        }
    }

    #[test]
    fn a_wave_ends_at_the_end_of_the_tick_range() {
        // 2 Hz over 1 Hz at 1e-19 s a tick: a period of 1e19 ticks of 2 counts. From 1000, and from 0, the third rise is at
        // 2e19, past u64::MAX = 1.84e19: the wave ends and asks for nothing.
        for start in [1_000, 0] {
            let mut trial = TimerTrial::of(Hertz(2), 1e-19, u64::MAX);
            trial.timer.configure(TimerTrial::timing(Hertz(1), UpdatePoint::PeriodStart));
            trial.timer.add(PwmOutput::Single(TimerTrial::pad(0)));
            trial.timer.set_duty(0, 1);
            trial.run_at(start);
            let expected = [(start, 1), (start + 5_000_000_000_000_000_000, 0), (start + 10_000_000_000_000_000_000, 1), (start + 15_000_000_000_000_000_000, 0)];
            assert_eq!(trial.edges(0, u64::MAX), expected);
            assert_eq!(trial.attention, Attention::IDLE, "no edge past the tick range");
        }
    }

    #[test]
    fn later_plain_write_wins_from_its_instant() {
        // 100 MHz over 10 MHz: 10 counts of 10 ticks, a half duty: high at 100·k, low at 50 + 100·k. The window is 200 wide, so
        // at 25 the edges to 200 are committed. An immediate duty of 0 at 25 is low there, and none of them comes.
        let mut trial = TimerTrial::of(Hertz::mega(100), NANOSECOND, 200);
        trial.timer.configure(TimerTrial::timing(Hertz::mega(10), UpdatePoint::Immediate));
        trial.timer.add(PwmOutput::Single(TimerTrial::pad(0)));
        trial.timer.set_duty(0, 5);
        trial.run_at(0);
        assert_eq!(trial.edges(0, 1_000), [(0, 1), (50, 0), (100, 1), (150, 0), (200, 1)]);
        trial.timer.set_duty(0, 0);
        trial.run_at(25);
        assert_eq!(trial.edges(0, 1_000), [(0, 1), (25, 0)]);
        assert_eq!(trial.attention, Attention::IDLE);
        // Written again at 130, a full duty, then at 150, a fifth: high from 130 to 150, for count 5 is over the fifth, and
        // from 200 on high for 20 ticks. The phase never moved.
        trial.timer.set_duty(0, 10);
        trial.run_at(130);
        trial.timer.set_duty(0, 2);
        trial.run_at(150);
        trial.run_until(330);
        assert_eq!(trial.edges(0, 330), [(0, 1), (25, 0), (130, 1), (150, 0), (200, 1), (220, 0), (300, 1), (320, 0)]);
    }

    #[test]
    fn a_pulse_shorter_than_half_a_tick_is_no_pulse() {
        // At 1 µs a tick, 10 MHz over 100 kHz: 100 counts of a tenth of a tick. One count falls at 10 k + 0.1, the tick of its
        // rise: the pad stays low. 99 counts fall at 10 k + 9.9, the tick of the next rise: it stays high.
        for (duty, level) in [(1, 0), (99, 1)] {
            let mut trial = TimerTrial::of(Hertz::mega(10), 1e-6, 7);
            trial.timer.configure(TimerTrial::timing(Hertz::kilo(100), UpdatePoint::PeriodStart));
            trial.timer.add(PwmOutput::Single(TimerTrial::pad(0)));
            trial.timer.set_duty(0, duty);
            trial.run_at(0);
            trial.run_until(200);
            assert_eq!(trial.edges(0, 200), [(0, level)], "a duty of {duty} counts");
        }
    }

    #[test]
    fn a_duty_around_a_boundary_waits_for_the_next_one() {
        // 100 MHz over 1 MHz: 100 counts, a period of 1000. The duty goes from 10 counts to 40 at `written`, in force from the
        // first boundary after it: 2000 for 1999, 3000 for 2000 itself and for 2001. The fall of period k is at 1000 k + 100
        // or 1000 k + 400.
        for (written, falls) in [(1_999, [2_400, 3_400]), (2_000, [2_100, 3_400]), (2_001, [2_100, 3_400])] {
            for lookahead in [0, 5_000] {
                let mut trial = TimerTrial::single(Hertz::mega(100), Hertz::mega(1), 10, lookahead);
                trial.run_at(0);
                trial.run_until(written);
                trial.timer.set_duty(0, 40);
                trial.run_at(written);
                trial.run_until(3_500);
                let expected = [(0, 1), (100, 0), (1_000, 1), (1_100, 0), (2_000, 1), (falls[0], 0), (3_000, 1), (falls[1], 0)];
                assert_eq!(trial.edges(0, 3_500), expected, "written at {written}, a window of {lookahead}");
            }
        }
    }

    #[test]
    fn a_new_frequency_starts_at_a_boundary() {
        // 100 MHz over 1 MHz, a duty of 20 counts (200 ticks); 2 MHz asked at 1100: the period of 1000 ends at 2000, and from
        // there a period is 500 ticks, its duty still 20 counts.
        for lookahead in [0, 5_000] {
            let mut trial = TimerTrial::single(Hertz::mega(100), Hertz::mega(1), 20, lookahead);
            trial.run_at(0);
            trial.run_until(1_100);
            trial.timer.configure(TimerTrial::timing(Hertz::mega(2), UpdatePoint::PeriodStart));
            assert_eq!(trial.timer.period_counts(), 50);
            trial.run_at(1_100);
            trial.run_until(2_900);
            assert_eq!(trial.edges(0, 2_900), [(0, 1), (200, 0), (1_000, 1), (1_200, 0), (2_000, 1), (2_200, 0), (2_500, 1), (2_700, 0)]);
        }
    }

    #[test]
    fn listeners_and_interrupts_are_told_at_the_tick_of_each_event() {
        // 100 MHz over 1 MHz, from 0, duty 0: the starts at 1000 k, the centres at 500 + 1000 k, count 30 at 300 + 1000 k. The
        // starts are subscribed at 0, the present one included, the centres and count 30 at 600. The interrupt of the centre
        // alone is asked for.
        let told = Rc::new(RefCell::new(Vec::new()));
        let mut trial = TimerTrial::single(Hertz::mega(100), Hertz::mega(1), 0, 100);
        trial.timer.subscribe(PwmEvent::PeriodStart, Box::new(Told(Rc::clone(&told))));
        trial.run_at(0);
        trial.run_at(0);
        trial.run_until(600);
        trial.timer.subscribe(PwmEvent::PeriodCentre, Box::new(Told(Rc::clone(&told))));
        trial.timer.subscribe(PwmEvent::Compare(30), Box::new(Told(Rc::clone(&told))));
        let source = trial.timer.source(PwmEvent::PeriodCentre);
        trial.run_at(600);
        trial.run_until(2_000);
        let expected = [(PwmEvent::PeriodStart, 0), (PwmEvent::PeriodStart, 1_000), (PwmEvent::Compare(30), 1_300), (PwmEvent::PeriodCentre, 1_500), (PwmEvent::PeriodStart, 2_000)];
        assert_eq!(*told.borrow(), expected);
        assert_eq!(trial.raised, [(1_500, source)]);
    }

    #[test]
    fn a_long_period_is_prescaled_to_fit_a_duty() {
        // 100 MHz over 1 kHz is 100 000 counts, over 65535: the clock is divided by 2, so 50 000 counts of 20 ticks. A quarter
        // is 12 500 counts, 250 000 ticks. A power timer has no prescaler: its least frequency is 100 MHz / 65536 = 1525.9,
        // so 1526 Hz.
        let mut trial = TimerTrial::single(Hertz::mega(100), Hertz::kilo(1), 12_500, 100);
        assert_eq!(trial.timer.period_counts(), 50_000);
        trial.run_at(0);
        trial.run_until(1_300_000);
        assert_eq!(trial.edges(0, 1_300_000), [(0, 1), (250_000, 0), (1_000_000, 1), (1_250_000, 0)]);
        let resolution = TickLength::new(NANOSECOND).expect("1 ns is a resolution");
        let power = PwmTimer::new(ChipDescription::GENERIC.power_timer(0), Hertz::mega(100), resolution);
        assert!(power.check_frequency(Hertz(1_525)).is_err());
        assert!(power.check_frequency(Hertz(1_526)).is_ok());
    }

    #[test]
    fn a_break_replaces_the_edges_already_committed() {
        // Periods at 1000 k from 0, the duty in force and the pair enabled from 0: the high side is on from 1000 k + 50 to
        // 1000 k + 400, the low side from 1000 k + 430 to 1000 (k + 1). The break comes in the dead time (2020), in the
        // on-time of the high side (2200), on the tick of its rise (2050), of its fall (2400) and of the low side's rise
        // (2430), and in the low side's time (2700). `high` and `low` are what each side has from 2000 on until 4000.
        let cases: [(u64, &[(u64, u8)], &[(u64, u8)]); 6] = [
            (2_020, &[], &[(2_000, 0)]),
            (2_200, &[(2_050, 1), (2_200, 0)], &[(2_000, 0)]),
            (2_050, &[], &[(2_000, 0)]),
            (2_400, &[(2_050, 1), (2_400, 0)], &[(2_000, 0)]),
            (2_430, &[(2_050, 1), (2_400, 0)], &[(2_000, 0)]),
            (2_700, &[(2_050, 1), (2_400, 0)], &[(2_000, 0), (2_430, 1), (2_700, 0)]),
        ];
        // With a window of 5000 every one of those edges was committed before the break; with none they are not.
        for lookahead in [0, 5_000] {
            for (at, high, low) in cases {
                let mut trial = TimerTrial::guarded(IdleLevels::default(), 0, lookahead);
                trial.timer.enable(true);
                trial.run_at(0);
                trial.cross_at(at, 1, 1);
                trial.run_until(4_000);
                let from = |pin: usize| trial.edges(pin, 4_000).into_iter().filter(|(at, _)| *at >= 2_000).collect::<Vec<_>>();
                assert_eq!((from(0).as_slice(), from(1).as_slice()), (high, low), "a break at {at}, a window of {lookahead}");
                assert!(trial.timer.tripped());
                assert_eq!(trial.raised.len(), 1, "one interrupt");
            }
        }
    }

    #[test]
    fn an_idle_level_that_is_high_waits_for_the_dead_time() {
        // The low side idles high (it brakes a motor). The break at 1200 ends the high side there, and the low side starts 30
        // later: at 1200 both would be on. Before the pair is enabled, at 0, the low side is high at once.
        let mut trial = TimerTrial::guarded(IdleLevels { high: Level::Low, low: Level::High }, 0, 100);
        trial.run_at(0);
        trial.run_until(500);
        assert_eq!(trial.edges(1, 500), [(0, 1)]);
        trial.timer.enable(true);
        trial.run_at(500);
        trial.cross_at(1_200, 1, 1);
        trial.run_until(3_000);
        // At 500 the duty has been 40 % since 0, so its pulse is over and the low side stays on until 1000.
        assert_eq!(trial.edges(0, 3_000), [(0, 0), (1_050, 1), (1_200, 0)]);
        assert_eq!(trial.edges(1, 3_000), [(0, 1), (1_000, 0), (1_230, 1)]);
    }

    #[test]
    fn a_break_holds_for_its_filter_before_it_counts() {
        // A filter of 300. High from 1100 to 1399 is 299: no break. High from 2100: a break at 2400, not at 2100. A pulse down
        // and up within the instant 2200 starts the count again: the break is at 2500. With no filter a pulse up and down
        // within one instant is a break.
        let mut trial = TimerTrial::guarded(IdleLevels::default(), 300, 0);
        trial.run_at(0);
        trial.cross_at(1_100, 1, 1);
        trial.cross_at(1_399, 0, 1);
        trial.run_until(2_000);
        assert!(!trial.timer.tripped());
        trial.cross_at(2_100, 1, 1);
        trial.cross_at(2_200, 1, 2);
        trial.run_until(2_499);
        assert!(!trial.timer.tripped());
        trial.run_until(2_500);
        assert!(trial.timer.tripped());
        let mut trial = TimerTrial::guarded(IdleLevels::default(), 0, 0);
        trial.run_at(0);
        trial.run_until(10);
        trial.cross_at(1_100, 0, 2);
        assert!(trial.timer.tripped());
    }

    #[test]
    fn a_break_already_active_trips_at_once_and_again_when_cleared() {
        // The pad is high before the watch starts at 0, with a filter of 300: a trip at 0. Cleared at 600 with the pad still
        // high, it trips there again; low from 700, it is cleared at 800, where the 40 % of the period is over: the low side
        // turns on 30 later.
        let mut trial = TimerTrial::guarded(IdleLevels::default(), 300, 0);
        trial.inputs.levels[8] = 1;
        trial.timer.enable(true);
        trial.run_at(0);
        assert!(trial.timer.tripped());
        trial.run_until(600);
        trial.timer.clear();
        trial.run_at(600);
        assert!(trial.timer.tripped());
        trial.cross_at(700, 0, 1);
        assert!(trial.timer.tripped(), "a break stays until it is cleared");
        trial.run_until(800);
        trial.timer.clear();
        trial.run_at(800);
        trial.run_until(1_100);
        assert!(!trial.timer.tripped());
        assert_eq!(trial.edges(0, 1_100), [(0, 0), (1_050, 1)]);
        assert_eq!(trial.edges(1, 1_100), [(0, 0), (830, 1), (1_000, 0)]);
        assert_eq!(trial.raised.len(), 2);
    }
}
