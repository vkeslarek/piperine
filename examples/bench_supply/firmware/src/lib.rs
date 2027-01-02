//! The firmware of a bench supply: a voltage loop over a synchronous buck, and its telemetry. One source for the
//! simulator and the ESP32: it names capabilities, never a chip.
//!
//! The loop converts at the centre of a period, far from the switching edges. The timer raises an interrupt there, whose
//! handler sets a flag, and the loop starts the one-shot conversion as soon as it sees it: what every chip with both has.
//! The sample is late by the interrupt's latency and the loop's reaction. A chip whose timer starts its converter in
//! hardware has no such delay: a firmware for it takes `ProvidesTriggeredAdc` and `PowerPwm::trigger`.

#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod boards;
pub mod control;

use core::sync::atomic::{AtomicBool, Ordering};

use piperine_embedded::adc::{AdcConfig, OneShot};
use piperine_embedded::bus::{I2cConfig, UartConfig};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::io::Write;
use piperine_embedded::power_pwm::{Alignment, DeadTime, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use piperine_embedded::{Hertz, Level, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesUart};
use sht4x::{Precision, Sht4x};

use crate::boards::Wiring;
use crate::control::VoltageLoop;

/// Set by the interrupt at the centre of a period.
static CENTRE: AtomicBool = AtomicBool::new(false);

/// The time between two reports, in microseconds.
const REPORT_EVERY_US: u64 = 10_000;

/// The supply.
pub struct Supply;

impl Supply {
    /// Runs the supply on `chip`, wired as `wiring` says. A chip without one of the capabilities does not build.
    pub fn run<C>(mut chip: C, wiring: &Wiring) -> !
    where
        C: ProvidesGpio + ProvidesPowerPwm + ProvidesAdc + ProvidesInterrupts + ProvidesI2c + ProvidesUart,
    {
        let modulator = PowerPwmConfig::default()
            .with_frequency(Hertz::kilo(200))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(50))
            .with_update(UpdatePoint::PeriodStart);
        let mut pwm = chip.power_pwm(wiring.timer, wiring.gate, &modulator).expect("the timer and the pins of the PWM");

        let centre = InterruptSource::Pwm(pwm.trigger(PwmEvent::PeriodCentre));
        let mut sense = chip.adc(wiring.vout, &AdcConfig::default()).expect("the ADC input");

        let mut enable = chip.output(wiring.enable, Level::Low).expect("the enable of the driver");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("the I2C bus");
        let mut port = chip.uart(wiring.uart, &UartConfig::default()).expect("the serial port");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);

        let mut control = VoltageLoop::new(2482, pwm.period_counts());
        chip.interrupts().on(centre, Supply::at_centre);
        chip.interrupts().enable(centre);
        pwm.enable_outputs();
        let _ = enable.set_high();

        let mut report_at = chip.uptime_us() + REPORT_EVERY_US;
        loop {
            // The next centre, not one that passed while the loop was busy: a late conversion would fall anywhere in a period.
            CENTRE.store(false, Ordering::Release);
            while !CENTRE.load(Ordering::Acquire) {
                delay.delay_ns(100);
            }
            let code = sense.read().expect("a conversion");
            let duty = control.step(code);
            chip.spend_us(3);
            let _ = pwm.leg(0).set_duty_cycle(duty);
            if chip.uptime_us() >= report_at {
                match sensor.measure(Precision::High, &mut delay) {
                    Ok(reading) => {
                        let millidegrees = reading.temperature_milli_celsius();
                        let _ = writeln!(port, "vout={code} t={millidegrees}");
                        if millidegrees > 85_000 {
                            pwm.disable_outputs();
                        }
                    }
                    Err(_) => {
                        let _ = writeln!(port, "vout={code} t=?");
                    }
                }
                report_at = chip.uptime_us() + REPORT_EVERY_US;
            }
        }
    }

    /// The handler of the interrupt at the centre of a period.
    fn at_centre(_source: InterruptSource) {
        CENTRE.store(true, Ordering::Release);
    }
}
