//! `Mcu`, what the firmware's `setup` and `loop_once` receive: it hands out the pins and channels, each once.
//!
//! A pin or a channel that does not exist, or one taken twice, is a panic of the firmware naming it, so a run
//! fault with its message.

use std::cell::RefCell;
use std::rc::Rc;

use embedded_hal::delay::DelayNs;

use crate::channels::{AdcChannel, DacChannel, PwmPin};
use crate::clock::FirmwareClock;
use crate::digital::{FlexPin, InputPin, OutputPin, Pull};
use crate::link::{ADC_CHANNELS, DAC_CHANNELS, PIN_COUNT};
use crate::serial::{McuDelay, Serial};
use crate::tick::TimeUnit;

/// Which channels of one kind the firmware has taken.
struct ChannelTable {
    /// The kind, as a message names one channel (`GPIO`, `ADC channel`).
    kind: &'static str,
    /// The kind, as a message names several (`GPIO`, `ADC channels`).
    kinds: &'static str,
    /// One flag per channel: taken.
    taken: Vec<bool>,
}

impl ChannelTable {
    /// `count` channels of `kind` (`kinds` in the plural), none taken.
    fn new(kind: &'static str, kinds: &'static str, count: usize) -> ChannelTable {
        ChannelTable { kind, kinds, taken: vec![false; count] }
    }

    /// Takes channel `index`; one that does not exist, or one already taken, is a panic naming it.
    fn take(&mut self, index: usize) {
        let count = self.taken.len();
        let Some(taken) = self.taken.get_mut(index) else {
            panic!("{} {index} does not exist: the generic MCU has {} 0 to {}", self.kind, self.kinds, count - 1);
        };
        if *taken {
            panic!("{} {index} is taken twice: each pin and channel is taken once", self.kind);
        }
        *taken = true;
    }
}

/// The generic MCU as the firmware sees it: the source of its pins and channels.
pub struct Mcu {
    /// The firmware's clock, shared with every handle.
    clock: Rc<FirmwareClock>,
    /// The GPIO pads taken.
    gpio: ChannelTable,
    /// The ADC channels taken.
    adc: ChannelTable,
    /// The DAC channels taken.
    dac: ChannelTable,
    /// The serial line written so far, shared by every `Serial`.
    serial_line: Rc<RefCell<String>>,
}

impl Mcu {
    /// The MCU of the firmware whose clock is `clock`, every pin and channel free.
    pub fn new(clock: Rc<FirmwareClock>) -> Mcu {
        Mcu {
            clock,
            gpio: ChannelTable::new("GPIO", "GPIO", PIN_COUNT),
            adc: ChannelTable::new("ADC channel", "ADC channels", ADC_CHANNELS),
            dac: ChannelTable::new("DAC channel", "DAC channels", DAC_CHANNELS),
            serial_line: Rc::new(RefCell::new(String::new())),
        }
    }

    /// Takes GPIO `pin` as a push-pull output, driven low (a call).
    pub fn output(&mut self, pin: usize) -> OutputPin {
        self.gpio.take(pin);
        OutputPin::taken(pin, Rc::clone(&self.clock))
    }

    /// Takes GPIO `pin` as an input with `pull` (a call).
    pub fn input(&mut self, pin: usize, pull: Pull) -> InputPin {
        self.gpio.take(pin);
        InputPin::taken(pin, pull, Rc::clone(&self.clock))
    }

    /// Takes GPIO `pin` as a flexible pin, released with no pull (a call).
    pub fn flex(&mut self, pin: usize) -> FlexPin {
        self.gpio.take(pin);
        FlexPin::taken(pin, Rc::clone(&self.clock))
    }

    /// Takes GPIO `pin` as PWM at `frequency_hz`, at duty 0 (a call). A period under two ticks of the resolution
    /// panics naming the frequency and the resolution.
    pub fn pwm(&mut self, pin: usize, frequency_hz: f64) -> PwmPin {
        self.gpio.take(pin);
        PwmPin::taken(pin, frequency_hz, Rc::clone(&self.clock))
    }

    /// Takes ADC channel `channel` (a call).
    pub fn adc(&mut self, channel: usize) -> AdcChannel {
        self.adc.take(channel);
        AdcChannel::taken(channel, Rc::clone(&self.clock))
    }

    /// Takes DAC channel `channel` (a call).
    pub fn dac(&mut self, channel: usize) -> DacChannel {
        self.dac.take(channel);
        DacChannel::taken(channel, Rc::clone(&self.clock))
    }

    /// A handle on the serial port, output only (no call: the port needs no setting up). Every handle writes the
    /// same line, as writers of one port do.
    pub fn serial(&mut self) -> Serial {
        Serial::over(Rc::clone(&self.clock), Rc::clone(&self.serial_line))
    }

    /// A handle on the delays, for a driver that takes a `DelayNs` (no call).
    pub fn delay(&mut self) -> McuDelay {
        McuDelay::over(Rc::clone(&self.clock))
    }

    /// Waits `ms` milliseconds of simulated time; costs nothing else.
    pub fn delay_ms(&mut self, ms: u32) {
        self.delay().delay_ms(ms);
    }

    /// Waits `us` microseconds of simulated time; costs nothing else.
    pub fn delay_us(&mut self, us: u32) {
        self.delay().delay_us(us);
    }

    /// The firmware time in whole milliseconds since the transient started (a call).
    pub fn millis(&mut self) -> u64 {
        let at = self.clock.call();
        self.clock.timing().resolution.whole_units(at, TimeUnit::Millisecond)
    }

    /// The firmware time in whole microseconds since the transient started (a call).
    pub fn micros(&mut self) -> u64 {
        let at = self.clock.call();
        self.clock.timing().resolution.whole_units(at, TimeUnit::Microsecond)
    }

    /// The firmware time in seconds since the transient started (a call).
    pub fn now_seconds(&mut self) -> f64 {
        let at = self.clock.call();
        self.clock.timing().resolution.seconds_of(at)
    }
}

#[cfg(test)]
mod tests {
    use super::Mcu;
    use crate::digital::{PinError, Pull};
    use crate::link::{Effect, LinkFault, PIN_COUNT, FirmwareWait, Yield};
    use crate::scripted::ScriptedSolver;
    use crate::tick::Tick;
    use crate::analog::{AnalogInput, AnalogOutput};
    use crate::link::AdcReading;
    use embedded_hal::digital::{Error, ErrorKind, InputPin, OutputPin, StatefulOutputPin};
    use embedded_hal::delay::DelayNs;
    use embedded_hal::pwm::SetDutyCycle;
    use crate::digital::{InputPin as PadInput, OutputPin as PadOutput};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    /// Generic users of the `embedded-hal` traits, as a driver written for any chip is.
    struct HalUse;

    impl HalUse {
        /// Drives a pin high then low through `OutputPin`.
        fn pulse<P: OutputPin>(pin: &mut P) {
            pin.set_high().expect("a write cannot fail");
            pin.set_low().expect("a write cannot fail");
        }

        /// Toggles a pin through `StatefulOutputPin` and returns whether it is now set high.
        fn toggle<P: StatefulOutputPin>(pin: &mut P) -> bool {
            pin.toggle().expect("a toggle cannot fail");
            pin.is_set_high().expect("the set level is known")
        }

        /// Reads a pin through `InputPin`.
        fn sense<P: InputPin>(pin: &mut P) -> Result<bool, P::Error> {
            pin.is_high()
        }

        /// Sets half the duty through `SetDutyCycle`.
        fn half<P: SetDutyCycle>(pin: &mut P) {
            pin.set_duty_cycle_fraction(1, 2).expect("a duty write cannot fail");
        }

        /// Writes the largest code through `AnalogOutput`.
        fn full_scale<O: AnalogOutput>(output: &mut O) {
            let code = output.max_code();
            output.write(code).expect("the largest code is in range");
        }

        /// Waits a microsecond through `DelayNs`.
        fn pause<D: DelayNs>(delay: &mut D) {
            delay.delay_us(1);
        }

        /// Reads a code and the largest one through `AnalogInput`.
        fn convert<I: AnalogInput>(input: &mut I) -> (u16, u16) {
            (input.read().expect("an ADC read in range"), input.max_code())
        }
    }

    /// The effects the tests expect.
    struct Expect;

    impl Expect {
        /// Pad `pin` driven with `mode` at `at`.
        fn drive(pin: usize, mode: u8, at: u64) -> Effect {
            Effect::Drive { pin, mode, at: Tick(at) }
        }

        /// Pad `pin` pulled with `pull` at `at`.
        fn pull(pin: usize, pull: u8, at: u64) -> Effect {
            Effect::Pull { pin, pull, at: Tick(at) }
        }

        /// Every pad at `level`.
        fn levels(level: u8) -> [u8; PIN_COUNT] {
            [level; PIN_COUNT]
        }
    }

    #[test]
    fn handles_implement_the_embedded_hal_traits() {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut output = mcu.output(0);
            let mut input = mcu.input(1, Pull::Up);
            let mut flex = mcu.flex(2);
            flex.set_as_output();
            HalUse::pulse(&mut output);
            HalUse::pulse(&mut flex);
            let toggled = [HalUse::toggle(&mut output), HalUse::toggle(&mut flex)];
            let sensed = [HalUse::sense(&mut input), HalUse::sense(&mut flex)];
            firmware_reads.lock().expect("one writer").push((toggled, sensed));
        });
        // Taking: output low at 0, input released and pulled up at 10, flex (nothing) at 20; flex as output (low)
        // at 30; the pulses at 40, 50 and 60, 70; the toggles at 80 and 90; the first read at 100.
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            Expect::drive(0, 0, 0),
            Expect::drive(1, 2, 10),
            Expect::pull(1, 1, 10),
            Expect::drive(2, 0, 30),
            Expect::drive(0, 1, 40),
            Expect::drive(0, 0, 50),
            Expect::drive(2, 1, 60),
            Expect::drive(2, 0, 70),
            Expect::drive(0, 1, 80),
            Expect::drive(2, 1, 90),
        ];
        assert_eq!(first, Yield { effects, wait: FirmwareWait::Digital { at: Tick(100) } });
        let second = solver.resume_with(solver.resume_at(100, Expect::levels(1), None)).expect("the firmware yields");
        assert_eq!(second.wait, FirmwareWait::Digital { at: Tick(110) });
        solver.resume_with(solver.resume_at(110, Expect::levels(0), None)).expect("the firmware yields");
        assert_eq!(*reads.lock().expect("one writer"), vec![([true, true], [Ok(true), Ok(false)])]);
        let codes = Arc::new(Mutex::new(Vec::new()));
        let firmware_codes = Arc::clone(&codes);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut pwm = mcu.pwm(3, 1e7);
            let mut dac = mcu.dac(1);
            let mut adc = mcu.adc(2);
            HalUse::half(&mut pwm);
            HalUse::pause(&mut mcu.delay());
            HalUse::pause(mcu);
            HalUse::full_scale(&mut dac);
            firmware_codes.lock().expect("one writer").push(HalUse::convert(&mut adc));
        });
        // PWM at 10 MHz is 100 ticks of 1 ns: taken at duty 0 at 0; the DAC and the ADC taken at 10 and 20; half
        // the duty (32767 of 65535) at 30; two delays of 1 µs, to 2040, past the horizon 100.
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            Effect::Pwm { pin: 3, period: 100.0, duty: 0.0, at: Tick(0) },
            Effect::Pwm { pin: 3, period: 100.0, duty: 32767.0 / 65535.0, at: Tick(30) },
        ];
        assert_eq!(first, Yield { effects, wait: FirmwareWait::Time { at: Tick(1_040) } });
        assert_eq!(solver.resume(1_040), Ok(Yield { effects: Vec::new(), wait: FirmwareWait::Time { at: Tick(2_040) } }));
        // The largest DAC code of 8 bits at 2040; the read at 2050.
        let second = solver.resume(2_040).expect("the firmware yields");
        let effects = vec![Effect::Dac { channel: 1, code: 255, at: Tick(2_040) }];
        assert_eq!(second, Yield { effects, wait: FirmwareWait::Analog { channel: 2, at: Tick(2_050) } });
        let reading = Some(AdcReading { channel: 2, code: 4095 });
        solver.resume_with(solver.resume_at(2_050, Expect::levels(0), reading)).expect("the firmware yields");
        assert_eq!(*codes.lock().expect("one writer"), vec![(4095, 4095)]);
    }

    #[test]
    fn taking_a_channel_twice_or_out_of_range_panics_naming_it() {
        let cases: [(&str, fn(&mut Mcu)); 10] = [
            ("GPIO 16 does not exist: the generic MCU has GPIO 0 to 15", |mcu| drop(mcu.output(16))),
            ("GPIO 99 does not exist: the generic MCU has GPIO 0 to 15", |mcu| drop(mcu.flex(99))),
            ("GPIO 3 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.output(3);
                drop(mcu.input(3, Pull::Floating));
            }),
            ("GPIO 15 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.flex(15);
                drop(mcu.flex(15));
            }),
            ("GPIO 16 does not exist: the generic MCU has GPIO 0 to 15", |mcu| drop(mcu.pwm(16, 1e3))),
            ("GPIO 4 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.output(4);
                drop(mcu.pwm(4, 1e3));
            }),
            ("ADC channel 4 does not exist: the generic MCU has ADC channels 0 to 3", |mcu| drop(mcu.adc(4))),
            ("ADC channel 0 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.adc(0);
                drop(mcu.adc(0));
            }),
            ("DAC channel 2 does not exist: the generic MCU has DAC channels 0 to 1", |mcu| drop(mcu.dac(2))),
            ("DAC channel 1 is taken twice: each pin and channel is taken once", |mcu| {
                let _first = mcu.dac(1);
                drop(mcu.dac(1));
            }),
        ];
        for (message, take) in cases {
            let mut solver = ScriptedSolver::run_mcu(take);
            let fault = solver.resume(0).expect_err("the firmware panics");
            assert!(matches!(&fault, LinkFault::Panicked { message: said, .. } if said == message), "{message}: {fault:?}");
        }
    }

    #[test]
    fn unknown_level_reads_as_pin_error_unknown() {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut input = mcu.input(5, Pull::Floating);
            let read = [input.is_high(), input.is_low()];
            firmware_reads.lock().expect("one writer").push(read);
        });
        solver.resume(0).expect("the firmware yields");
        let mut levels = Expect::levels(0);
        levels[5] = 2;
        solver.resume_with(solver.resume_at(10, levels, None)).expect("the firmware yields");
        solver.resume_with(solver.resume_at(20, levels, None)).expect("the firmware yields");
        let unknown = PinError::Unknown { pin: 5 };
        assert_eq!(*reads.lock().expect("one writer"), vec![[Err(unknown), Err(unknown)]]);
        assert_eq!(unknown.kind(), ErrorKind::Other);
        assert_eq!(unknown.to_string(), "the level of GPIO 5 is unknown (X or Z)");
    }

    /// A guard that writes pad 0 low and reads pad 1 when dropped, then raises its flag: an RAII guard over pins.
    struct LowOnDrop {
        /// The pad it writes.
        pin: PadOutput,
        /// The pad it reads.
        input: PadInput,
        /// Raised once both calls returned.
        done: Arc<AtomicBool>,
    }

    impl Drop for LowOnDrop {
        /// Writes pad 0 low, reads pad 1, then raises the flag.
        fn drop(&mut self) {
            self.pin.set_low().expect("a write cannot fail");
            let _ = self.input.is_high();
            self.done.store(true, Ordering::SeqCst);
        }
    }

    impl LowOnDrop {
        /// The guard over pads 0 and 1 of `mcu`.
        fn over(mcu: &mut Mcu, done: Arc<AtomicBool>) -> LowOnDrop {
            LowOnDrop { pin: mcu.output(0), input: mcu.input(1, Pull::Floating), done }
        }
    }

    #[test]
    fn a_hal_call_in_a_destructor_during_the_stop_neither_blocks_nor_aborts() {
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let _guard = LowOnDrop::over(mcu, firmware_done);
            loop {
                mcu.delay_us(1);
            }
        });
        // Pads 0 and 1 are taken at 0 and 10; the delay passes the horizon: the firmware parks at 1020.
        assert_eq!(solver.resume(0).map(|answer| answer.wait), Ok(FirmwareWait::Time { at: Tick(1_020) }));
        drop(solver);
        assert!(done.load(Ordering::SeqCst), "the stop unwound the guard, whose calls returned, and the thread was joined");
    }

    #[test]
    fn a_panic_keeps_its_tick_when_destructors_call_the_hal() {
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let _guard = LowOnDrop::over(mcu, firmware_done);
            mcu.delay_ns(30);
            panic!("boom at 50");
        });
        // The unwinding firmware's guard still reaches the circuit: its write at 50, then its read waits at 60.
        let unwinding = solver.resume(0).expect("the guard's read yields");
        assert_eq!(unwinding.wait, FirmwareWait::Digital { at: Tick(60) });
        assert_eq!(unwinding.effects.last(), Some(&Expect::drive(0, 0, 50)), "the guard's write is delivered");
        assert_eq!(solver.resume(60), Err(LinkFault::Panicked { message: "boom at 50".to_string(), at: Tick(50) }));
        assert!(done.load(Ordering::SeqCst), "the guard's calls returned during the unwind");
    }

    #[test]
    fn delay_ms_then_millis_reads_the_delay_back_at_an_odd_resolution() {
        // At 1127 fs per tick, 1127 ms is the tick 10^12 exactly: the float conversions read 1126 there.
        let resolution = crate::tick::TickLength::new(1.127e-12).expect("1.127 ps is a resolution");
        let params = crate::tick::TimingParams { call_cost: 10e-9, loop_cost: 3e-9, lookahead: 100e-9, watchdog: 30.0 };
        let timing = crate::tick::FirmwareTiming::of(resolution, params).expect("the timing runs");
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run(timing, move |clock| {
            let mut mcu = Mcu::new(std::rc::Rc::clone(clock));
            mcu.delay_ms(1_127);
            let millis = mcu.millis();
            firmware_reads.lock().expect("one thread").push(millis);
            loop {
                mcu.delay_us(1);
            }
        });
        assert_eq!(solver.resume(0).map(|answer| answer.wait), Ok(FirmwareWait::Time { at: Tick(1_000_000_000_000) }));
        solver.resume(1_000_000_000_000).expect("the firmware delays again");
        assert_eq!(*reads.lock().expect("one thread"), vec![1_127]);
    }

    /// A guard that reads ADC channel 0 when dropped: a destructor whose read the device may answer wrongly.
    struct ReadOnDrop {
        /// ADC channel 0.
        adc: crate::channels::AdcChannel,
    }

    impl Drop for ReadOnDrop {
        /// Reads ADC channel 0.
        fn drop(&mut self) {
            let _ = self.adc.read();
        }
    }

    #[test]
    fn a_wrong_answer_to_a_read_while_a_panic_unwinds_releases_the_port() {
        // A read in a destructor, answered at a later tick, with no code, or with a code above the range: each would
        // panic a firmware that is not unwinding; here each releases the port, and the first panic is the fault.
        let wrong_answers = [
            (11, Some(AdcReading { channel: 0, code: 5 })),
            (10, None),
            (10, Some(AdcReading { channel: 0, code: 70_000 })),
        ];
        for (now, adc) in wrong_answers {
            let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| {
                let _guard = ReadOnDrop { adc: mcu.adc(0) };
                panic!("boom at 10");
            });
            assert_eq!(solver.resume(0).map(|answer| answer.wait), Ok(FirmwareWait::Analog { channel: 0, at: Tick(10) }));
            let answer = solver.resume_with(solver.resume_at(now, [0; PIN_COUNT], adc));
            assert_eq!(answer, Err(LinkFault::Panicked { message: "boom at 10".to_string(), at: Tick(10) }), "answered at {now} with {adc:?}");
        }
    }

    #[test]
    fn a_stop_while_a_panic_unwinds_releases_the_port_without_aborting() {
        let done = Arc::new(AtomicBool::new(false));
        let firmware_done = Arc::clone(&done);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let _guard = LowOnDrop::over(mcu, firmware_done);
            panic!("boom at 20");
        });
        // The guard's read waits at 30, during the unwind; the device stops the firmware there.
        assert_eq!(solver.resume(0).map(|answer| answer.wait), Ok(FirmwareWait::Digital { at: Tick(30) }));
        drop(solver);
        assert!(done.load(Ordering::SeqCst), "the stop released the port, the read returned and the thread was joined");
    }

    #[test]
    fn a_panic_the_firmware_catches_leaves_its_calls_real() {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let firmware_reads = Arc::clone(&reads);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut led = mcu.output(2);
            led.set_high().expect("a write cannot fail");
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _guard = LowOnDrop::over(mcu, Arc::new(AtomicBool::new(false)));
                panic!("a driver call failed");
            }));
            assert!(caught.is_err(), "the panic was caught");
            let mut input = mcu.input(3, Pull::Floating);
            firmware_reads.lock().expect("one thread").push(input.is_high().expect("the level is known"));
            loop {
                mcu.delay_us(1);
            }
        });
        // Pad 2 taken at 0 and driven high at 10; the guard takes pads 0 and 1 at 20 and 30, the panic is at 40.
        let guard = solver.resume(0).expect("the guard's read yields");
        assert_eq!(guard.wait, FirmwareWait::Digital { at: Tick(50) }, "the guard reads the circuit during the unwind");
        assert_eq!(guard.effects.last(), Some(&Expect::drive(0, 0, 40)), "the guard's write reaches the circuit");
        // After the catch: pad 3 taken at 60, read at 70 against the levels the solver gives.
        let read = solver.resume_with(solver.resume_at(50, Expect::levels(1), None)).expect("the firmware's read yields");
        assert_eq!(read.wait, FirmwareWait::Digital { at: Tick(70) });
        let parked = solver.resume_with(solver.resume_at(70, Expect::levels(1), None)).expect("the firmware delays");
        assert_eq!(parked.wait, FirmwareWait::Time { at: Tick(1_080) }, "the horizon is the solver's, so the delay yields at its end");
        assert_eq!(*reads.lock().expect("one thread"), vec![true], "the read after the catch is the circuit's level");
    }

    #[test]
    fn flex_pin_modes_map_to_drive_and_pull_codes() {
        let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| {
            let mut flex = mcu.flex(7);
            flex.set_as_input(Pull::Down);
            flex.set_high().expect("a write cannot fail");
            flex.set_as_output();
            flex.set_low().expect("a write cannot fail");
            flex.set_as_open_drain();
            flex.set_high().expect("a write cannot fail");
            flex.release();
            flex.set_as_input(Pull::Up);
            flex.set_as_input(Pull::Floating);
            flex.set_as_open_drain();
            flex.set_low().expect("a write cannot fail");
            flex.is_high().expect("the level is known");
        });
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            // Input with a pull-down: released, pull 2.
            Expect::drive(7, 2, 10),
            Expect::pull(7, 2, 10),
            // A level set while released is kept (the call at 20 writes nothing); as an output it drives it.
            Expect::drive(7, 1, 30),
            Expect::drive(7, 0, 40),
            // Open drain at low drives low; at high it releases.
            Expect::drive(7, 0, 50),
            Expect::drive(7, 2, 60),
            // Released; then inputs pulled up and floating.
            Expect::drive(7, 2, 70),
            Expect::drive(7, 2, 80),
            Expect::pull(7, 1, 80),
            Expect::drive(7, 2, 90),
            Expect::pull(7, 0, 90),
            // Open drain with the level high is released; the call ends at 110, past the horizon 100.
            Expect::drive(7, 2, 100),
        ];
        assert_eq!(first, Yield { effects, wait: FirmwareWait::Time { at: Tick(110) } });
        // Open drain at low drives low.
        let second = solver.resume(110).expect("the firmware yields");
        assert_eq!(second, Yield { effects: vec![Expect::drive(7, 0, 110)], wait: FirmwareWait::Digital { at: Tick(120) } });
    }
}
