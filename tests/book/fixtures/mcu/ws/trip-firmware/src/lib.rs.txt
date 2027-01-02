//! Holds a duty of a half on one leg of a power PWM, and says when the stage tripped.
#![no_std]
#![forbid(unsafe_code)]

use core::fmt::Write;

use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::power_pwm::{Alignment, BreakConfig, BreakInput, DeadTime, LegPins, PowerPwm, PowerPwmConfig, UpdatePoint};
use piperine_embedded::{Hertz, Level, PinId, ProvidesBreakInput, ProvidesPowerPwm, TimerId};

/// What of the chip the stage uses.
pub struct Wiring {
    /// The timer of the legs.
    pub timer: TimerId,
    /// The two gate commands of the leg.
    pub gate: LegPins,
    /// The pin the comparator drives.
    pub overcurrent: PinId,
}

/// The stage and its trip.
pub struct Trip;

impl Trip {
    /// Switches the leg on `chip` for ever, and writes a line to `port` at each trip it finds.
    pub fn run<C: ProvidesPowerPwm + ProvidesBreakInput>(mut chip: C, wiring: &Wiring, mut port: impl Write) -> ! {
        let modulator = PowerPwmConfig::default()
            .with_frequency(Hertz::kilo(200))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(50))
            .with_update(UpdatePoint::PeriodStart);
        let mut pwm = chip.power_pwm(wiring.timer, wiring.gate, &modulator).expect("the timer and the pins of the PWM");
        let trip = BreakConfig::at(wiring.overcurrent).with_active(Level::High).with_filter_ns(200);
        chip.break_input(&mut pwm, &trip).expect("the break pin");
        let half = pwm.period_counts() / 2;
        let _ = pwm.leg(0).set_duty_cycle(half as u16);
        pwm.enable_outputs();
        let mut delay = chip.delay();
        loop {
            delay.delay_us(10);
            if pwm.tripped() {
                let _ = writeln!(port, "tripped");
                pwm.clear();
            }
        }
    }
}
