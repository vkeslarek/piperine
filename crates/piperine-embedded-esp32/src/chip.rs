//! The ESP32 as a `Chip`: a type of this crate, so that it can have the capabilities of `piperine-embedded`. It gives GPIO,
//! I2C, UART, a one-shot ADC, a power PWM and the interrupts of
//! its period. What it does not give, a firmware that asks for does not build on it: among
//! others no break input, since `esp-hal` does not implement the fault detection of the MCPWM.
//!
//! Every peripheral and pin is given once, by the record of `taken`. A firmware that also reaches one through `native`
//! answers for that itself.

use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::gpio::{DriveMode, Flex, Input, InputConfig, Level as PinLevel, Output, OutputConfig, Pull as PinPull};
use esp_hal::i2c::master::{Config as I2cNativeConfig, I2c, SoftwareTimeout};
use esp_hal::peripherals::{I2C0, I2C1, Peripherals, UART0, UART1, UART2};
use esp_hal::time::{Duration, Instant, Rate};
use esp_hal::uart::{Config as UartNativeConfig, DataBits, Parity as NativeParity, StopBits as NativeStopBits, Uart};
use piperine_embedded::adc::{AdcConfig, Reference};
use piperine_embedded::bus::{I2cConfig, I2cPins, Parity, StopBits, UartConfig, UartPins};
use piperine_embedded::configuration_error::{ConfigQuantity, NativeErrorCode};
use piperine_embedded::description::{AdcPin, PeripheralKind, PinFunction, PinId, TimerId};
use piperine_embedded::power_pwm::{LegPins, PowerPwmConfig};
use piperine_embedded::{Chip, ChipDescription, ConfigError, Level, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesUart, Pull};

use crate::adc::Esp32Adc;
use crate::description::ESP32_WROOM_32E;
use crate::interrupts::Esp32Interrupts;
use crate::power_pwm::Esp32PowerPwm;
use crate::taken::TakenPeripherals;

/// `esp-hal` refused the configuration of an I2C bus.
pub const NATIVE_I2C: NativeErrorCode = NativeErrorCode(1);
/// `esp-hal` refused the configuration of a UART.
pub const NATIVE_UART: NativeErrorCode = NativeErrorCode(2);
/// `esp-hal` refused the configuration of the ADC.
pub const NATIVE_ADC: NativeErrorCode = NativeErrorCode(3);
/// An edge-aligned PWM has no event at the centre of its period to update at.
pub const NATIVE_UPDATE_AT_CENTRE: NativeErrorCode = NativeErrorCode(4);

/// The bytes of the hardware receive buffer of a UART, the only one here.
const UART_RECEIVE_BYTES: usize = 128;

/// The sample time of `AdcConfig::default()`: `esp-hal` sets none, so no other can be given.
const DEFAULT_SAMPLE_TIME_NS: u32 = 1_000;

/// The chip.
pub struct Esp32 {
    /// The peripherals `esp_hal::init` gave, for the escape hatch.
    peripherals: Peripherals,
    /// What has been given.
    taken: TakenPeripherals,
    /// The table of handlers.
    interrupts: Esp32Interrupts,
}

impl Esp32 {
    /// The chip over the peripherals `esp_hal::init` gives.
    pub fn take(peripherals: Peripherals) -> Esp32 {
        Esp32 { peripherals, taken: TakenPeripherals::none(), interrupts: Esp32Interrupts }
    }

    /// Refuses a pin the module lacks or that lacks `function`.
    fn checked(&self, pin: PinId, function: PinFunction) -> Result<(), ConfigError> {
        ESP32_WROOM_32E.check(pin, function)
    }

    /// The pull of `esp-hal`.
    fn pull(pull: Pull) -> PinPull {
        match pull {
            Pull::None => PinPull::None,
            Pull::Up => PinPull::Up,
            Pull::Down => PinPull::Down,
        }
    }

    /// The level of `esp-hal`.
    fn level(level: Level) -> PinLevel {
        match level {
            Level::High => PinLevel::High,
            Level::Low => PinLevel::Low,
        }
    }
}

impl Chip for Esp32 {
    type Native = Peripherals;
    type Delay = Delay;

    fn description(&self) -> &'static ChipDescription {
        &ESP32_WROOM_32E
    }

    fn delay(&mut self) -> Delay {
        Delay::new()
    }

    fn uptime_us(&self) -> u64 {
        Instant::now().duration_since_epoch().as_micros()
    }

    fn native(&mut self) -> &mut Peripherals {
        &mut self.peripherals
    }
}

impl ProvidesGpio for Esp32 {
    type Input = Input<'static>;
    type Output = Output<'static>;
    type OpenDrain = Flex<'static>;

    fn input(&mut self, pin: PinId, pull: Pull) -> Result<Input<'static>, ConfigError> {
        self.checked(pin, PinFunction::Input)?;
        ESP32_WROOM_32E.check_pull(pin, pull)?;
        let pin = self.taken.pin(pin)?;
        Ok(Input::new(pin, InputConfig::default().with_pull(Esp32::pull(pull))))
    }

    fn output(&mut self, pin: PinId, initial: Level) -> Result<Output<'static>, ConfigError> {
        self.checked(pin, PinFunction::Output)?;
        let pin = self.taken.pin(pin)?;
        Ok(Output::new(pin, Esp32::level(initial), OutputConfig::default()))
    }

    fn open_drain(&mut self, pin: PinId, pull: Pull) -> Result<Flex<'static>, ConfigError> {
        self.checked(pin, PinFunction::OpenDrain)?;
        ESP32_WROOM_32E.check_pull(pin, pull)?;
        let mut open = Flex::new(self.taken.pin(pin)?);
        // Released before the output is on, so that nothing is pulled low.
        open.set_high();
        open.apply_output_config(&OutputConfig::default().with_drive_mode(DriveMode::OpenDrain).with_pull(Esp32::pull(pull)));
        open.apply_input_config(&InputConfig::default().with_pull(Esp32::pull(pull)));
        open.set_input_enable(true);
        open.set_output_enable(true);
        Ok(open)
    }
}

impl ProvidesI2c for Esp32 {
    type I2c = I2c<'static, Blocking>;

    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<I2c<'static, Blocking>, ConfigError> {
        let index = pins.bus.index();
        ESP32_WROOM_32E.check_instance(PeripheralKind::I2c, index)?;
        self.checked(pins.sda, PinFunction::OpenDrain)?;
        self.checked(pins.scl, PinFunction::OpenDrain)?;
        self.taken.instance(PeripheralKind::I2c, index)?;
        let [sda, scl] = self.taken.pins([pins.sda, pins.scl])?;
        let native = I2cNativeConfig::default()
            .with_frequency(Rate::from_hz(config.frequency.0))
            .with_software_timeout(SoftwareTimeout::Transaction(Duration::from_micros(u64::from(config.timeout_us))));
        // SAFETY (both `steal`): the instance was recorded as taken above.
        let bus = match index {
            0 => I2c::new(unsafe { I2C0::steal() }, native),
            _ => I2c::new(unsafe { I2C1::steal() }, native),
        };
        Ok(bus.map_err(|_| ConfigError::Native(NATIVE_I2C))?.with_sda(sda).with_scl(scl))
    }
}

impl ProvidesUart for Esp32 {
    type Uart = Uart<'static, Blocking>;

    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<Uart<'static, Blocking>, ConfigError> {
        let index = pins.port.index();
        ESP32_WROOM_32E.check_instance(PeripheralKind::Uart, index)?;
        self.checked(pins.tx, PinFunction::Output)?;
        self.checked(pins.rx, PinFunction::Input)?;
        if config.receive_buffer > UART_RECEIVE_BYTES {
            return Err(ConfigError::OutOfRange {
                what: ConfigQuantity::BufferLength,
                asked: config.receive_buffer as u64,
                limit: UART_RECEIVE_BYTES as u64,
            });
        }
        let data_bits = match config.data_bits {
            5 => DataBits::_5,
            6 => DataBits::_6,
            7 => DataBits::_7,
            8 => DataBits::_8,
            asked => return Err(ConfigError::OutOfRange { what: ConfigQuantity::DataBits, asked: u64::from(asked), limit: 8 }),
        };
        let native = UartNativeConfig::default()
            .with_baudrate(config.baud)
            .with_data_bits(data_bits)
            .with_parity(match config.parity {
                Parity::None => NativeParity::None,
                Parity::Even => NativeParity::Even,
                Parity::Odd => NativeParity::Odd,
            })
            .with_stop_bits(match config.stop_bits {
                StopBits::One => NativeStopBits::_1,
                StopBits::Two => NativeStopBits::_2,
            });
        self.taken.instance(PeripheralKind::Uart, index)?;
        let [tx, rx] = self.taken.pins([pins.tx, pins.rx])?;
        // SAFETY (every `steal`): the instance was recorded as taken above.
        let port = match index {
            0 => Uart::new(unsafe { UART0::steal() }, native),
            1 => Uart::new(unsafe { UART1::steal() }, native),
            _ => Uart::new(unsafe { UART2::steal() }, native),
        };
        Ok(port.map_err(|_| ConfigError::Native(NATIVE_UART))?.with_tx(tx).with_rx(rx))
    }
}

impl ProvidesAdc for Esp32 {
    type Adc = Esp32Adc;

    fn adc(&mut self, pin: AdcPin, config: &AdcConfig) -> Result<Esp32Adc, ConfigError> {
        if let Some(bits) = config.resolution_bits.filter(|bits| *bits != ESP32_WROOM_32E.adc.bits) {
            return Err(ConfigError::OutOfRange {
                what: ConfigQuantity::ResolutionBits,
                asked: u64::from(bits),
                limit: u64::from(ESP32_WROOM_32E.adc.bits),
            });
        }
        if let Some(asked) = config.reference.filter(|reference| *reference != Reference::Internal) {
            return Err(ConfigError::ReferenceCannot { asked, wired: Reference::Internal });
        }
        if config.sample_time_ns != DEFAULT_SAMPLE_TIME_NS {
            return Err(ConfigError::OutOfRange {
                what: ConfigQuantity::SampleTime,
                asked: u64::from(config.sample_time_ns),
                limit: u64::from(DEFAULT_SAMPLE_TIME_NS),
            });
        }
        // Converter 0 of the description is ADC1; one driver owns it.
        self.taken.instance(PeripheralKind::AdcConverter, pin.converter())?;
        self.taken.pin(pin.pin())?;
        Esp32Adc::new(pin.pin())
    }
}

impl ProvidesPowerPwm for Esp32 {
    type PowerPwm = Esp32PowerPwm;

    fn power_pwm(&mut self, timer: TimerId, pins: LegPins, config: &PowerPwmConfig) -> Result<Esp32PowerPwm, ConfigError> {
        ESP32_WROOM_32E.check_instance(PeripheralKind::PowerTimer, timer.index())?;
        self.checked(pins.high, PinFunction::Output)?;
        self.checked(pins.low, PinFunction::Output)?;
        self.taken.instance(PeripheralKind::PowerTimer, timer.index())?;
        let pins = self.taken.pins([pins.high, pins.low])?;
        Esp32PowerPwm::new(timer, pins, config)
    }
}

impl ProvidesInterrupts for Esp32 {
    type Interrupts = Esp32Interrupts;

    fn interrupts(&mut self) -> &mut Esp32Interrupts {
        &mut self.interrupts
    }
}
