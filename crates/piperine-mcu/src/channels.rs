//! The converter and PWM handles of the generic MCU: an ADC channel (`AnalogInput`), a DAC channel
//! (`AnalogOutput`) and a PWM pin (`embedded_hal::pwm::SetDutyCycle`).
//!
//! A read of an ADC channel stops the firmware until the device answers with the channel's code at the read's
//! instant; a DAC or PWM write is an output, buffered at its instant. A PWM pin is a GPIO pad whose edges the
//! device commits: high at `t + round(k·period)`, low at `t + round((k + duty)·period)`, from the write at `t`
//! until the next write to the pad.

use piperine_abi::seconds::Seconds;
use std::convert::Infallible;
use std::rc::Rc;

use embedded_hal::pwm::{ErrorType, SetDutyCycle};

use crate::analog::{AnalogChannelError, AnalogInput, AnalogOutput};
use crate::clock::FirmwareClock;
use crate::link::Effect;

/// The largest code of a converter of `bits` bits, from 1 to 16; another width is a panic naming the converter.
struct ConverterRange;

impl ConverterRange {
    /// `2^bits − 1`.
    fn max_code(converter: &str, bits: u8) -> u16 {
        if !(1..=16).contains(&bits) {
            panic!("the {converter} has {bits} bits; the generic MCU's converters have 1 to 16");
        }
        ((1_u32 << bits) - 1) as u16
    }
}

/// One ADC channel: reads the code of its pin's voltage at the read's instant.
pub struct AdcChannel {
    /// The channel's index.
    channel: usize,
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
}

impl AdcChannel {
    /// Takes ADC channel `channel` (one call, which writes nothing).
    pub(crate) fn taken(channel: usize, clock: Rc<FirmwareClock>) -> AdcChannel {
        clock.call();
        AdcChannel { channel, clock }
    }
}

impl AnalogInput for AdcChannel {
    /// The channel's code at the read's instant (a call that waits for the device). A code above the range is
    /// a panic naming the channel: the device answered outside its own converter.
    fn read(&mut self) -> Result<u16, AnalogChannelError> {
        let max_code = self.max_code();
        let code = self.clock.read_adc(self.channel);
        if code > u32::from(max_code) {
            self.clock.misanswered(format!("ADC channel {} was answered with the code {code}, above its largest code {max_code}", self.channel));
            return Ok(0);
        }
        Ok(code as u16)
    }

    /// `2^adc_bits − 1`.
    fn max_code(&self) -> u16 {
        ConverterRange::max_code("ADC", self.clock.bits().adc)
    }
}

/// One DAC channel: sets its pin's source from a code.
pub struct DacChannel {
    /// The channel's index.
    channel: usize,
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
}

impl DacChannel {
    /// Takes DAC channel `channel` (one call, which writes nothing: the channel holds code 0 until written).
    pub(crate) fn taken(channel: usize, clock: Rc<FirmwareClock>) -> DacChannel {
        clock.call();
        DacChannel { channel, clock }
    }
}

impl AnalogOutput for DacChannel {
    /// Sets the code at the call's instant. A code above `2^dac_bits − 1` is `AnalogChannelError::OutOfRange`:
    /// nothing is written and no time passes.
    fn write(&mut self, code: u16) -> Result<(), AnalogChannelError> {
        let max_code = self.max_code();
        if code > max_code {
            return Err(AnalogChannelError::OutOfRange { code, max_code });
        }
        let channel = self.channel;
        self.clock.write(|at| [Effect::Dac { channel, code: u32::from(code), at }]);
        Ok(())
    }

    /// `2^dac_bits − 1`.
    fn max_code(&self) -> u16 {
        ConverterRange::max_code("DAC", self.clock.bits().dac)
    }
}

/// A GPIO pad run as PWM: a duty of `u` over `max_duty_cycle()` at a fixed frequency.
pub struct PwmPin {
    /// The pad.
    pin: usize,
    /// The period in ticks, not rounded: `1 / (frequency · resolution)`, at least two.
    period: f64,
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
}

impl PwmPin {
    /// Takes pad `pin` as PWM at `frequency_hz`, at duty 0 (one call: the pad goes low). A period under two ticks
    /// of the resolution, or a frequency not finite or not positive, is a panic naming the frequency and the
    /// resolution.
    pub(crate) fn taken(pin: usize, frequency_hz: f64, clock: Rc<FirmwareClock>) -> PwmPin {
        let resolution = clock.timing().resolution.seconds_per_tick();
        let period = 1.0 / (frequency_hz * resolution);
        if !(frequency_hz.is_finite() && frequency_hz > 0.0 && period >= 2.0) {
            panic!(
                "the PWM frequency {frequency_hz:e} Hz on GPIO {pin} is a period of {period:.3} ticks of the resolution {resolution}; a period takes at least two ticks"
            , resolution = Seconds(resolution));
        }
        // `u64::MAX as f64` is 2^64, itself past the tick range; the period is no NaN (at least two, above).
        if period >= u64::MAX as f64 {
            panic!(
                "the PWM frequency {frequency_hz:e} Hz on GPIO {pin} is a period of {period:e} ticks of the resolution {resolution}; a period takes at most {} ticks",
                u64::MAX
            , resolution = Seconds(resolution));
        }
        let pwm = PwmPin { pin, period, clock };
        pwm.write_duty(0);
        pwm
    }

    /// Writes the wave of `duty` from the call's instant.
    fn write_duty(&self, duty: u16) {
        let (pin, period) = (self.pin, self.period);
        let duty = f64::from(duty) / f64::from(u16::MAX);
        self.clock.write(|at| [Effect::Pwm { pin, period, duty, at }]);
    }
}

impl ErrorType for PwmPin {
    /// A duty write cannot fail: every `u16` is a duty.
    type Error = Infallible;
}

impl SetDutyCycle for PwmPin {
    /// `u16::MAX`: a duty is `u / 65535`.
    fn max_duty_cycle(&self) -> u16 {
        u16::MAX
    }

    /// Sets the duty from the call's instant; 0 holds the pad low and `max_duty_cycle()` holds it high.
    fn set_duty_cycle(&mut self, duty: u16) -> Result<(), Infallible> {
        self.write_duty(duty);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::analog::{AnalogChannelError, AnalogOutput};
    use crate::link::{Effect, LinkFault, FirmwareWait, Yield};
    use crate::mcu::Mcu;
    use crate::scripted::ScriptedSolver;
    use crate::tick::Tick;
    use embedded_hal::pwm::SetDutyCycle;
    use std::sync::{Arc, Mutex};

    #[test]
    fn dac_code_above_range_is_out_of_range_and_changes_nothing() {
        let results = Arc::new(Mutex::new(Vec::new()));
        let firmware_results = Arc::clone(&results);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut dac = mcu.dac(0);
            let refused = dac.write(256);
            let accepted = dac.write(255);
            let refused_again = dac.write(u16::MAX);
            firmware_results.lock().expect("one writer").push([refused, accepted, refused_again]);
            mcu.flex(0).release();
        });
        // Taken at 0; the refused write costs nothing, so the accepted one acts at 10; the flex pin is taken at
        // 20 and released at 30; then passes of the loop from 40 to 103, past the horizon 100.
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![Effect::Dac { channel: 0, code: 255, at: Tick(10) }, Effect::Drive { pin: 0, mode: 2, at: Tick(30) }];
        assert_eq!(first, Yield { effects, wait: FirmwareWait::Time { at: Tick(103) } });
        let out_of_range = |code| Err(AnalogChannelError::OutOfRange { code, max_code: 255 });
        assert_eq!(*results.lock().expect("one writer"), vec![[out_of_range(256), Ok(()), out_of_range(u16::MAX)]]);
    }

    #[test]
    fn pwm_period_past_the_tick_range_panics_naming_it() {
        // 1 ns per tick: 1e-11 Hz is a period of 1e20 ticks, past u64::MAX; 1e-300 Hz an infinite one.
        for (frequency, period) in [(1e-11, "1e20"), (1e-300, "inf")] {
            let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| drop(mcu.pwm(4, frequency)));
            let fault = solver.resume(0).expect_err("the firmware panics");
            let message = format!(
                "the PWM frequency {frequency:e} Hz on GPIO 4 is a period of {period} ticks of the resolution 1 ns; a period takes at most {} ticks",
                u64::MAX
            );
            assert_eq!(fault, LinkFault::Panicked { message, at: Tick(0) });
        }
        // 1e-10 Hz is 1e19 ticks: in range, it runs.
        let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| drop(mcu.pwm(4, 1e-10)));
        let first = solver.resume(0).expect("1e19 ticks are a period");
        assert_eq!(first.effects, vec![Effect::Pwm { pin: 4, period: 1e19, duty: 0.0, at: Tick(0) }]);
    }

    #[test]
    fn pwm_period_under_two_ticks_panics_naming_it() {
        // 1 ns per tick: 600 MHz is a period of 1.67 ticks.
        let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| drop(mcu.pwm(4, 6e8)));
        let fault = solver.resume(0).expect_err("the firmware panics");
        let message = "the PWM frequency 6e8 Hz on GPIO 4 is a period of 1.667 ticks of the resolution 1 ns; a period takes at least two ticks";
        assert_eq!(fault, LinkFault::Panicked { message: message.to_string(), at: Tick(0) });
        // 500 MHz is exactly two ticks: it runs.
        let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| {
            let mut pwm = mcu.pwm(4, 5e8);
            pwm.set_duty_cycle_fully_on().expect("a duty write cannot fail");
        });
        let first = solver.resume(0).expect("two ticks are a period");
        let effects = vec![Effect::Pwm { pin: 4, period: 2.0, duty: 0.0, at: Tick(0) }, Effect::Pwm { pin: 4, period: 2.0, duty: 1.0, at: Tick(10) }];
        assert_eq!(first.effects, effects);
        for frequency in [0.0, -1e3, f64::NAN, f64::INFINITY] {
            let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| drop(mcu.pwm(4, frequency)));
            let fault = solver.resume(0).expect_err("the firmware panics");
            assert!(matches!(&fault, LinkFault::Panicked { message, .. } if message.contains("a period takes at least two ticks")), "{frequency}: {fault:?}");
        }
    }
}
