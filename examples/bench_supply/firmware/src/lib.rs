//! The firmware of a bench supply: a voltage loop closed at each period of a synchronous buck, and its telemetry. One
//! source for the simulator and the ESP32: it names capabilities, never a chip.

#![no_std]
#![deny(missing_docs)]

pub mod boards;
pub mod control;
mod sampler;

use piperine_embedded::adc::AdcConfig;
use piperine_embedded::bus::{I2cConfig, UartConfig};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::io::Write;
use piperine_embedded::power_pwm::{Alignment, DeadTime, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use piperine_embedded::{Hertz, Level, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesUart};
use sht4x::{Precision, Sht4x};

use crate::boards::Wiring;
use crate::control::VoltageLoop;
use crate::sampler::Sampler;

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

        // The timer raises an interrupt at the centre of each period, far from the switching edges, and its handler starts
        // the conversion: what every chip with both has. It is late by the interrupt's latency (`sampler`).
        let centre = InterruptSource::Pwm(pwm.trigger(PwmEvent::PeriodCentre));
        let mut sense = chip.adc(wiring.vout, &AdcConfig::default()).expect("the ADC input");

        let mut enable = chip.output(wiring.enable, Level::Low).expect("the enable of the driver");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("the I2C bus");
        let mut port = chip.uart(wiring.uart, &UartConfig::default()).expect("the serial port");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);

        let mut control = VoltageLoop::new(2482, pwm.period_counts());
        // SAFETY: `sense` lives in this function, which never returns, and is not named again.
        unsafe { Sampler::start(&mut chip, centre, &mut sense) };
        pwm.enable_outputs();
        let _ = enable.set_high();

        let mut reports = 0_u32;
        loop {
            let Some(code) = Sampler::take() else {
                delay.delay_ns(500);
                continue;
            };
            let duty = control.step(code);
            chip.spend_us(3);
            let _ = pwm.leg(0).set_duty_cycle(duty);
            // Every 2000 periods, 10 ms.
            if Sampler::periods() / 2_000 > reports {
                reports = Sampler::periods() / 2_000;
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
            }
        }
    }
}
