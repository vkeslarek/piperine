//! The contract of `piperine-embedded`: its re-exports are the original traits, a chip that is not the simulator's can
//! implement every capability, every configuration has a default in real units, a chip is constant data whose refusals
//! name what was asked, and what must not build does not (`refused_build`).

mod refused_build;
mod second_chip;

use std::panic::{AssertUnwindSafe, catch_unwind};

use piperine_embedded::adc::{AdcConfig, AdcSequence, AsyncOneShot, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::asynch::{ProvidesAsyncAdc, ProvidesAsyncGpio, ProvidesAsyncI2c, ProvidesAsyncSpi, ProvidesAsyncUart};
use piperine_embedded::bus::{BitOrder, CanConfig, CanPins, I2cConfig, I2cPins, Parity, SpiConfig, SpiPins, StopBits, UartConfig};
use piperine_embedded::calendar::Calendar;
use piperine_embedded::capture::{CaptureConfig, EdgeCapture};
use piperine_embedded::configuration::Edge;
use piperine_embedded::conformance::{I2cJumpers, Jig, PwmJumpers, Suite};
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::{ChipDescription, PeripheralKind, PinDescription, PinFunction, SupplyBank};
use piperine_embedded::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};
use piperine_embedded::interrupt::InterruptTable;
use piperine_embedded::power_pwm::{Alignment, BreakConfig, BreakInput, DeadTime, LegPins, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use piperine_embedded::random::RandomSource;
use piperine_embedded::timer::PeriodicTimer;
use piperine_embedded::watchdog::Watchdog;
use piperine_embedded::{
    Chip, ConfigError, Duration, Hertz, Level, PinId, ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesBreakInput, ProvidesCalendar,
    ProvidesCan, ProvidesCapture, ProvidesDac, ProvidesEncoder, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesPwm,
    ProvidesRandom, ProvidesSpi, ProvidesTimer, ProvidesTriggeredAdc, ProvidesUart, ProvidesWatchdog, Pull, PwmConfig,
};
use second_chip::{IDLE, SecondChip, SecondPins};

/// The source of the suite, whose documentation of `Jig` is the table of jumpers.
const CONFORMANCE: &str = include_str!("../../src/conformance.rs");

/// The generic chip, as a constant of a firmware's wiring.
const GENERIC: ChipDescription = ChipDescription::GENERIC;

/// One generic use of each capability: each method is bounded by the capability alone and uses the driver by its trait.
struct Uses;

impl Uses {
    fn gpio<C: ProvidesGpio>(chip: &mut C) {
        use piperine_embedded::hal::digital::{InputPin, OutputPin, StatefulOutputPin};
        let mut input = chip.input(GENERIC.input_pin(1), Pull::Up).expect("an input");
        assert!(input.is_high().expect("a level"), "an input with nothing on it reads its pull");
        let mut output = chip.output(GENERIC.output_pin(2), Level::High).expect("an output");
        assert!(output.is_set_high().expect("a level"), "an output starts at its initial level");
        let mut open = chip.open_drain(GENERIC.open_drain_pin(3), Pull::Up).expect("an open-drain pin");
        open.set_low().expect("a write");
        assert!(open.is_low().expect("a level"), "an open-drain pin driven low reads low");
    }

    fn async_gpio<C: ProvidesAsyncGpio>(chip: &mut C) {
        use piperine_embedded::hal_async::digital::Wait;
        let mut input = chip.input(GENERIC.input_pin(1), Pull::None).expect("an input");
        drop(input.wait_for_high());
    }

    fn i2c<C: ProvidesI2c>(chip: &mut C) {
        use piperine_embedded::hal::i2c::I2c;
        let pins = I2cPins { bus: GENERIC.i2c_bus(0), sda: GENERIC.open_drain_pin(4), scl: GENERIC.open_drain_pin(5) };
        let mut bus = chip.i2c(pins, &I2cConfig::default()).expect("a bus");
        assert!(bus.write(0x44, &[0]).is_err(), "no device answers");
    }

    fn async_i2c<C: ProvidesAsyncI2c>(chip: &mut C) {
        use piperine_embedded::hal_async::i2c::I2c;
        let pins = I2cPins { bus: GENERIC.i2c_bus(1), sda: GENERIC.open_drain_pin(6), scl: GENERIC.open_drain_pin(7) };
        let mut bus = chip.i2c(pins, &I2cConfig::default()).expect("a bus");
        drop(bus.write(0x44, &[0]));
    }

    fn spi<C: ProvidesSpi>(chip: &mut C) {
        use piperine_embedded::hal::spi::SpiBus;
        let pins = SpiPins { bus: GENERIC.spi_bus(0), sck: GENERIC.output_pin(8), mosi: Some(GENERIC.output_pin(9)), miso: None };
        let mut bus = chip.spi(pins, &SpiConfig::default()).expect("a bus");
        bus.write(&[1]).expect("a write");
    }

    fn async_spi<C: ProvidesAsyncSpi>(chip: &mut C) {
        use piperine_embedded::hal_async::spi::SpiBus;
        let pins = SpiPins { bus: GENERIC.spi_bus(1), sck: GENERIC.output_pin(10), mosi: None, miso: Some(GENERIC.input_pin(11)) };
        let mut bus = chip.spi(pins, &SpiConfig::default()).expect("a bus");
        drop(bus.flush());
    }

    fn uart<C: ProvidesUart>(chip: &mut C) {
        use piperine_embedded::io::Write;
        let mut port = chip.uart(SecondPins::uart(GENERIC.uart_port(0)), &UartConfig::default()).expect("a port");
        port.write_all(b"sent").expect("a write");
    }

    fn async_uart<C: ProvidesAsyncUart>(chip: &mut C) {
        use piperine_embedded::io_async::Write;
        let mut port = chip.uart(SecondPins::uart(GENERIC.uart_port(1)), &UartConfig::default()).expect("a port");
        drop(port.flush());
    }

    fn can<C: ProvidesCan>(chip: &mut C) {
        use piperine_embedded::can::blocking::Can;
        let pins = CanPins { port: GENERIC.can_port(0), tx: GENERIC.output_pin(12), rx: GENERIC.input_pin(13) };
        let mut controller = chip.can(pins, &CanConfig::default()).expect("a controller");
        assert!(controller.receive().is_err(), "nothing was received");
    }

    fn pwm<C: ProvidesPwm>(chip: &mut C) {
        use piperine_embedded::hal::pwm::SetDutyCycle;
        let mut channel = chip.pwm(GENERIC.timer(0), GENERIC.output_pin(14), &PwmConfig::default()).expect("a channel");
        channel.set_duty_cycle_percent(50).expect("a duty");
    }

    fn power<C: ProvidesBreakInput>(chip: &mut C) {
        let legs = LegPins { high: GENERIC.output_pin(15), low: GENERIC.output_pin(20) };
        let mut pwm = chip.power_pwm(GENERIC.power_timer(0), legs, &PowerPwmConfig::default()).expect("a PWM");
        chip.break_input(&mut pwm, &BreakConfig::at(GENERIC.input_pin(21))).expect("a break input");
        assert!(!pwm.tripped(), "no break");
        assert_eq!(pwm.trigger(PwmEvent::PeriodCentre).timer(), GENERIC.power_timer(0));
    }

    fn plain_power<C: ProvidesPowerPwm>(chip: &mut C) {
        let legs = LegPins { high: GENERIC.output_pin(22), low: GENERIC.output_pin(23) };
        let mut pwm = chip.power_pwm(GENERIC.power_timer(1), legs, &PowerPwmConfig::default()).expect("a PWM");
        assert!(pwm.period_counts() > 0, "a period has counts");
        pwm.enable_outputs();
    }

    fn converters<C>(chip: &mut C)
    where
        C: ProvidesAdc + ProvidesAdcSequence + ProvidesAdcStream + ProvidesTriggeredAdc + ProvidesDac + ProvidesPowerPwm,
    {
        let pin = GENERIC.adc_pin(0);
        let config = AdcConfig::default();
        let mut one = ProvidesAdc::adc(chip, pin, &config).expect("an input");
        assert_eq!(OneShot::read(&mut one).expect("a code"), 0);
        let mut sequence = chip.adc_sequence(&[pin], &config).expect("a sequence");
        let mut codes = [7_u16];
        AdcSequence::read(&mut sequence, &mut codes).expect("codes");
        assert_eq!(codes, [0]);
        let legs = LegPins { high: GENERIC.output_pin(24), low: GENERIC.output_pin(25) };
        let pwm = chip.power_pwm(GENERIC.power_timer(2), legs, &PowerPwmConfig::default()).expect("a PWM");
        let mut triggered = chip.triggered_adc(pin, pwm.trigger(PwmEvent::PeriodStart), &config).expect("a triggered input");
        assert_eq!(triggered.next().expect("a code"), 0);
        let mut stream = chip.adc_stream(&[pin], Hertz::kilo(1), &config).expect("a stream");
        SampleStream::read(&mut stream, &mut codes).expect("codes");
        let mut dac = chip.dac(GENERIC.dac_pin(16), &DacConfig::default()).expect("an output");
        assert!(dac.write(dac.max_code()).is_ok() && dac.write(dac.max_code() + 1).is_err(), "a code over the full scale is refused");
    }

    fn async_adc<C: ProvidesAsyncAdc>(chip: &mut C) {
        let mut input = chip.adc(GENERIC.adc_pin(1), &AdcConfig::default()).expect("an input");
        drop(AsyncOneShot::read(&mut input));
    }

    fn timers<C>(chip: &mut C)
    where
        C: ProvidesTimer + ProvidesCapture + ProvidesEncoder + ProvidesWatchdog + ProvidesCalendar + ProvidesRandom + ProvidesInterrupts,
    {
        let mut timer = chip.timer(GENERIC.timer(1), Duration::milliseconds(1)).expect("a timer");
        assert!(!timer.elapsed());
        let mut capture = chip.capture(GENERIC.timer(2), GENERIC.input_pin(26), &CaptureConfig::default()).expect("a capture");
        assert_eq!(capture.edge(), None);
        let pins = EncoderPins { a: GENERIC.input_pin(27), b: GENERIC.input_pin(28) };
        let encoder = chip.encoder(GENERIC.timer(3), pins, &EncoderConfig::default()).expect("an encoder");
        assert_eq!(encoder.count(), 0);
        chip.watchdog(Duration::milliseconds(5)).expect("a watchdog").feed();
        assert_eq!(chip.calendar().expect("a calendar").seconds(), 0);
        let mut bytes = [0_u8; 2];
        chip.random().expect("a random source").fill(&mut bytes);
        let source = SecondPins::edge();
        chip.interrupts().on(source, |_| {});
        chip.interrupts().enable(source);
    }
}

/// Bounds written with the re-exports, called on types that implement the original traits.
struct Originals;

impl Originals {
    fn delay<T: piperine_embedded::hal::delay::DelayNs>(mut delay: T) {
        delay.delay_ns(1);
    }

    fn async_delay<T: piperine_embedded::hal_async::delay::DelayNs>(mut delay: T) {
        drop(delay.delay_ns(1));
    }

    fn polled<T: piperine_embedded::hal_nb::serial::Read<u8>>(mut port: T) -> bool {
        matches!(port.read(), Err(piperine_embedded::nb::Error::WouldBlock))
    }

    fn async_bytes<T: piperine_embedded::io_async::Read>(mut port: T) {
        let mut byte = [0];
        drop(port.read(&mut byte));
    }

    fn old_bytes<T: piperine_embedded::io_06::Write>(mut port: T) -> bool {
        port.write(b"x").is_ok()
    }

    fn old_async_bytes<T: piperine_embedded::io_async_06::Write>(mut port: T) {
        drop(port.write(b"x"));
    }
}

/// A type of the original crates, named by their own paths.
struct Original;

impl embedded_hal::delay::DelayNs for Original {
    fn delay_ns(&mut self, _ns: u32) {}
}

impl embedded_hal_async::delay::DelayNs for Original {
    async fn delay_ns(&mut self, _ns: u32) {}
}

impl embedded_hal_nb::serial::ErrorType for Original {
    type Error = core::convert::Infallible;
}

impl embedded_hal_nb::serial::Read<u8> for Original {
    fn read(&mut self) -> nb::Result<u8, core::convert::Infallible> {
        Err(nb::Error::WouldBlock)
    }
}

impl embedded_io::ErrorType for Original {
    type Error = core::convert::Infallible;
}

impl embedded_io_async::Read for Original {
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, core::convert::Infallible> {
        Ok(0)
    }
}

impl embedded_io_06::ErrorType for Original {
    type Error = core::convert::Infallible;
}

impl embedded_io_06::Write for Original {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, core::convert::Infallible> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> Result<(), core::convert::Infallible> {
        Ok(())
    }
}

impl embedded_io_async_06::Write for Original {
    async fn write(&mut self, bytes: &[u8]) -> Result<usize, core::convert::Infallible> {
        Ok(bytes.len())
    }
}

#[test]
fn a_type_of_the_original_crates_meets_the_re_exports() {
    Originals::delay(Original);
    Originals::async_delay(Original);
    assert!(Originals::polled(Original));
    Originals::async_bytes(Original);
    assert!(Originals::old_bytes(Original));
    Originals::old_async_bytes(Original);
    // The same type, not a copy: a value of one is a value of the other.
    let io: piperine_embedded::io::ErrorKind = embedded_io::ErrorKind::Other;
    let can: piperine_embedded::can::ErrorKind = embedded_can::ErrorKind::Overrun;
    assert_eq!((io, can), (embedded_io::ErrorKind::Other, embedded_can::ErrorKind::Overrun));
}

#[test]
fn a_second_chip_implements_every_capability() {
    let mut chip = SecondChip::default();
    Uses::gpio(&mut chip);
    Uses::async_gpio(&mut chip);
    Uses::i2c(&mut chip);
    Uses::async_i2c(&mut chip);
    Uses::spi(&mut chip);
    Uses::async_spi(&mut chip);
    Uses::uart(&mut chip);
    Uses::async_uart(&mut chip);
    Uses::can(&mut chip);
    Uses::pwm(&mut chip);
    Uses::power(&mut chip);
    Uses::plain_power(&mut chip);
    Uses::converters(&mut chip);
    Uses::async_adc(&mut chip);
    Uses::timers(&mut chip);
    assert_eq!(chip.console.text(), "sent", "what port 0 sent");
}

#[test]
fn every_configuration_has_a_default_in_real_units() {
    let adc = AdcConfig::default();
    assert_eq!((adc.resolution_bits, adc.reference, adc.sample_time_ns), (None, None, 1_000));
    assert_eq!(DacConfig::default().reference, None);
    assert_eq!(PwmConfig::default().frequency, Hertz(1_000));
    let power = PowerPwmConfig::default();
    assert_eq!((power.frequency, power.alignment, power.update), (Hertz(100_000), Alignment::Edge, UpdatePoint::PeriodStart));
    assert_eq!(power.dead_time, DeadTime { rising_ns: 100, falling_ns: 100 });
    assert_eq!((power.idle.high, power.idle.low), (Level::Low, Level::Low));
    let brake = BreakConfig::at(GENERIC.input_pin(0));
    assert_eq!((brake.active, brake.filter_ns), (Level::High, 0));
    let i2c = I2cConfig::default();
    assert_eq!((i2c.frequency, i2c.timeout_us), (Hertz(100_000), 25_000));
    let spi = SpiConfig::default();
    assert_eq!((spi.frequency, spi.mode, spi.bit_order), (Hertz(1_000_000), piperine_embedded::hal::spi::MODE_0, BitOrder::MostSignificantFirst));
    let uart = UartConfig::default();
    assert_eq!((uart.baud, uart.data_bits, uart.parity, uart.stop_bits, uart.receive_buffer), (115_200, 8, Parity::None, StopBits::One, 128));
    let can = CanConfig::default();
    assert_eq!((can.bit_rate, can.sample_point_percent), (500_000, 80));
    let capture = CaptureConfig::default();
    assert_eq!((capture.edge, capture.prescale), (Edge::Rising, 1));
    assert_eq!(EncoderConfig::default().filter_ns, 0);
}

#[test]
fn the_escape_hatch_gives_the_native_peripherals() {
    let mut chip = SecondChip::default();
    chip.native().register = 7;
    assert_eq!(chip.native().register, 7, "what was written to the backend's own peripheral is there");
}

#[test]
fn the_generic_description_is_a_constant() {
    const LED: PinId = GENERIC.output_pin(5);
    assert_eq!(LED, PinId(5));
    assert_eq!((GENERIC.name, GENERIC.pads, GENERIC.pins.len()), ("generic", 64, 64));
    assert_eq!(GENERIC.pins[34].name, "GPIO34");
    assert_eq!((GENERIC.peripherals.adc_channels, GENERIC.peripherals.dac_channels), (16, 4));
    assert_eq!((GENERIC.adc.bits, GENERIC.dac.bits), (12, 8));
}

#[test]
fn what_the_description_lacks_is_an_error_naming_it() {
    let small = ChipDescription::generic(8, 2, 0);
    let refused = [
        (small.check(PinId(9), PinFunction::Input), "the chip has no pin 9"),
        (small.check(PinId(3), PinFunction::Adc { converter: 0, channel: 3 }), "pin 3 cannot be an ADC input"),
        (small.check_instance(PeripheralKind::DacChannel, 0), "the chip has no DAC channel 0"),
        (small.check_instance(PeripheralKind::I2c, 4), "the chip has no I2C bus 4"),
    ];
    for (result, message) in refused {
        let error: ConfigError = result.expect_err(message);
        assert_eq!(error.to_string(), message);
    }
    assert_eq!(small.check(PinId(1), PinFunction::Adc { converter: 0, channel: 1 }), Ok(()));
}

/// One pin that is an input alone and has no pull resistor, as a chip described outside the toolkit may state.
const BARE_PINS: &[PinDescription] =
    &[PinDescription { id: PinId(0), name: "P0", bank: SupplyBank("VDD"), has_pull: false, functions: &[PinFunction::Input] }];

#[test]
fn a_pull_is_refused_on_a_pin_that_has_no_resistor() {
    let chip = ChipDescription { pins: BARE_PINS, pads: 1, ..GENERIC };
    for pull in [Pull::Up, Pull::Down] {
        assert_eq!(chip.check_pull(PinId(0), pull), Err(ConfigError::NoPull { pin: PinId(0) }));
    }
    assert_eq!(chip.check_pull(PinId(0), Pull::None), Ok(()));
    assert_eq!(GENERIC.check_pull(PinId(0), Pull::Up), Ok(()));
}

/// A run of the suite on the second chip, which never returns: it ends at the panic of its idle pause.
struct SuiteRun;

impl SuiteRun {
    /// The lines the suite wrote to the console of `jig`.
    fn lines(jig: &Jig) -> Vec<String> {
        let chip = SecondChip::default();
        let console = chip.console.clone();
        let ended: std::thread::Result<()> = catch_unwind(AssertUnwindSafe(|| Suite::run(chip, jig)));
        let panic = ended.expect_err("the suite never returns");
        assert_eq!(panic.downcast_ref::<String>().map(String::as_str), Some(IDLE), "it ends idle");
        console.text().lines().map(str::to_string).collect()
    }

    /// Every jumper, each on pins of its own of the generic chip.
    fn whole_jig() -> Jig {
        Jig::with_console(SecondPins::uart(GENERIC.uart_port(0)))
            .with_gpio_loop(GENERIC.output_pin(10), GENERIC.input_pin(11))
            .with_pulls(GENERIC.input_pin(12), GENERIC.input_pin(13))
            .with_open_drain(GENERIC.open_drain_pin(14))
            .with_adc_loop(GENERIC.output_pin(15), GENERIC.adc_pin(0))
            .with_pwm(PwmJumpers {
                timer: GENERIC.power_timer(0),
                legs: LegPins { high: GENERIC.output_pin(16), low: GENERIC.output_pin(17) },
                sense_high: GENERIC.input_pin(18),
                sense_low: GENERIC.input_pin(19),
            })
            .with_uart_loop(SecondPins::uart(GENERIC.uart_port(1)))
            .with_i2c(I2cJumpers {
                pins: I2cPins { bus: GENERIC.i2c_bus(0), sda: GENERIC.open_drain_pin(20), scl: GENERIC.open_drain_pin(21) },
                target: 0x44,
                absent: 0x13,
            })
    }
}

#[test]
fn the_suite_reports_a_line_per_check() {
    let lines = SuiteRun::lines(&SuiteRun::whole_jig());
    // The second chip has nothing wired: an input reads its pull, so the two pulls pass; a released open drain reads its
    // pull-up and a driven one reads low, so it passes; no I2C device answers, so the absent address passes and the
    // target fails. The loop reads low for high, the converter reads 0 while the pin is high, the sense inputs never
    // rise and the looped port receives nothing.
    let passed = ["gpio.pulls", "gpio.open_drain", "i2c.absent_address_is_not_acknowledged"];
    assert_eq!(lines.len(), Suite::CHECKS.len(), "a line per check: {lines:#?}");
    for (line, check) in lines.iter().zip(Suite::CHECKS) {
        if passed.contains(&check) {
            assert_eq!(line, &format!("PASS {check}"));
        } else {
            assert!(line.starts_with(&format!("FAIL {check}: ")), "{line}");
        }
    }
    // A jig with a console alone: every check fails for the jumper it lacks, and all of them are reported.
    let lines = SuiteRun::lines(&Jig::with_console(SecondPins::uart(GENERIC.uart_port(0))));
    let jumpers = ["gpio_loop", "pulls", "open_drain", "adc_loop", "pwm", "pwm", "pwm", "uart_loop", "i2c", "i2c"];
    let expected: Vec<String> =
        Suite::CHECKS.iter().zip(jumpers).map(|(check, jumper)| format!("FAIL {check}: the jig names no jumper `{jumper}`")).collect();
    assert_eq!(lines, expected);
}

#[test]
fn every_jumper_of_the_jig_is_documented() {
    let from = CONFORMANCE.find("pub struct Jig {").expect("the jig");
    let body = &CONFORMANCE[from..];
    let body = &body[..body.find("\n}").expect("its end")];
    let fields: Vec<&str> = body.lines().filter_map(|line| line.trim().strip_prefix("pub ")?.split_once(':')).map(|(name, _)| name).collect();
    assert_eq!(fields.len(), 8, "{fields:?}");
    let table: Vec<&str> = CONFORMANCE[..from].lines().filter(|line| line.starts_with("/// | `")).collect();
    for field in fields {
        assert!(table.iter().any(|row| row.starts_with(&format!("/// | `{field}` |"))), "`{field}` has a row in the table of jumpers");
    }
    for check in Suite::CHECKS {
        assert!(table.iter().any(|row| row.contains(&format!("`{check}`"))), "`{check}` is in the table");
    }
}
