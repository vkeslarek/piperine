//! `ChipDescription`: a chip as constant data, and the values made from it. The firmware writes its wiring through the
//! constant accessors (`ChipDescription::output_pin`, …), so a pin that lacks a function stops the build at its line; a
//! backend checks the values it is given with `check` and answers with a `ConfigError`.

pub mod generic;
mod refusal_text;

use self::refusal_text::RefusalText;
use crate::adc::Reference;
use crate::configuration::{Hertz, Pull};
use crate::configuration_error::ConfigError;

/// A pin, by the number of its pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PinId(pub u8);

/// An ADC input: a pin with the converter and the channel behind it. Only `ChipDescription::adc_pin` makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AdcPin {
    /// The pin.
    pin: PinId,
    /// The converter.
    converter: u8,
    /// The converter's channel.
    channel: u8,
}

impl AdcPin {
    /// The pin.
    pub const fn pin(&self) -> PinId {
        self.pin
    }

    /// The converter.
    pub const fn converter(&self) -> u8 {
        self.converter
    }

    /// The converter's channel.
    pub const fn channel(&self) -> u8 {
        self.channel
    }
}

/// A DAC output: a pin with the channel behind it. Only `ChipDescription::dac_pin` makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DacPin {
    /// The pin.
    pin: PinId,
    /// The channel.
    channel: u8,
}

impl DacPin {
    /// The pin.
    pub const fn pin(&self) -> PinId {
        self.pin
    }

    /// The channel.
    pub const fn channel(&self) -> u8 {
        self.channel
    }
}

/// A timer. Only the accessors of `ChipDescription` make one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimerId {
    /// `PeripheralKind::Timer` or `PeripheralKind::PowerTimer`.
    kind: PeripheralKind,
    /// The instance.
    index: u8,
}

impl TimerId {
    /// `PeripheralKind::Timer` or `PeripheralKind::PowerTimer`.
    pub const fn kind(&self) -> PeripheralKind {
        self.kind
    }

    /// The instance.
    pub const fn index(&self) -> u8 {
        self.index
    }
}

/// An I2C or SPI bus. Only the accessors of `ChipDescription` make one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId {
    /// `PeripheralKind::I2c` or `PeripheralKind::Spi`.
    kind: PeripheralKind,
    /// The instance.
    index: u8,
}

impl BusId {
    /// `PeripheralKind::I2c` or `PeripheralKind::Spi`.
    pub const fn kind(&self) -> PeripheralKind {
        self.kind
    }

    /// The instance.
    pub const fn index(&self) -> u8 {
        self.index
    }
}

/// A serial port or a CAN controller. Only the accessors of `ChipDescription` make one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId {
    /// `PeripheralKind::Uart` or `PeripheralKind::Can`.
    kind: PeripheralKind,
    /// The instance.
    index: u8,
}

impl PortId {
    /// `PeripheralKind::Uart` or `PeripheralKind::Can`.
    pub const fn kind(&self) -> PeripheralKind {
        self.kind
    }

    /// The instance.
    pub const fn index(&self) -> u8 {
        self.index
    }
}

/// What a pin may carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PinFunction {
    /// A digital input.
    Input,
    /// A push-pull output, a PWM included.
    Output,
    /// An open-drain pin.
    OpenDrain,
    /// An ADC input.
    Adc {
        /// The converter.
        converter: u8,
        /// The converter's channel.
        channel: u8,
    },
    /// A DAC output.
    Dac {
        /// The channel.
        channel: u8,
    },
}

impl PinFunction {
    /// What a message calls it.
    pub const fn name(self) -> &'static str {
        match self {
            PinFunction::Input => "an input",
            PinFunction::Output => "an output",
            PinFunction::OpenDrain => "an open-drain pin",
            PinFunction::Adc { .. } => "an ADC input",
            PinFunction::Dac { .. } => "a DAC output",
        }
    }
}

/// A kind of peripheral of which a chip has some instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum PeripheralKind {
    /// A pin.
    Pin,
    /// A timer for PWM channels, periods, capture and encoders.
    Timer,
    /// A timer for power stages.
    PowerTimer,
    /// A leg of a power timer.
    PowerLeg,
    /// An I2C controller.
    I2c,
    /// An SPI controller.
    Spi,
    /// A serial port.
    Uart,
    /// A CAN controller.
    Can,
    /// An ADC.
    AdcConverter,
    /// A channel of an ADC.
    AdcChannel,
    /// A channel of a DAC.
    DacChannel,
    /// The watchdog.
    Watchdog,
    /// The calendar.
    Calendar,
    /// The random source.
    Random,
}

impl PeripheralKind {
    /// What a message calls it.
    pub const fn name(self) -> &'static str {
        match self {
            PeripheralKind::Pin => "pin",
            PeripheralKind::Timer => "timer",
            PeripheralKind::PowerTimer => "power timer",
            PeripheralKind::PowerLeg => "leg",
            PeripheralKind::I2c => "I2C bus",
            PeripheralKind::Spi => "SPI bus",
            PeripheralKind::Uart => "UART",
            PeripheralKind::Can => "CAN controller",
            PeripheralKind::AdcConverter => "ADC",
            PeripheralKind::AdcChannel => "ADC channel",
            PeripheralKind::DacChannel => "DAC channel",
            PeripheralKind::Watchdog => "watchdog",
            PeripheralKind::Calendar => "calendar",
            PeripheralKind::Random => "random source",
        }
    }
}

/// The instruction set of a chip, which the size of a firmware depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Architecture {
    /// Xtensa.
    Xtensa,
    /// RISC-V, 32 bits.
    RiscV32,
    /// ARM Cortex-M0 and M0+.
    ThumbV6,
    /// ARM Cortex-M3, M4 and M7.
    ThumbV7,
    /// AVR.
    Avr,
    /// None: the simulated chip of no part.
    Host,
}

/// The supply group a pin belongs to, by the name the datasheet gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SupplyBank(pub &'static str);

/// One pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinDescription {
    /// Its number, that of its pad.
    pub id: PinId,
    /// Its name in the datasheet; in lower case, the field of the package's struct in MSL.
    pub name: &'static str,
    /// Its supply group.
    pub bank: SupplyBank,
    /// Whether it has pull resistors. A pin with none takes `Pull::None` alone.
    pub has_pull: bool,
    /// What it may carry.
    pub functions: &'static [PinFunction],
}

/// The clocks the peripherals count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockRates {
    /// The core's.
    pub core: Hertz,
    /// The timers'.
    pub timer: Hertz,
    /// The power timers'.
    pub power_timer: Hertz,
    /// The buses'.
    pub bus: Hertz,
}

/// How many of each peripheral a chip has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeripheralCounts {
    /// Timers.
    pub timers: u8,
    /// Power timers.
    pub power_timers: u8,
    /// Legs of each power timer.
    pub power_legs: u8,
    /// I2C controllers.
    pub i2c: u8,
    /// SPI controllers.
    pub spi: u8,
    /// Serial ports.
    pub uart: u8,
    /// CAN controllers.
    pub can: u8,
    /// ADCs.
    pub adc_converters: u8,
    /// Channels of each ADC.
    pub adc_channels: u8,
    /// DAC channels.
    pub dac_channels: u8,
}

/// What the ADC of a chip can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdcLimits {
    /// The bits of a code.
    pub bits: u8,
    /// The most conversions a second.
    pub maximum_rate: Hertz,
    /// The shortest sample time, in nanoseconds.
    pub minimum_sample_time_ns: u32,
    /// The time from the end of the sample to the code, in nanoseconds.
    pub conversion_time_ns: u32,
    /// The reference the package wires.
    pub reference: Reference,
}

/// What the DAC of a chip can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DacLimits {
    /// The bits of a code.
    pub bits: u8,
    /// The reference the package wires.
    pub reference: Reference,
}

/// The memory of a chip. `None` is a number the datasheet does not give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipLimits {
    /// Bytes of flash.
    pub flash_bytes: Option<u32>,
    /// Bytes of RAM.
    pub ram_bytes: Option<u32>,
    /// Bytes of the firmware's stack.
    pub stack_bytes: Option<u32>,
}

/// The coarse time each kind of call takes, in nanoseconds: what the simulator adds to the firmware's time. It is no count
/// of cycles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostTable {
    /// A write to a pin.
    pub pin_write: u32,
    /// A read of a pin.
    pub pin_read: u32,
    /// An access to a peripheral's registers.
    pub register: u32,
    /// One poll of a peripheral or of a task.
    pub poll: u32,
    /// One pass of a main loop.
    pub loop_pass: u32,
}

impl CostTable {
    /// The cost of a chip nobody measured: 1 µs for each kind.
    pub const UNCALIBRATED: CostTable = CostTable::uniform(1_000);

    /// `nanoseconds` for each kind.
    pub const fn uniform(nanoseconds: u32) -> CostTable {
        CostTable { pin_write: nanoseconds, pin_read: nanoseconds, register: nanoseconds, poll: nanoseconds, loop_pass: nanoseconds }
    }
}

/// A chip in its package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipDescription {
    /// Its name.
    pub name: &'static str,
    /// Its package.
    pub package: &'static str,
    /// Its instruction set.
    pub architecture: Architecture,
    /// The pads of its electrical side: every `PinId` is under this number.
    pub pads: u8,
    /// The pins a firmware may use.
    pub pins: &'static [PinDescription],
    /// Its clocks.
    pub clocks: ClockRates,
    /// Its peripherals.
    pub peripherals: PeripheralCounts,
    /// Its ADC.
    pub adc: AdcLimits,
    /// Its DAC.
    pub dac: DacLimits,
    /// Its memory.
    pub limits: ChipLimits,
    /// What a call costs.
    pub costs: CostTable,
}

/// The constant accessors: in a constant, a pin or an instance the chip lacks stops the build at the line that asks for it.
impl ChipDescription {
    /// Pin `pin` as an input.
    pub const fn input_pin(&self, pin: u8) -> PinId {
        self.require(pin, PinFunction::Input)
    }

    /// Pin `pin` as a push-pull output.
    pub const fn output_pin(&self, pin: u8) -> PinId {
        self.require(pin, PinFunction::Output)
    }

    /// Pin `pin` as an open-drain pin.
    pub const fn open_drain_pin(&self, pin: u8) -> PinId {
        self.require(pin, PinFunction::OpenDrain)
    }

    /// The ADC input of pin `pin`.
    pub const fn adc_pin(&self, pin: u8) -> AdcPin {
        let functions = self.functions_of(pin);
        let mut at = 0;
        while at < functions.len() {
            if let PinFunction::Adc { converter, channel } = functions[at]
                && self.holds(functions[at])
            {
                return AdcPin { pin: PinId(pin), converter, channel };
            }
            at += 1;
        }
        panic!("{}", RefusalText::pin_cannot(pin, "an ADC input").as_str())
    }

    /// The DAC output of pin `pin`.
    pub const fn dac_pin(&self, pin: u8) -> DacPin {
        let functions = self.functions_of(pin);
        let mut at = 0;
        while at < functions.len() {
            if let PinFunction::Dac { channel } = functions[at]
                && self.holds(functions[at])
            {
                return DacPin { pin: PinId(pin), channel };
            }
            at += 1;
        }
        panic!("{}", RefusalText::pin_cannot(pin, "a DAC output").as_str())
    }

    /// Timer `index`.
    pub const fn timer(&self, index: u8) -> TimerId {
        self.require_instance(PeripheralKind::Timer, index);
        TimerId { kind: PeripheralKind::Timer, index }
    }

    /// Power timer `index`.
    pub const fn power_timer(&self, index: u8) -> TimerId {
        self.require_instance(PeripheralKind::PowerTimer, index);
        TimerId { kind: PeripheralKind::PowerTimer, index }
    }

    /// I2C bus `index`.
    pub const fn i2c_bus(&self, index: u8) -> BusId {
        self.require_instance(PeripheralKind::I2c, index);
        BusId { kind: PeripheralKind::I2c, index }
    }

    /// SPI bus `index`.
    pub const fn spi_bus(&self, index: u8) -> BusId {
        self.require_instance(PeripheralKind::Spi, index);
        BusId { kind: PeripheralKind::Spi, index }
    }

    /// Serial port `index`.
    pub const fn uart_port(&self, index: u8) -> PortId {
        self.require_instance(PeripheralKind::Uart, index);
        PortId { kind: PeripheralKind::Uart, index }
    }

    /// CAN controller `index`.
    pub const fn can_port(&self, index: u8) -> PortId {
        self.require_instance(PeripheralKind::Can, index);
        PortId { kind: PeripheralKind::Can, index }
    }

    /// A panic, which stops the build of a constant, when the chip has no instance `index` of `kind`.
    const fn require_instance(&self, kind: PeripheralKind, index: u8) {
        if index >= self.count(kind) {
            panic!("{}", RefusalText::no_such(kind.name(), index).as_str());
        }
    }

    /// `PinId(pin)` when it carries `function`; a panic, which stops the build of a constant, when it does not.
    const fn require(&self, pin: u8, function: PinFunction) -> PinId {
        let functions = self.functions_of(pin);
        let mut at = 0;
        while at < functions.len() {
            if functions[at].is(function) {
                return PinId(pin);
            }
            at += 1;
        }
        panic!("{}", RefusalText::pin_cannot(pin, function.name()).as_str())
    }

    /// The functions of pin `pin`; a panic when the chip does not have it.
    const fn functions_of(&self, pin: u8) -> &'static [PinFunction] {
        match self.pin(PinId(pin)) {
            Some(description) => description.functions,
            None => panic!("{}", RefusalText::no_such("pin", pin).as_str()),
        }
    }
}

/// The run-time forms: the same refusals as values.
impl ChipDescription {
    /// The pin `pin`, when the chip has it.
    pub const fn pin(&self, pin: PinId) -> Option<&'static PinDescription> {
        let mut at = 0;
        while at < self.pins.len() {
            if self.pins[at].id.0 == pin.0 {
                return Some(&self.pins[at]);
            }
            at += 1;
        }
        None
    }

    /// Whether `pin` carries `function`: `ConfigError::NoSuchPin` or `ConfigError::PinCannot` when it does not.
    pub fn check(&self, pin: PinId, function: PinFunction) -> Result<(), ConfigError> {
        let description = self.pin(pin).ok_or(ConfigError::NoSuchPin { pin })?;
        if self.holds(function) && description.functions.iter().any(|held| held.is(function)) {
            return Ok(());
        }
        Err(ConfigError::PinCannot { pin, function })
    }

    /// Whether `pin` can be given `pull`: `ConfigError::NoPull` for a pull on a pin with no resistor, and
    /// `ConfigError::NoSuchPin` for a pin the chip lacks.
    pub fn check_pull(&self, pin: PinId, pull: Pull) -> Result<(), ConfigError> {
        let description = self.pin(pin).ok_or(ConfigError::NoSuchPin { pin })?;
        if pull == Pull::None || description.has_pull {
            return Ok(());
        }
        Err(ConfigError::NoPull { pin })
    }

    /// Whether the chip has instance `index` of `kind`: `ConfigError::NoSuchInstance` when it does not. A value made from
    /// another chip's description is refused here.
    pub fn check_instance(&self, kind: PeripheralKind, index: u8) -> Result<(), ConfigError> {
        if index < self.count(kind) {
            return Ok(());
        }
        Err(ConfigError::NoSuchInstance { kind, index })
    }

    /// Whether the chip has the converter channel `function` names; a function with none is always held.
    const fn holds(&self, function: PinFunction) -> bool {
        match function {
            PinFunction::Input | PinFunction::Output | PinFunction::OpenDrain => true,
            PinFunction::Adc { converter, channel } => converter < self.peripherals.adc_converters && channel < self.peripherals.adc_channels,
            PinFunction::Dac { channel } => channel < self.peripherals.dac_channels,
        }
    }

    /// How many instances of `kind` the chip has; the legs are those of one power timer and the ADC channels those of one
    /// converter.
    pub const fn count(&self, kind: PeripheralKind) -> u8 {
        match kind {
            PeripheralKind::Pin => self.pads,
            PeripheralKind::Timer => self.peripherals.timers,
            PeripheralKind::PowerTimer => self.peripherals.power_timers,
            PeripheralKind::PowerLeg => self.peripherals.power_legs,
            PeripheralKind::I2c => self.peripherals.i2c,
            PeripheralKind::Spi => self.peripherals.spi,
            PeripheralKind::Uart => self.peripherals.uart,
            PeripheralKind::Can => self.peripherals.can,
            PeripheralKind::AdcConverter => self.peripherals.adc_converters,
            PeripheralKind::AdcChannel => self.peripherals.adc_channels,
            PeripheralKind::DacChannel => self.peripherals.dac_channels,
            PeripheralKind::Watchdog | PeripheralKind::Calendar | PeripheralKind::Random => 1,
        }
    }

    /// The place of `pin` in the `adc` array of the chip's electrical side, where the converters follow one another.
    pub const fn adc_input(&self, pin: AdcPin) -> usize {
        pin.converter as usize * self.peripherals.adc_channels as usize + pin.channel as usize
    }
}

impl PinFunction {
    /// Whether this function is `other`, usable in a constant.
    const fn is(self, other: PinFunction) -> bool {
        match (self, other) {
            (PinFunction::Input, PinFunction::Input) | (PinFunction::Output, PinFunction::Output) | (PinFunction::OpenDrain, PinFunction::OpenDrain) => true,
            (PinFunction::Adc { converter, channel }, PinFunction::Adc { converter: asked, channel: wanted }) => converter == asked && channel == wanted,
            (PinFunction::Dac { channel }, PinFunction::Dac { channel: wanted }) => channel == wanted,
            _ => false,
        }
    }
}
