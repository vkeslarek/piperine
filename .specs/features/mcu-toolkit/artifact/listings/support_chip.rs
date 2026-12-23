// piperine-embedded-esp32/src/lib.rs -- o "impl X for Y" do chip real
#![no_std]

pub mod description;                 // dados puros: compila em qualquer host, o simulador também lê

#[cfg(feature = "chip")]
mod adc;
#[cfg(feature = "chip")]
mod power_pwm;

/// O ESP32 como um `Chip`. Tipo local: por isso pode receber os traits do piperine-embedded.
#[cfg(feature = "chip")]
pub struct Esp32 {
    peripherals: esp_hal::peripherals::Peripherals,
    taken: Taken,
}

#[cfg(feature = "chip")]
impl piperine_embedded::Chip for Esp32 {
    type Native = esp_hal::peripherals::Peripherals;
    type Delay = esp_hal::delay::Delay;                 // já implementa DelayNs: nenhum impl a escrever

    fn description(&self) -> &'static piperine_embedded::ChipDescription {
        &description::ESP32_WROOM_32E
    }

    fn delay(&mut self) -> Self::Delay {
        esp_hal::delay::Delay::new()
    }

    fn uptime_us(&self) -> u64 {
        esp_hal::time::Instant::now().duration_since_epoch().as_micros()
    }

    fn native(&mut self) -> &mut Self::Native {
        &mut self.peripherals
    }
}

#[cfg(feature = "chip")]
impl piperine_embedded::ProvidesI2c for Esp32 {
    type I2c = esp_hal::i2c::master::I2c<'static, esp_hal::Blocking>;   // o tipo do esp-hal, direto

    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<Self::I2c, ConfigError> {
        let instance = self.taken.i2c(pins.bus)?;                       // I2C0 ou I2C1, uma vez só
        let native = esp_hal::i2c::master::Config::default().with_frequency(config.frequency.into());
        Ok(esp_hal::i2c::master::I2c::new(instance, native)
            .map_err(ConfigError::from_native)?
            .with_sda(self.taken.pin(pins.sda)?)
            .with_scl(self.taken.pin(pins.scl)?))
    }
}

#[cfg(feature = "chip")]
impl piperine_embedded::ProvidesPowerPwm for Esp32 {
    type PowerPwm = power_pwm::Esp32PowerPwm<'static>;   // tipo local sobre McPwm + LinkedPins + DeadTimeCfg

    fn power_pwm(&mut self, timer: TimerId, pins: LegPins, config: &PowerPwmConfig)
        -> Result<Self::PowerPwm, ConfigError>
    {
        power_pwm::Esp32PowerPwm::new(&mut self.taken, timer, pins, config)
    }
}

// O ESP32 clássico não ganha `impl ProvidesBreakInput`: o MCPWM do esp-hal 1.3.0 documenta a detecção
// de falha como "Not yet implemented". Um firmware que peça essa capacidade não compila para Esp32.
