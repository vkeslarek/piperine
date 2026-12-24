//! A second chip, not the simulator's: every capability on types that hold nothing but what a test reads back. No jumper is
//! wired on it, so an input reads its pull, a converter reads 0 and nothing answers on a bus. It names only the re-exports
//! of `piperine-embedded`, and another test compiles this file against that crate alone.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_embedded::adc::{AdcConfig, AdcSequence, AsyncOneShot, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::asynch::{ProvidesAsyncAdc, ProvidesAsyncGpio, ProvidesAsyncI2c, ProvidesAsyncSpi, ProvidesAsyncUart};
use piperine_embedded::bus::{CanConfig, CanPins, I2cConfig, I2cPins, SpiConfig, SpiPins, UartConfig, UartPins};
use piperine_embedded::calendar::Calendar;
use piperine_embedded::capture::{CaptureConfig, EdgeCapture};
use piperine_embedded::configuration::{Duration, Edge, Hertz, Level, Pull, PwmConfig};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::{AdcPin, ChipDescription, DacPin, PinId, PortId, TimerId};
use piperine_embedded::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::power_pwm::{BreakConfig, BreakInput, LegPins, PowerPwm, PowerPwmConfig, PwmEvent, TriggerSource};
use piperine_embedded::random::RandomSource;
use piperine_embedded::timer::PeriodicTimer;
use piperine_embedded::watchdog::Watchdog;
use piperine_embedded::{can, hal, hal_async, io, io_async, nb};
use piperine_embedded::{
    Chip, ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesBreakInput, ProvidesCalendar, ProvidesCan, ProvidesCapture, ProvidesDac,
    ProvidesEncoder, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesPwm, ProvidesRandom, ProvidesSpi, ProvidesTimer,
    ProvidesTriggeredAdc, ProvidesUart, ProvidesWatchdog,
};

/// The pause from which the delay of this chip says the firmware is idle, in milliseconds.
pub const IDLE_PAUSE_MS: u32 = 1_000;

/// The message of the panic an idle pause raises, which ends a firmware that never returns.
pub const IDLE: &str = "the firmware is idle";

/// What the serial port 0 of this chip has sent.
#[derive(Clone, Default)]
pub struct SecondConsole(pub Rc<RefCell<Vec<u8>>>);

impl SecondConsole {
    /// The bytes sent so far, as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.borrow()).into_owned()
    }
}

/// What the escape hatch of this chip gives.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SecondPeripherals {
    /// A register of no meaning, for a test to write.
    pub register: u32,
}

/// The chip.
#[derive(Default)]
pub struct SecondChip {
    /// The microseconds since the start; each question advances it by one.
    microseconds: Rc<core::cell::Cell<u64>>,
    /// The serial port 0.
    pub console: SecondConsole,
    /// The backend's own peripherals.
    peripherals: SecondPeripherals,
    /// The table of handlers.
    interrupts: SecondInterrupts,
}

/// The one failure of this chip's drivers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecondFailure;

impl core::fmt::Display for SecondFailure {
    /// Says that nothing answered.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("nothing answered")
    }
}

impl core::error::Error for SecondFailure {}

impl io::Error for SecondFailure {
    fn kind(&self) -> io::ErrorKind {
        io::ErrorKind::Other
    }
}

impl hal::i2c::Error for SecondFailure {
    fn kind(&self) -> hal::i2c::ErrorKind {
        hal::i2c::ErrorKind::NoAcknowledge(hal::i2c::NoAcknowledgeSource::Address)
    }
}

impl hal::spi::Error for SecondFailure {
    fn kind(&self) -> hal::spi::ErrorKind {
        hal::spi::ErrorKind::Other
    }
}

impl hal::digital::Error for SecondFailure {
    fn kind(&self) -> hal::digital::ErrorKind {
        hal::digital::ErrorKind::Other
    }
}

impl hal::pwm::Error for SecondFailure {
    fn kind(&self) -> hal::pwm::ErrorKind {
        hal::pwm::ErrorKind::Other
    }
}

impl can::Error for SecondFailure {
    fn kind(&self) -> can::ErrorKind {
        can::ErrorKind::Acknowledge
    }
}

/// A delay that returns at once, and ends the firmware at an idle pause.
pub struct SecondDelay;

impl hal::delay::DelayNs for SecondDelay {
    fn delay_ns(&mut self, _ns: u32) {}

    fn delay_ms(&mut self, ms: u32) {
        assert!(ms < IDLE_PAUSE_MS, "{IDLE}");
    }
}

impl hal_async::delay::DelayNs for SecondDelay {
    async fn delay_ns(&mut self, _ns: u32) {}
}

/// A pin with nothing wired to it.
pub struct SecondPin {
    /// The level driven; `None` while the pin is released.
    driven: Option<Level>,
    /// The pull.
    pull: Pull,
}

impl SecondPin {
    /// The level the pin reads: what drives it, else its pull, else low.
    fn level(&self) -> Level {
        match (self.driven, self.pull) {
            (Some(level), _) => level,
            (None, Pull::Up) => Level::High,
            (None, _) => Level::Low,
        }
    }
}

impl hal::digital::ErrorType for SecondPin {
    type Error = SecondFailure;
}

impl hal::digital::InputPin for SecondPin {
    fn is_high(&mut self) -> Result<bool, SecondFailure> {
        Ok(self.level() == Level::High)
    }

    fn is_low(&mut self) -> Result<bool, SecondFailure> {
        Ok(self.level() == Level::Low)
    }
}

impl hal::digital::OutputPin for SecondPin {
    fn set_low(&mut self) -> Result<(), SecondFailure> {
        self.driven = Some(Level::Low);
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), SecondFailure> {
        self.driven = Some(Level::High);
        Ok(())
    }
}

/// An open-drain pin with nothing wired to it: driven low, or released to its pull.
pub struct SecondOpenDrain(SecondPin);

impl hal::digital::ErrorType for SecondOpenDrain {
    type Error = SecondFailure;
}

impl hal::digital::InputPin for SecondOpenDrain {
    fn is_high(&mut self) -> Result<bool, SecondFailure> {
        self.0.is_high()
    }

    fn is_low(&mut self) -> Result<bool, SecondFailure> {
        self.0.is_low()
    }
}

impl hal::digital::OutputPin for SecondOpenDrain {
    fn set_low(&mut self) -> Result<(), SecondFailure> {
        self.0.set_low()
    }

    fn set_high(&mut self) -> Result<(), SecondFailure> {
        self.0.driven = None;
        Ok(())
    }
}

impl hal::digital::StatefulOutputPin for SecondPin {
    fn is_set_high(&mut self) -> Result<bool, SecondFailure> {
        Ok(self.driven == Some(Level::High))
    }

    fn is_set_low(&mut self) -> Result<bool, SecondFailure> {
        Ok(self.driven == Some(Level::Low))
    }
}

impl hal_async::digital::Wait for SecondPin {
    async fn wait_for_high(&mut self) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }

    async fn wait_for_low(&mut self) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }

    async fn wait_for_rising_edge(&mut self) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }

    async fn wait_for_falling_edge(&mut self) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }

    async fn wait_for_any_edge(&mut self) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }
}

/// An I2C bus with no device on it.
pub struct SecondBus;

impl hal::i2c::ErrorType for SecondBus {
    type Error = SecondFailure;
}

impl hal::i2c::I2c for SecondBus {
    fn transaction(&mut self, _address: u8, _operations: &mut [hal::i2c::Operation<'_>]) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }
}

impl hal_async::i2c::I2c for SecondBus {
    async fn transaction(&mut self, _address: u8, _operations: &mut [hal::i2c::Operation<'_>]) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }
}

/// An SPI bus with no device on it: it reads zeroes.
pub struct SecondShifter;

impl hal::spi::ErrorType for SecondShifter {
    type Error = SecondFailure;
}

impl hal::spi::SpiBus for SecondShifter {
    fn read(&mut self, words: &mut [u8]) -> Result<(), SecondFailure> {
        words.fill(0);
        Ok(())
    }

    fn write(&mut self, _words: &[u8]) -> Result<(), SecondFailure> {
        Ok(())
    }

    fn transfer(&mut self, read: &mut [u8], _write: &[u8]) -> Result<(), SecondFailure> {
        read.fill(0);
        Ok(())
    }

    fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), SecondFailure> {
        words.fill(0);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), SecondFailure> {
        Ok(())
    }
}

impl hal_async::spi::SpiBus for SecondShifter {
    async fn read(&mut self, words: &mut [u8]) -> Result<(), SecondFailure> {
        words.fill(0);
        Ok(())
    }

    async fn write(&mut self, _words: &[u8]) -> Result<(), SecondFailure> {
        Ok(())
    }

    async fn transfer(&mut self, read: &mut [u8], _write: &[u8]) -> Result<(), SecondFailure> {
        read.fill(0);
        Ok(())
    }

    async fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), SecondFailure> {
        words.fill(0);
        Ok(())
    }

    async fn flush(&mut self) -> Result<(), SecondFailure> {
        Ok(())
    }
}

/// A serial port: what it sends is kept when it is port 0, and it receives nothing.
pub struct SecondSerial {
    /// Where its bytes go.
    sent: SecondConsole,
}

impl io::ErrorType for SecondSerial {
    type Error = SecondFailure;
}

impl io::Read for SecondSerial {
    fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, SecondFailure> {
        Err(SecondFailure)
    }
}

impl io::Write for SecondSerial {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, SecondFailure> {
        self.sent.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> Result<(), SecondFailure> {
        Ok(())
    }
}

impl io::ReadReady for SecondSerial {
    fn read_ready(&mut self) -> Result<bool, SecondFailure> {
        Ok(false)
    }
}

impl io::WriteReady for SecondSerial {
    fn write_ready(&mut self) -> Result<bool, SecondFailure> {
        Ok(true)
    }
}

impl io_async::Read for SecondSerial {
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, SecondFailure> {
        Err(SecondFailure)
    }
}

impl io_async::Write for SecondSerial {
    async fn write(&mut self, bytes: &[u8]) -> Result<usize, SecondFailure> {
        io::Write::write(self, bytes)
    }

    async fn flush(&mut self) -> Result<(), SecondFailure> {
        Ok(())
    }
}

/// A CAN frame.
#[derive(Clone, Debug)]
pub struct SecondFrame {
    /// The identifier.
    id: can::Id,
    /// The data bytes.
    data: [u8; 8],
    /// How many of them count.
    length: usize,
    /// Whether it asks for data instead of carrying it.
    remote: bool,
}

impl can::Frame for SecondFrame {
    fn new(id: impl Into<can::Id>, data: &[u8]) -> Option<SecondFrame> {
        let mut bytes = [0; 8];
        bytes.get_mut(..data.len())?.copy_from_slice(data);
        Some(SecondFrame { id: id.into(), data: bytes, length: data.len(), remote: false })
    }

    fn new_remote(id: impl Into<can::Id>, dlc: usize) -> Option<SecondFrame> {
        (dlc <= 8).then(|| SecondFrame { id: id.into(), data: [0; 8], length: dlc, remote: true })
    }

    fn is_extended(&self) -> bool {
        matches!(self.id, can::Id::Extended(_))
    }

    fn is_remote_frame(&self) -> bool {
        self.remote
    }

    fn id(&self) -> can::Id {
        self.id
    }

    fn dlc(&self) -> usize {
        self.length
    }

    fn data(&self) -> &[u8] {
        if self.remote { &[] } else { &self.data[..self.length] }
    }
}

/// A CAN controller alone on its bus.
pub struct SecondCan;

impl can::blocking::Can for SecondCan {
    type Frame = SecondFrame;
    type Error = SecondFailure;

    fn transmit(&mut self, _frame: &SecondFrame) -> Result<(), SecondFailure> {
        Err(SecondFailure)
    }

    fn receive(&mut self) -> Result<SecondFrame, SecondFailure> {
        Err(SecondFailure)
    }
}

impl can::nb::Can for SecondCan {
    type Frame = SecondFrame;
    type Error = SecondFailure;

    fn transmit(&mut self, _frame: &SecondFrame) -> nb::Result<Option<SecondFrame>, SecondFailure> {
        Err(nb::Error::Other(SecondFailure))
    }

    fn receive(&mut self) -> nb::Result<SecondFrame, SecondFailure> {
        Err(nb::Error::WouldBlock)
    }
}

/// A PWM channel, or a leg, that keeps its duty.
#[derive(Default)]
pub struct SecondChannel {
    /// The duty, of 1000.
    pub duty: u16,
}

impl hal::pwm::ErrorType for SecondChannel {
    type Error = SecondFailure;
}

impl hal::pwm::SetDutyCycle for SecondChannel {
    fn max_duty_cycle(&self) -> u16 {
        1_000
    }

    fn set_duty_cycle(&mut self, duty: u16) -> Result<(), SecondFailure> {
        self.duty = duty;
        Ok(())
    }
}

/// A power PWM with one leg.
pub struct SecondPower {
    /// Its timer.
    timer: TimerId,
    /// Its leg.
    leg: SecondChannel,
}

impl PowerPwm for SecondPower {
    type Error = SecondFailure;
    type Leg = SecondChannel;

    fn leg(&mut self, index: usize) -> &mut SecondChannel {
        assert_eq!(index, 0, "the power PWM of this chip has one leg");
        &mut self.leg
    }

    fn period_counts(&self) -> u32 {
        1_000
    }

    fn set_frequency(&mut self, _frequency: Hertz) -> Result<(), SecondFailure> {
        Ok(())
    }

    fn enable_outputs(&mut self) {}

    fn disable_outputs(&mut self) {}

    fn trigger(&self, event: PwmEvent) -> TriggerSource {
        TriggerSource::of(self.timer, event)
    }
}

impl BreakInput for SecondPower {
    fn tripped(&self) -> bool {
        false
    }

    fn clear(&mut self) {}
}

/// An ADC input, a sequence, a stream or a triggered input, all reading 0.
pub struct SecondConverter;

impl OneShot for SecondConverter {
    type Error = SecondFailure;

    fn read(&mut self) -> Result<u16, SecondFailure> {
        Ok(0)
    }

    fn max_code(&self) -> u16 {
        4095
    }
}

impl AsyncOneShot for SecondConverter {
    type Error = SecondFailure;

    async fn read(&mut self) -> Result<u16, SecondFailure> {
        Ok(0)
    }

    fn max_code(&self) -> u16 {
        4095
    }
}

impl AdcSequence for SecondConverter {
    type Error = SecondFailure;

    fn read(&mut self, codes: &mut [u16]) -> Result<(), SecondFailure> {
        codes.fill(0);
        Ok(())
    }

    fn max_code(&self) -> u16 {
        4095
    }
}

impl TriggeredAdc for SecondConverter {
    type Error = SecondFailure;

    fn latest(&self) -> Option<u16> {
        None
    }

    fn next(&mut self) -> Result<u16, SecondFailure> {
        Ok(0)
    }

    fn max_code(&self) -> u16 {
        4095
    }
}

impl SampleStream for SecondConverter {
    type Error = SecondFailure;

    fn read(&mut self, codes: &mut [u16]) -> Result<(), SecondFailure> {
        codes.fill(0);
        Ok(())
    }

    fn max_code(&self) -> u16 {
        4095
    }
}

/// A DAC output that keeps nothing.
pub struct SecondDac;

impl AnalogOutput for SecondDac {
    type Error = SecondFailure;

    fn write(&mut self, code: u16) -> Result<(), SecondFailure> {
        if code > self.max_code() { Err(SecondFailure) } else { Ok(()) }
    }

    fn max_code(&self) -> u16 {
        255
    }
}

/// A timer, a capture channel, an encoder, a watchdog, a calendar and a random source that count nothing.
pub struct SecondCounter;

impl PeriodicTimer for SecondCounter {
    fn wait(&mut self) {}

    fn elapsed(&mut self) -> bool {
        false
    }

    fn source(&self) -> InterruptSource {
        InterruptSource::Alarm
    }
}

impl EdgeCapture for SecondCounter {
    fn edge(&mut self) -> Option<u32> {
        None
    }

    fn period_counts(&mut self) -> Option<u32> {
        None
    }

    fn high_counts(&mut self) -> Option<u32> {
        None
    }
}

impl QuadratureEncoder for SecondCounter {
    fn count(&self) -> i32 {
        0
    }

    fn reset(&mut self) {}

    fn illegal_jumps(&self) -> u32 {
        0
    }
}

impl Watchdog for SecondCounter {
    fn feed(&mut self) {}
}

impl Calendar for SecondCounter {
    fn seconds(&self) -> u64 {
        0
    }

    fn set_seconds(&mut self, _seconds: u64) {}

    fn alarm(&mut self, _at_seconds: u64) -> InterruptSource {
        InterruptSource::Alarm
    }
}

impl RandomSource for SecondCounter {
    fn fill(&mut self, bytes: &mut [u8]) {
        bytes.fill(4);
    }
}

/// A table of handlers that keeps the last one set.
#[derive(Default)]
pub struct SecondInterrupts {
    /// The last source given a handler.
    pub last: Option<InterruptSource>,
}

impl InterruptTable for SecondInterrupts {
    fn on(&mut self, source: InterruptSource, _handler: fn(InterruptSource)) {
        self.last = Some(source);
    }

    fn enable(&mut self, _source: InterruptSource) {}

    fn disable(&mut self, _source: InterruptSource) {}
}

impl Chip for SecondChip {
    type Native = SecondPeripherals;
    type Delay = SecondDelay;

    fn description(&self) -> &'static ChipDescription {
        &ChipDescription::GENERIC
    }

    fn delay(&mut self) -> SecondDelay {
        SecondDelay
    }

    fn uptime_us(&self) -> u64 {
        let now = self.microseconds.get() + 1;
        self.microseconds.set(now);
        now
    }

    fn native(&mut self) -> &mut SecondPeripherals {
        &mut self.peripherals
    }
}

impl ProvidesGpio for SecondChip {
    type Input = SecondPin;
    type Output = SecondPin;
    type OpenDrain = SecondOpenDrain;

    fn input(&mut self, pin: PinId, pull: Pull) -> Result<SecondPin, ConfigError> {
        self.description().check(pin, piperine_embedded::PinFunction::Input)?;
        Ok(SecondPin { driven: None, pull })
    }

    fn output(&mut self, pin: PinId, initial: Level) -> Result<SecondPin, ConfigError> {
        self.description().check(pin, piperine_embedded::PinFunction::Output)?;
        Ok(SecondPin { driven: Some(initial), pull: Pull::None })
    }

    fn open_drain(&mut self, pin: PinId, pull: Pull) -> Result<SecondOpenDrain, ConfigError> {
        self.description().check(pin, piperine_embedded::PinFunction::OpenDrain)?;
        Ok(SecondOpenDrain(SecondPin { driven: None, pull }))
    }
}

impl ProvidesAsyncGpio for SecondChip {
    type Input = SecondPin;
    type Output = SecondPin;

    fn input(&mut self, _pin: PinId, pull: Pull) -> Result<SecondPin, ConfigError> {
        Ok(SecondPin { driven: None, pull })
    }

    fn output(&mut self, _pin: PinId, initial: Level) -> Result<SecondPin, ConfigError> {
        Ok(SecondPin { driven: Some(initial), pull: Pull::None })
    }
}

impl ProvidesI2c for SecondChip {
    type I2c = SecondBus;

    fn i2c(&mut self, _pins: I2cPins, _config: &I2cConfig) -> Result<SecondBus, ConfigError> {
        Ok(SecondBus)
    }
}

impl ProvidesAsyncI2c for SecondChip {
    type I2c = SecondBus;

    fn i2c(&mut self, _pins: I2cPins, _config: &I2cConfig) -> Result<SecondBus, ConfigError> {
        Ok(SecondBus)
    }
}

impl ProvidesSpi for SecondChip {
    type Spi = SecondShifter;

    fn spi(&mut self, _pins: SpiPins, _config: &SpiConfig) -> Result<SecondShifter, ConfigError> {
        Ok(SecondShifter)
    }
}

impl ProvidesAsyncSpi for SecondChip {
    type Spi = SecondShifter;

    fn spi(&mut self, _pins: SpiPins, _config: &SpiConfig) -> Result<SecondShifter, ConfigError> {
        Ok(SecondShifter)
    }
}

impl ProvidesUart for SecondChip {
    type Uart = SecondSerial;

    fn uart(&mut self, pins: UartPins, _config: &UartConfig) -> Result<SecondSerial, ConfigError> {
        let sent = if pins.port.index() == 0 { self.console.clone() } else { SecondConsole::default() };
        Ok(SecondSerial { sent })
    }
}

impl ProvidesAsyncUart for SecondChip {
    type Uart = SecondSerial;

    fn uart(&mut self, _pins: UartPins, _config: &UartConfig) -> Result<SecondSerial, ConfigError> {
        Ok(SecondSerial { sent: self.console.clone() })
    }
}

impl ProvidesCan for SecondChip {
    type Can = SecondCan;

    fn can(&mut self, _pins: CanPins, _config: &CanConfig) -> Result<SecondCan, ConfigError> {
        Ok(SecondCan)
    }
}

impl ProvidesPwm for SecondChip {
    type Pwm = SecondChannel;

    fn pwm(&mut self, _timer: TimerId, _pin: PinId, _config: &PwmConfig) -> Result<SecondChannel, ConfigError> {
        Ok(SecondChannel::default())
    }
}

impl ProvidesPowerPwm for SecondChip {
    type PowerPwm = SecondPower;

    fn power_pwm(&mut self, timer: TimerId, _pins: LegPins, _config: &PowerPwmConfig) -> Result<SecondPower, ConfigError> {
        Ok(SecondPower { timer, leg: SecondChannel::default() })
    }
}

impl ProvidesBreakInput for SecondChip {
    fn break_input(&mut self, _pwm: &mut SecondPower, _config: &BreakConfig) -> Result<(), ConfigError> {
        Ok(())
    }
}

impl ProvidesAdc for SecondChip {
    type Adc = SecondConverter;

    fn adc(&mut self, _pin: AdcPin, _config: &AdcConfig) -> Result<SecondConverter, ConfigError> {
        Ok(SecondConverter)
    }
}

impl ProvidesAsyncAdc for SecondChip {
    type Adc = SecondConverter;

    fn adc(&mut self, _pin: AdcPin, _config: &AdcConfig) -> Result<SecondConverter, ConfigError> {
        Ok(SecondConverter)
    }
}

impl ProvidesAdcSequence for SecondChip {
    type Sequence = SecondConverter;

    fn adc_sequence(&mut self, _pins: &[AdcPin], _config: &AdcConfig) -> Result<SecondConverter, ConfigError> {
        Ok(SecondConverter)
    }
}

impl ProvidesTriggeredAdc for SecondChip {
    type Triggered = SecondConverter;

    fn triggered_adc(&mut self, _pin: AdcPin, _source: TriggerSource, _config: &AdcConfig) -> Result<SecondConverter, ConfigError> {
        Ok(SecondConverter)
    }
}

impl ProvidesAdcStream for SecondChip {
    type Stream = SecondConverter;

    fn adc_stream(&mut self, _pins: &[AdcPin], _rate: Hertz, _config: &AdcConfig) -> Result<SecondConverter, ConfigError> {
        Ok(SecondConverter)
    }
}

impl ProvidesDac for SecondChip {
    type Dac = SecondDac;

    fn dac(&mut self, _pin: DacPin, _config: &DacConfig) -> Result<SecondDac, ConfigError> {
        Ok(SecondDac)
    }
}

impl ProvidesTimer for SecondChip {
    type Timer = SecondCounter;

    fn timer(&mut self, _timer: TimerId, _period: Duration) -> Result<SecondCounter, ConfigError> {
        Ok(SecondCounter)
    }
}

impl ProvidesCapture for SecondChip {
    type Capture = SecondCounter;

    fn capture(&mut self, _timer: TimerId, _pin: PinId, _config: &CaptureConfig) -> Result<SecondCounter, ConfigError> {
        Ok(SecondCounter)
    }
}

impl ProvidesEncoder for SecondChip {
    type Encoder = SecondCounter;

    fn encoder(&mut self, _timer: TimerId, _pins: EncoderPins, _config: &EncoderConfig) -> Result<SecondCounter, ConfigError> {
        Ok(SecondCounter)
    }
}

impl ProvidesWatchdog for SecondChip {
    type Watchdog = SecondCounter;

    fn watchdog(&mut self, _timeout: Duration) -> Result<SecondCounter, ConfigError> {
        Ok(SecondCounter)
    }
}

impl ProvidesCalendar for SecondChip {
    type Calendar = SecondCounter;

    fn calendar(&mut self) -> Result<SecondCounter, ConfigError> {
        Ok(SecondCounter)
    }
}

impl ProvidesRandom for SecondChip {
    type Random = SecondCounter;

    fn random(&mut self) -> Result<SecondCounter, ConfigError> {
        Ok(SecondCounter)
    }
}

impl ProvidesInterrupts for SecondChip {
    type Interrupts = SecondInterrupts;

    fn interrupts(&mut self) -> &mut SecondInterrupts {
        &mut self.interrupts
    }
}

/// The types only the contract's own test names.
pub struct SecondPins;

impl SecondPins {
    /// A serial port `port` on two pins of the generic chip.
    pub fn uart(port: PortId) -> UartPins {
        UartPins { port, tx: ChipDescription::GENERIC.output_pin(1), rx: ChipDescription::GENERIC.input_pin(2) }
    }

    /// An edge interrupt of pin 3.
    pub fn edge() -> InterruptSource {
        InterruptSource::Pin(ChipDescription::GENERIC.input_pin(3), Edge::Rising)
    }
}
