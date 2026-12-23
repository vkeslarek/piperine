// app/src/lib.rs
#![no_std]

use embedded_hal::delay::DelayNs;
use embedded_hal::digital::OutputPin;
use embedded_hal::i2c::I2c;
use embedded_hal::pwm::SetDutyCycle;
use embedded_io::Write;
use piperine_mcu::analog::AnalogInput;
use piperine_mcu::cost::Cost;
use sht4x::{Precision, Sht4x};          // crates.io, sem mudar uma linha

/// A malha de tensão do buck: um passo por período de PWM.
pub struct BuckLoop<Pwm, Sense, Enable> {
    pwm: Pwm,
    sense: Sense,
    enable: Enable,
    target: u16,       // código do ADC do setpoint
    integral: i32,
}

impl<Pwm: SetDutyCycle, Sense: AnalogInput, Enable: OutputPin> BuckLoop<Pwm, Sense, Enable> {
    const KP: i32 = 6;
    const KI: i32 = 1;
    const SHIFT: u32 = 4;

    pub fn new(pwm: Pwm, sense: Sense, mut enable: Enable, target: u16) -> Self {
        let _ = enable.set_high();
        BuckLoop { pwm, sense, enable, target, integral: 0 }
    }

    /// Lê a amostra que o timer disparou no centro do t_on e escreve o duty do próximo período.
    pub fn step(&mut self) -> Result<u16, Sense::Error> {
        let code = self.sense.read()?;
        let error = i32::from(self.target) - i32::from(code);
        let max = i32::from(self.pwm.max_duty_cycle());
        self.integral = (self.integral + error).clamp(-(max << Self::SHIFT), max << Self::SHIFT);
        let duty = (Self::KP * error + Self::KI * self.integral) >> Self::SHIFT;
        Cost::spend_us(3);                       // o que esta conta leva no chip; no chip compila para nada
        let _ = self.pwm.set_duty_cycle(duty.clamp(0, max * 9 / 10) as u16);
        Ok(code)
    }

    /// Desliga o estágio de potência.
    pub fn shut_down(&mut self) {
        let _ = self.pwm.set_duty_cycle_fully_off();
        let _ = self.enable.set_low();
    }
}

/// A telemetria: temperatura do dissipador por I2C, uma linha por leitura na serial.
pub struct Telemetry<Bus: I2c, Delay, Port> {
    sensor: Sht4x<Bus, Delay>,
    delay: Delay,
    port: Port,
}

impl<Bus: I2c, Delay: DelayNs, Port: Write> Telemetry<Bus, Delay, Port> {
    pub fn new(bus: Bus, delay: Delay, port: Port) -> Self {
        Telemetry { sensor: Sht4x::new(bus), delay, port }
    }

    /// Mede e imprime; devolve a temperatura em miligraus Celsius, ou `None` se o sensor não respondeu.
    pub fn report(&mut self, vout_code: u16) -> Option<i32> {
        match self.sensor.measure(Precision::High, &mut self.delay) {
            Ok(measurement) => {
                let millidegrees = measurement.temperature_milli_celsius();
                let _ = writeln!(self.port, "vout={vout_code} t={millidegrees}");
                Some(millidegrees)
            }
            Err(_) => {
                let _ = writeln!(self.port, "vout={vout_code} t=?");
                None
            }
        }
    }
}
