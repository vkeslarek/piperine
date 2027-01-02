//! The regulator of the supply: it samples the output, computes, and sets the pulse of the switch.
#![no_std]
#![forbid(unsafe_code)]

pub mod control;

use piperine_embedded::adc::{AdcConfig, OneShot};
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::timer::PeriodicTimer;
use piperine_embedded::{AdcPin, Duration, Hertz, PinId, ProvidesAdc, ProvidesPwm, ProvidesTimer, PwmConfig, TimerId};

use crate::control::Pid;

/// What of the chip the regulator uses.
pub struct Wiring {
    /// The pin of the gate command.
    pub gate: PinId,
    /// The timer that makes the pulse.
    pub modulator: TimerId,
    /// The pin that reads the output, through its divider.
    pub vout: AdcPin,
    /// The timer of the loop.
    pub tick: TimerId,
}

/// The regulator.
pub struct Regulator;

impl Regulator {
    /// Regulates on `chip`, wired as `wiring` says, for ever.
    pub fn run<C: ProvidesPwm + ProvidesAdc + ProvidesTimer>(mut chip: C, wiring: &Wiring) -> ! {
        let switching = PwmConfig::default().with_frequency(Hertz::kilo(500));
        let mut gate = chip.pwm(wiring.modulator, wiring.gate, &switching).expect("the PWM pin");
        let mut sense = chip.adc(wiring.vout, &AdcConfig::default()).expect("the ADC input");
        let mut tick = chip.timer(wiring.tick, Duration::microseconds(2)).expect("the timer of the loop");
        let goal = sense.max_code() / 2 + 1;
        let mut aim = 0;
        let mut control = Pid::new(aim, gate.max_duty_cycle(), 1);
        loop {
            tick.wait();
            let code = sense.read().expect("a conversion");
            aim = (aim + 256).min(goal);
            control.aim(aim);
            let duty = control.step(code);
            chip.spend_us(1);
            let _ = gate.set_duty_cycle(duty);
        }
    }
}
