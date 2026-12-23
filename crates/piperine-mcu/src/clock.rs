//! The firmware clock: the firmware time, what each HAL call costs, the outputs buffered as effects, and the
//! yields of a read or of a passed horizon.
//!
//! One `FirmwareClock` lives on each firmware thread, shared by `Mcu` and every handle through an `Rc` (they never
//! leave the thread). The rules of time:
//!
//! - a call at firmware time `t` acts at `t` and returns at `t + call_cost`;
//! - a delay of `d` returns at `t + d` (rounded up to ticks by the caller) and costs nothing else;
//! - after each pass of the loop the clock advances by `loop_cost`;
//! - an output is an `Effect` at its instant, buffered: it never stops the firmware;
//! - a read stops it: the clock yields `FirmwareWait::Digital` or `FirmwareWait::Analog` at the read's instant and returns what
//!   the device resumes it with;
//! - when the time passes the horizon of the last resume, the clock yields `FirmwareWait::Time` at that time.
//!
//! Since both costs are at least one tick, the time strictly increases at each call and at each pass of the loop:
//! no loop that calls the HAL can spin at one instant.

use std::cell::RefCell;
use std::rc::Rc;

use crate::link::{AdcReading, ConverterBits, Effect, FirmwarePort, PIN_COUNT, Resume, FirmwareWait, Yield};
use crate::tick::{FirmwareTiming, Tick};

/// What the clock knows between two calls.
struct ClockState {
    /// The firmware time.
    now: Tick,
    /// The latest firmware time it may reach before it yields.
    horizon: Tick,
    /// The converters' bit widths of the last resume.
    bits: ConverterBits,
    /// The outputs written since the last yield, in firmware order.
    effects: Vec<Effect>,
}

/// The time and the buffered outputs of one firmware, and its way to the device.
pub struct FirmwareClock {
    /// The thread's end of the link.
    port: Rc<FirmwarePort>,
    /// The costs, the lookahead and the resolution.
    timing: FirmwareTiming,
    /// The time, the horizon, the inputs and the buffer.
    state: RefCell<ClockState>,
}

impl FirmwareClock {
    /// The clock of a firmware that starts at the instant of its first resume.
    pub fn start(port: Rc<FirmwarePort>, timing: FirmwareTiming, first: Resume) -> Rc<FirmwareClock> {
        port.set_now(first.now);
        let state = ClockState { now: first.now, horizon: first.horizon, bits: first.bits, effects: Vec::new() };
        Rc::new(FirmwareClock { port, timing, state: RefCell::new(state) })
    }

    /// The firmware time.
    pub fn now(&self) -> Tick {
        self.state.borrow().now
    }

    /// The costs, the lookahead and the resolution.
    pub fn timing(&self) -> &FirmwareTiming {
        &self.timing
    }

    /// The converters' bit widths, as of the last resume.
    pub fn bits(&self) -> ConverterBits {
        self.state.borrow().bits
    }

    /// A call that writes outputs: the `effects` of the call's instant are buffered in order, then the call costs
    /// `call_cost`.
    pub fn write<I>(&self, effects: impl FnOnce(Tick) -> I)
    where
        I: IntoIterator<Item = Effect>,
    {
        let mut state = self.state.borrow_mut();
        let at = state.now;
        // A released firmware runs on alone: what it writes reaches no device.
        if !self.port.is_released() {
            state.effects.extend(effects(at));
        }
        drop(state);
        self.advance(self.timing.call_cost);
    }

    /// A call that writes nothing and reads no input (a time query): returns its instant, then costs `call_cost`.
    pub fn call(&self) -> Tick {
        let at = self.now();
        self.advance(self.timing.call_cost);
        at
    }

    /// A digital read of `pin`: yields `FirmwareWait::Digital` at the read's instant, returns the pad's level code of the
    /// microstep the device resumes it in, then costs `call_cost`.
    pub fn read_level(&self, pin: usize) -> u8 {
        let at = self.now();
        let resume = self.wait(FirmwareWait::Digital { at });
        self.advance(self.timing.call_cost);
        resume.levels[pin]
    }

    /// An ADC read of `channel`: yields `FirmwareWait::Analog` at the read's instant, returns the code the device resumes
    /// it with, then costs `call_cost`. A resume with no code, or the code of another channel, is a panic of the
    /// firmware naming both (`misanswered`: a release of the port when the firmware already unwinds).
    pub fn read_adc(&self, channel: usize) -> u32 {
        let at = self.now();
        let resume = self.wait(FirmwareWait::Analog { channel, at });
        let code = match resume.adc {
            Some(reading) if reading.channel == channel => reading.code,
            Some(reading) => {
                self.misanswered(format!("the firmware waits for ADC channel {channel} and was resumed with channel {}", reading.channel));
                0
            }
            None => {
                self.misanswered(format!("the firmware waits for ADC channel {channel} and was resumed with no ADC code"));
                0
            }
        };
        self.advance(self.timing.call_cost);
        code
    }

    /// A delay of `span`: the time advances by it and by nothing else.
    pub fn delay(&self, span: Tick) {
        self.advance(span);
    }

    /// The end of one pass of the loop: the time advances by `loop_cost`.
    pub fn end_loop(&self) {
        self.advance(self.timing.loop_cost);
    }

    /// Advances the time by `span`; past the horizon, yields `FirmwareWait::Time` at the new time.
    fn advance(&self, span: Tick) {
        let mut state = self.state.borrow_mut();
        state.now = state.now.after(span);
        let (now, horizon) = (state.now, state.horizon);
        drop(state);
        // A released firmware's time is its own: the time the device reports stays that of its last call.
        if !self.port.is_released() {
            self.port.set_now(now);
        }
        if now > horizon {
            self.wait(FirmwareWait::Time { at: now });
        }
    }

    /// Hands the buffered effects and `wait` to the device and blocks until it resumes the firmware at the
    /// instant waited for; takes the resume's inputs and horizon. A resume at another instant is a panic of the
    /// firmware naming both. A released port answers at once with `released`.
    fn wait(&self, wait: FirmwareWait) -> Resume {
        let effects = std::mem::take(&mut self.state.borrow_mut().effects);
        let Some(resume) = self.port.yield_until_resumed(Yield { effects, wait }) else {
            return self.released(wait);
        };
        let at = ClockState::instant_of(wait);
        if resume.now != at {
            self.misanswered(format!("the firmware waits for tick {} and was resumed at tick {}", at.0, resume.now.0));
            return self.released(wait);
        }
        let mut state = self.state.borrow_mut();
        state.horizon = resume.horizon;
        state.bits = resume.bits;
        resume
    }

    /// A device answer the firmware cannot use: a panic of the firmware with `message`. When the firmware already
    /// unwinds from a panic (a destructor's call), a second panic would abort the process, so the port is released
    /// instead, the message logged, and the call answered as by a released port; the first panic is the fault.
    pub(crate) fn misanswered(&self, message: String) {
        if !std::thread::panicking() {
            panic!("{message}");
        }
        eprintln!("piperine-mcu: {message}, while the firmware unwinds from a panic; the port is released and the panic is the fault");
        self.port.release();
    }

    /// The answer of a released port, so the firmware goes on without the device: at the instant waited for,
    /// every pad low, an ADC code 0 for the channel read, and no horizon, so it never waits again.
    fn released(&self, wait: FirmwareWait) -> Resume {
        let adc = match wait {
            FirmwareWait::Analog { channel, .. } => Some(AdcReading { channel, code: 0 }),
            FirmwareWait::Digital { .. } | FirmwareWait::Time { .. } => None,
        };
        let mut state = self.state.borrow_mut();
        state.horizon = Tick(u64::MAX);
        Resume { now: ClockState::instant_of(wait), levels: [0; PIN_COUNT], adc, bits: state.bits, horizon: state.horizon }
    }
}

impl ClockState {
    /// The instant `wait` waits for.
    fn instant_of(wait: FirmwareWait) -> Tick {
        match wait {
            FirmwareWait::Digital { at } | FirmwareWait::Analog { at, .. } | FirmwareWait::Time { at } => at,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::ScriptedSolver;
    use crate::link::{AdcReading, Effect, LinkFault, PIN_COUNT, FirmwareWait, Yield};
    use crate::tick::Tick;

    /// The effects the tests write.
    struct Writes;

    impl Writes {
        /// Pad `pin` driven high at `at`.
        fn high(pin: usize, at: u64) -> Effect {
            Effect::Drive { pin, mode: 1, at: Tick(at) }
        }

        /// DAC channel 0 set to `code` at `at`.
        fn dac(code: u32, at: u64) -> Effect {
            Effect::Dac { channel: 0, code, at: Tick(at) }
        }
    }

    #[test]
    fn a_call_acts_at_its_instant_and_returns_after_call_cost() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            clock.write(|at| [Effect::Drive { pin: 0, mode: 1, at }]);
            clock.write(|at| [Effect::Drive { pin: 1, mode: 1, at }]);
            let level = clock.read_level(2);
            clock.write(|at| [Effect::Dac { channel: 0, code: u32::from(level), at }]);
            assert_eq!(clock.call(), Tick(40), "a time query acts at its instant");
            clock.read_level(2);
        });
        let first = solver.resume(0).expect("the firmware yields");
        assert_eq!(first, Yield { effects: vec![Writes::high(0, 0), Writes::high(1, 10)], wait: FirmwareWait::Digital { at: Tick(20) } });
        let mut levels = [0; PIN_COUNT];
        levels[2] = 2;
        let second = solver.resume_with(solver.resume_at(20, levels, None)).expect("the firmware yields");
        assert_eq!(second, Yield { effects: vec![Writes::dac(2, 30)], wait: FirmwareWait::Digital { at: Tick(50) } });
    }

    #[test]
    fn delay_returns_after_its_span_with_no_other_cost() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            clock.write(|at| [Effect::Drive { pin: 0, mode: 1, at }]);
            clock.delay(Tick(25));
            clock.write(|at| [Effect::Drive { pin: 0, mode: 1, at }]);
            clock.delay(Tick(0));
            clock.read_level(0);
        });
        let first = solver.resume(0).expect("the firmware yields");
        assert_eq!(first, Yield { effects: vec![Writes::high(0, 0), Writes::high(0, 35)], wait: FirmwareWait::Digital { at: Tick(45) } });
    }

    #[test]
    fn each_pass_of_the_loop_costs_loop_cost() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            clock.end_loop();
            clock.write(|at| [Effect::Drive { pin: 0, mode: 1, at }]);
            clock.end_loop();
            clock.end_loop();
            clock.read_level(0);
        });
        let first = solver.resume(0).expect("the firmware yields");
        assert_eq!(first, Yield { effects: vec![Writes::high(0, 3)], wait: FirmwareWait::Digital { at: Tick(19) } });
    }

    #[test]
    fn a_firmware_with_no_call_passes_its_horizon_by_loop_costs() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |_clock| {});
        // Passes at 3, 6, ..., 99, 102: the first time past the horizon 100 is 102.
        assert_eq!(solver.resume(0), Ok(Yield { effects: Vec::new(), wait: FirmwareWait::Time { at: Tick(102) } }));
        assert_eq!(solver.resume(102), Ok(Yield { effects: Vec::new(), wait: FirmwareWait::Time { at: Tick(204) } }));
    }

    #[test]
    fn outputs_never_stop_the_firmware_until_it_passes_its_horizon() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            for _ in 0..20 {
                clock.write(|at| [Effect::Drive { pin: 4, mode: 1, at }]);
            }
        });
        // Writes at 0, 10, ..., 100 (eleven), then the time is 110, past the horizon 100.
        let first = solver.resume(0).expect("the firmware yields");
        assert_eq!(first, Yield { effects: (0..=10).map(|k| Writes::high(4, k * 10)).collect(), wait: FirmwareWait::Time { at: Tick(110) } });
        // From 110 (horizon 210): nine writes at 110..=190, then passes at 203, 206, 209, 212.
        let second = solver.resume(110).expect("the firmware yields");
        assert_eq!(second, Yield { effects: (11..=19).map(|k| Writes::high(4, k * 10)).collect(), wait: FirmwareWait::Time { at: Tick(212) } });
    }

    #[test]
    fn an_adc_read_waits_for_the_code_of_its_channel() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            let code = clock.read_adc(2);
            clock.write(|at| [Effect::Dac { channel: 0, code, at }]);
            clock.read_level(0);
        });
        assert_eq!(solver.resume(0), Ok(Yield { effects: Vec::new(), wait: FirmwareWait::Analog { channel: 2, at: Tick(0) } }));
        let reading = Some(AdcReading { channel: 2, code: 1234 });
        let second = solver.resume_with(solver.resume_at(0, [0; PIN_COUNT], reading)).expect("the firmware yields");
        assert_eq!(second, Yield { effects: vec![Writes::dac(1234, 10)], wait: FirmwareWait::Digital { at: Tick(20) } });
    }

    #[test]
    fn a_resume_with_another_channel_or_at_another_instant_panics_the_firmware() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            clock.read_adc(2);
        });
        solver.resume(0).expect("the firmware yields");
        let other = Some(AdcReading { channel: 1, code: 5 });
        let fault = solver.resume_with(solver.resume_at(0, [0; PIN_COUNT], other));
        let message = "the firmware waits for ADC channel 2 and was resumed with channel 1".to_string();
        assert_eq!(fault, Err(LinkFault::Panicked { message, at: Tick(0) }));
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
            clock.read_level(0);
        });
        solver.resume(0).expect("the firmware yields");
        let message = "the firmware waits for tick 0 and was resumed at tick 7".to_string();
        assert_eq!(solver.resume(7), Err(LinkFault::Panicked { message, at: Tick(0) }));
    }

    #[test]
    fn the_same_script_gives_the_same_yields_bit_for_bit() {
        let mut runs = Vec::new();
        for _ in 0..3 {
            let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |clock| {
                for round in 0..40_u32 {
                    let level = clock.read_level((round % 16) as usize);
                    if level == 1 {
                        let code = clock.read_adc((round % 4) as usize);
                        clock.write(|at| [Effect::Dac { channel: 1, code, at }]);
                    }
                    clock.delay(Tick(u64::from(round) * 7));
                    clock.write(|at| [Effect::Line { text: format!("round {round}"), at }]);
                    clock.end_loop();
                }
            });
            let mut exchange = Vec::new();
            let mut answer = solver.resume(0).expect("the firmware yields");
            for _ in 0..200 {
                let resume = match answer.wait {
                    FirmwareWait::Digital { at } | FirmwareWait::Time { at } => solver.resume_at(at.0, [(at.0 % 2) as u8; PIN_COUNT], None),
                    FirmwareWait::Analog { channel, at } => solver.resume_at(at.0, [0; PIN_COUNT], Some(AdcReading { channel, code: (at.0 % 4096) as u32 })),
                };
                exchange.push(answer);
                answer = solver.resume_with(resume).expect("the firmware yields");
            }
            runs.push(exchange);
        }
        assert!(runs[0].iter().any(|answer| matches!(answer.wait, FirmwareWait::Analog { .. })), "the script reads the ADC");
        assert_eq!(runs[0], runs[1]);
        assert_eq!(runs[1], runs[2]);
    }
}
