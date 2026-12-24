//! The fixture library `mcu_buck`: the control of a synchronous buck: a power PWM with a dead time and a break input, its ADC triggered at the centre.
//!
//! Pads 1 and 2 are the gates, pad 3 the break, ADC input 0 half the output. Pads 4 and 5 are read once, at 10 µs: with 4
//! high the PWM has no dead time, with 5 high it has a fixed duty of a half and no loop.

use std::fmt::Write;

use piperine_embedded::adc::{AdcConfig, TriggeredAdc};
use piperine_embedded::chip::{ProvidesBreakInput, ProvidesGpio, ProvidesPowerPwm, ProvidesTriggeredAdc};
use piperine_embedded::configuration::{Hertz, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::InputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::power_pwm::{Alignment, BreakConfig, DeadTime, LegPins, PowerPwm, PowerPwmConfig, PwmEvent};
use piperine_mcu::drivers::power_pwm::SimulatedPowerPwm;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use piperine_mcu_fixtures::firmwares::FixtureChip;

/// The firmware of the library.
struct BuckControl;

impl BuckControl {
    /// The periods of the soft start, each adding `SOFT_STEP` to the duty: 240 counts of 500, under the duty of the set point.
    const SOFT_PERIODS: u32 = 60;
    /// The counts of duty of one period of the soft start.
    const SOFT_STEP: u16 = 4;
    /// The set point, in the 8 high bits of a code.
    const TARGET: u16 = 96;
    /// The periods between two corrections of the duty, 160 us: more than one swing of the output filter, 136 us. Corrected
    /// within a swing, the duty would follow it and keep it going.
    const CORRECTED_EACH: u32 = 32;
    /// The periods between two lines of the console.
    const PRINTED_EACH: u32 = 8;

    /// Whether strap `pin` is high.
    fn strap(chip: &mut Simulated, pin: u8) -> bool {
        let mut strap = chip.input(PinId(pin), Pull::Down).expect("the strap is an input");
        strap.is_high().expect("the strap is tied")
    }

    /// The duty after a reading of `code` in period `period`, the first being 0, at duty `duty`. A correction is one count for
    /// each step of the 8 high bits: 10 mV for 26 mV of error, so it never passes the set point.
    fn corrected(duty: u16, code: u16, period: u32) -> u16 {
        if period < BuckControl::SOFT_PERIODS {
            return duty + BuckControl::SOFT_STEP;
        }
        if period % BuckControl::CORRECTED_EACH != BuckControl::CORRECTED_EACH - 1 {
            return duty;
        }
        (duty + BuckControl::TARGET).saturating_sub(code >> 4)
    }

    /// The loop: at each period's centre a code, and from it the duty of the next period. Every eighth code
    /// is printed.
    fn regulate(mut chip: Simulated, mut pwm: SimulatedPowerPwm) -> ! {
        let config = AdcConfig::default().with_sample_time_ns(200);
        let trigger = pwm.trigger(PwmEvent::PeriodCentre);
        let mut adc = chip.triggered_adc(FixtureChip::DESCRIPTION.adc_pin(0), trigger, &config).expect("pin 0 is an ADC input");
        let mut console = chip.console();
        let (mut duty, mut period) = (0, 0u32);
        pwm.enable_outputs();
        loop {
            let code = adc.next().expect("a conversion gives a code");
            duty = BuckControl::corrected(duty, code, period);
            pwm.leg(0).set_duty_cycle(duty).expect("the duty is in range");
            if period.is_multiple_of(BuckControl::PRINTED_EACH) {
                writeln!(console, "code={code}").expect("a line is written");
            }
            period = period.wrapping_add(1);
        }
    }
}

impl SimulatedFirmware for BuckControl {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn run(mut chip: Simulated) -> ! {
        chip.delay_us(10);
        let (no_dead_time, fixed_duty) = (BuckControl::strap(&mut chip, 4), BuckControl::strap(&mut chip, 5));
        let config = PowerPwmConfig::default()
            .with_frequency(Hertz::kilo(200))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(if no_dead_time { 0 } else { 50 }));
        let gates = LegPins { high: PinId(1), low: PinId(2) };
        let mut pwm = chip.power_pwm(FixtureChip::DESCRIPTION.power_timer(0), gates, &config).expect("pads 1 and 2 are a leg");
        chip.break_input(&mut pwm, &BreakConfig::at(PinId(3))).expect("pad 3 is an input");
        if !fixed_duty {
            BuckControl::regulate(chip, pwm);
        }
        pwm.leg(0).set_duty_cycle_percent(50).expect("a half is a duty");
        pwm.enable_outputs();
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BuckControl>()
}
