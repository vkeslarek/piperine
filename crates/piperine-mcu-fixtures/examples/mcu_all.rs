//! The fixture library `mcu_all`: the cases of the kernel, chosen by the levels of the pads 40 and 41 at the start, with a
//! peripheral of each kind.
//!
//! With both low, `EveryPeripheral`: it needs the wires of `EveryPeripheral`'s documentation. With 40 high, `Boots`: a count
//! of the starts of the firmware in a `static` value, a pad held high and a wave committed ahead. With 41 high, `Transfer`:
//! lines each 10 µs and a transfer that ends after 150 µs, its record committed ahead.

use std::fmt::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use piperine_embedded::adc::{AdcConfig, AdcSequence, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::bus::{CanConfig, CanPins, I2cConfig, I2cPins, SpiConfig, SpiPins, UartConfig, UartPins};
use piperine_embedded::calendar::Calendar;
use piperine_embedded::can::{Frame, StandardId, nb::Can};
use piperine_embedded::capture::{CaptureConfig, EdgeCapture};
use piperine_embedded::chip::{
    Chip, ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesBreakInput, ProvidesCalendar, ProvidesCan, ProvidesCapture, ProvidesDac, ProvidesEncoder,
    ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesPwm, ProvidesRandom, ProvidesSpi, ProvidesTimer, ProvidesTriggeredAdc, ProvidesUart,
    ProvidesWatchdog,
};
use piperine_embedded::configuration::{Duration, Hertz, Level, PwmConfig};
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::StatefulOutputPin;
use piperine_embedded::hal::i2c::I2c;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::hal::spi::SpiBus;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::io::{Read, ReadReady, Write as WriteBytes};
use piperine_embedded::power_pwm::{BreakConfig, BreakInput, LegPins, PowerPwm, PowerPwmConfig, PwmEvent};
use piperine_embedded::random::RandomSource;
use piperine_embedded::timer::PeriodicTimer;
use piperine_embedded::watchdog::Watchdog;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::link::RecordStream;
use piperine_mcu::peripheral::{Attention, DriveCode, PadIndex, PadLevel, Peripheral, PeripheralBus};
use piperine_mcu::piperine_abi::layout::TextLeaf;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::serial::SERIAL_RECORD_BYTES;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

/// The chip.
const CHIP: ChipDescription = ChipDescription::GENERIC;

/// The firmware of the library: one of the three cases.
struct KernelCases;

impl SimulatedFirmware for KernelCases {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(chip: Simulated) -> ! {
        match chip.clock().on_bus(|bus| [40, 41].map(|pin| bus.level(PadIndex::of(PinId(pin))) == PadLevel::High)) {
            [true, _] => Boots::run(chip),
            [false, true] => HeldTransfer::run(chip),
            [false, false] => EveryPeripheral::run(chip),
        }
    }
}

/// The starts of the firmware so far, in this copy of the library.
static BOOTS: AtomicU32 = AtomicU32::new(0);

/// A wave on pad 9, an edge each 10 µs from its start, committed up to the window.
struct Wave {
    /// The next edge.
    next: Tick,
    /// From an edge to the next.
    half: Tick,
    /// The drive of the next edge.
    code: DriveCode,
}

impl Peripheral for Wave {
    /// Commits the edges up to the window, and asks to run again at its end.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while self.next <= bus.window() {
            bus.drive(PadIndex::of(PinId(9)), self.code, self.next.max(bus.now()));
            self.code = if self.code == DriveCode::High { DriveCode::Low } else { DriveCode::High };
            self.next = self.next.after(self.half);
        }
        Attention::at(if bus.window() > bus.now() { bus.window() } else { self.next })
    }
}

/// The case of a restart: prints the count of the starts, holds pad 8 high, drives a wave on pad 9, and prints the time
/// each millisecond.
struct Boots;

impl Boots {
    /// The case.
    fn run(mut chip: Simulated) -> ! {
        let mut console = chip.console();
        writeln!(console, "boot {} at {} us", BOOTS.fetch_add(1, Ordering::SeqCst) + 1, chip.uptime_us()).expect("a line cannot fail");
        let clock = Rc::clone(chip.clock());
        clock.on_bus(|bus| bus.drive(PadIndex::of(PinId(8)), DriveCode::High, bus.now()));
        clock.attach(Wave { next: clock.now(), half: clock.ticks(Duration::microseconds(10)), code: DriveCode::High });
        loop {
            chip.delay_ms(1);
            writeln!(console, "alive at {} us", chip.uptime_us()).expect("a line cannot fail");
        }
    }
}

/// A transfer of 150 µs, whose record is committed when it starts, for the instant it ends.
struct LongTransfer {
    /// The end.
    end: Tick,
    /// Whether the record is made.
    made: bool,
}

impl Peripheral for LongTransfer {
    /// Makes the record once, and asks for the end.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if !std::mem::replace(&mut self.made, true) {
            bus.record(RecordStream::Serial, TextLeaf::written("transfer ended", SERIAL_RECORD_BYTES), self.end);
        }
        if bus.now() < self.end { Attention::at(self.end) } else { Attention::IDLE }
    }
}

/// The case of a stop: a transfer of 150 µs and a line each 10 µs, both made ahead of the solver.
struct HeldTransfer;

impl HeldTransfer {
    /// The case.
    fn run(mut chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        let start = clock.now();
        clock.attach(LongTransfer { end: start.after(clock.ticks(Duration::microseconds(150))), made: false });
        for line in 0.. {
            let at = start.after(clock.ticks(Duration::microseconds(10 * line)));
            while clock.now() < at {
                chip.delay_ns(1_000);
            }
            clock.on_bus(|bus| bus.record(RecordStream::Serial, TextLeaf::written(&format!("line {line}"), SERIAL_RECORD_BYTES), bus.now()));
        }
        unreachable!("the lines never end")
    }
}

/// The ticks of the periodic timer its handler counted.
static TIMER_TICKS: AtomicU32 = AtomicU32::new(0);

/// The case of every peripheral: one of each kind, all at work at once, each telling what it got at each pass.
///
/// Its wires: pad 20 (UART TXD) to 21 (RXD), 22 (CAN TXD) to 23 (RXD), 25 (MOSI) to 26 (MISO), 30 (the PWM) to 31 (the
/// capture), 32 and 33 (outputs) to 34 and 35 (the encoder); pull-ups on 27 (SDA) and 28 (SCL); 38 (the break) low.
struct EveryPeripheral;

impl EveryPeripheral {
    /// Counts one tick of the timer.
    fn count_tick(_source: InterruptSource) {
        TIMER_TICKS.fetch_add(1, Ordering::SeqCst);
    }

    /// The case.
    fn run(mut chip: Simulated) -> ! {
        const REFUSED: &str = "the generic chip has every peripheral";
        TIMER_TICKS.store(0, Ordering::SeqCst);
        let mut console = chip.console();
        let mut pwm = chip.pwm(CHIP.timer(0), CHIP.output_pin(30), &PwmConfig::default().with_frequency(Hertz::kilo(50))).expect(REFUSED);
        pwm.set_duty_cycle_percent(30).expect("30 is a duty");
        let mut stage = chip
            .power_pwm(CHIP.power_timer(0), LegPins { high: CHIP.output_pin(36), low: CHIP.output_pin(37) }, &PowerPwmConfig::default())
            .expect(REFUSED);
        chip.break_input(&mut stage, &BreakConfig::at(CHIP.input_pin(38))).expect(REFUSED);
        stage.leg(0).set_duty_cycle_percent(40).expect("40 is a duty");
        stage.enable_outputs();
        let centre = stage.trigger(PwmEvent::PeriodCentre);
        let mut timer = chip.timer(CHIP.timer(1), Duration::microseconds(70)).expect(REFUSED);
        let source = timer.source();
        chip.interrupts().on(source, EveryPeripheral::count_tick);
        chip.interrupts().enable(source);
        let mut capture = chip.capture(CHIP.timer(2), CHIP.input_pin(31), &CaptureConfig::default()).expect(REFUSED);
        let mut phases = [32, 33].map(|pin| chip.output(CHIP.output_pin(pin), Level::Low).expect(REFUSED));
        let encoder = chip.encoder(CHIP.timer(3), EncoderPins { a: CHIP.input_pin(34), b: CHIP.input_pin(35) }, &EncoderConfig::default()).expect(REFUSED);
        let mut adc = chip.adc(CHIP.adc_pin(1), &AdcConfig::default()).expect(REFUSED);
        let mut sequence = chip.adc_sequence(&[CHIP.adc_pin(2), CHIP.adc_pin(3)], &AdcConfig::default()).expect(REFUSED);
        let mut triggered = chip.triggered_adc(CHIP.adc_pin(4), centre, &AdcConfig::default()).expect(REFUSED);
        let mut stream = chip.adc_stream(&[CHIP.adc_pin(5)], Hertz::kilo(20), &AdcConfig::default()).expect(REFUSED);
        let mut dac = chip.dac(CHIP.dac_pin(16), &DacConfig::default()).expect(REFUSED);
        let mut i2c = chip.i2c(I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(27), scl: CHIP.open_drain_pin(28) }, &I2cConfig::default()).expect(REFUSED);
        let spi_pins = SpiPins { bus: CHIP.spi_bus(0), sck: CHIP.output_pin(24), mosi: Some(CHIP.output_pin(25)), miso: Some(CHIP.input_pin(26)) };
        let mut spi = chip.spi(spi_pins, &SpiConfig::default()).expect(REFUSED);
        let mut uart = chip.uart(UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(20), rx: CHIP.input_pin(21) }, &UartConfig::default()).expect(REFUSED);
        let mut can = chip.can(CanPins { port: CHIP.can_port(0), tx: CHIP.output_pin(22), rx: CHIP.input_pin(23) }, &CanConfig::default()).expect(REFUSED);
        let mut calendar = chip.calendar().expect(REFUSED);
        calendar.set_seconds(1_000);
        let mut random = chip.random().expect(REFUSED);
        let mut pause = chip.delay();
        let mut watchdog = chip.watchdog(Duration::milliseconds(50)).expect(REFUSED);
        for pass in 0_u16.. {
            watchdog.feed();
            phases[usize::from(pass % 2)].toggle().expect("a toggle cannot fail");
            dac.write(pass % 256).expect("the code is of 8 bits");
            let mut codes = [0; 2];
            sequence.read(&mut codes).expect("two codes");
            let mut samples = [0; 2];
            stream.read(&mut samples).expect("two samples");
            writeln!(console, "{pass}: adc {:?} {codes:?} {samples:?} {:?}", adc.read(), triggered.next()).expect("a line cannot fail");
            let mut bytes = [pass as u8, 0x5a];
            spi.transfer_in_place(&mut bytes).expect("a transfer cannot fail");
            // No target answers: the bus says so.
            let written = i2c.write(0x44_u8, &[1, 2]);
            writeln!(console, "{pass}: spi {bytes:?} i2c {written:?}").expect("a line cannot fail");
            uart.write_all(&[pass as u8 ^ 0xa5]).expect("a byte goes out");
            uart.flush().expect("the byte is sent");
            let mut received = [0; 1];
            let count = if uart.read_ready().expect("the line has no error") { uart.read(&mut received).expect("a byte is there") } else { 0 };
            let frame = Frame::new(StandardId::MAX, &[pass as u8]).expect("one byte is a frame");
            let sent = can.transmit(&frame).is_ok();
            writeln!(console, "{pass}: uart {count} {received:?} can {sent}").expect("a line cannot fail");
            let mut drawn = [0; 4];
            random.fill(&mut drawn);
            let (edge, high) = (capture.edge(), capture.high_counts());
            writeln!(console, "{pass}: capture {edge:?} {high:?} encoder {} {} random {drawn:?}", encoder.count(), encoder.illegal_jumps()).expect("a line cannot fail");
            let ticks = TIMER_TICKS.load(Ordering::SeqCst);
            writeln!(console, "{pass}: ticks {ticks} tripped {} {} s at {} us", stage.tripped(), calendar.seconds(), chip.uptime_us()).expect("a line cannot fail");
            timer.wait();
            chip.block_on(piperine_embedded::hal_async::delay::DelayNs::delay_us(&mut pause, 5));
        }
        unreachable!("the passes never end")
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<KernelCases>()
}
