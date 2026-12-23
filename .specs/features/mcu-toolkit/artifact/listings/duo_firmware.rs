// firmware/src/lib.rs -- o firmware inteiro. Não há `cfg`, feature nem nome de chip aqui.
#![no_std]

pub mod boards;
pub mod control;

use embedded_piperine::adc::{AdcConfig, Triggered};
use embedded_piperine::bus::{I2cConfig, UartConfig};
use embedded_piperine::hal::digital::OutputPin;
use embedded_piperine::hal::pwm::SetDutyCycle;
use embedded_piperine::io::Write;
use embedded_piperine::power_pwm::{Alignment, DeadTime, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use embedded_piperine::{Chip, Hertz, Level};
use embedded_piperine::{ProvidesGpio, ProvidesI2c, ProvidesPowerPwm, ProvidesTriggeredAdc, ProvidesUart};
use sht4x::{Precision, Sht4x};

use crate::boards::Wiring;
use crate::control::VoltageLoop;

/// A fonte de bancada: malha de tensão do buck a cada período, telemetria a cada 10 ms.
pub struct Supply;

impl Supply {
    /// O firmware pede só as capacidades que usa. Um chip que não tem uma delas não compila.
    pub fn run<C>(mut chip: C, wiring: &Wiring) -> !
    where
        C: Chip + ProvidesGpio + ProvidesPowerPwm + ProvidesTriggeredAdc + ProvidesI2c + ProvidesUart,
    {
        // PWM de potência: 200 kHz, triangular, par complementar com 50 ns de tempo morto,
        // duty novo só na virada do período.
        let modulator = PowerPwmConfig::default()
            .with_frequency(Hertz::kilo(200))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(50))
            .with_update(UpdatePoint::PeriodStart);
        let mut pwm = chip.power_pwm(wiring.timer, wiring.gate, &modulator).expect("timer e pinos do PWM");

        // ADC disparado pelo próprio timer, no centro do período: longe das bordas de chaveamento.
        let centre = pwm.trigger(PwmEvent::PeriodCentre);
        let sampling = AdcConfig::default().with_sample_time_ns(500);
        let mut sense = chip.triggered_adc(wiring.vout, centre, &sampling).expect("canal do ADC");

        let mut enable = chip.output(wiring.enable, Level::Low).expect("pino de enable");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("I2C");
        let mut port = chip.uart(wiring.uart, &UartConfig::default().with_baud(115_200)).expect("UART");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);

        let mut control = VoltageLoop::new(2482, pwm.period_counts());     // 2,0 V de 3,3 V em 12 bits
        pwm.enable_outputs();
        let _ = enable.set_high();

        let mut periods = 0_u32;
        loop {
            let code = sense.next().expect("conversão");      // bloqueia até a amostra deste período
            let duty = control.step(code);
            chip.spend_us(3);                                 // o que esta conta leva no chip (medido lá)
            let _ = pwm.leg(0).set_duty_cycle(duty);
            periods += 1;
            if periods % 2_000 == 0 {                         // a cada 10 ms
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
