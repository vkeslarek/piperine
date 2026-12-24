//! I2C, SPI and CAN, bit by bit.

use std::cell::RefCell;
use std::fmt::Write;
use std::rc::Rc;

use piperine_embedded::bus::{BitOrder, CanConfig, CanPins, I2cConfig, I2cPins, SpiConfig, SpiPins};
use piperine_embedded::can::{ExtendedId, Frame, Id, StandardId, blocking};
use piperine_embedded::chip::{Chip, ProvidesCan, ProvidesGpio, ProvidesI2c, ProvidesSpi};
use piperine_embedded::configuration::{Hertz, Level};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::i2c::{I2c, Operation};
use piperine_embedded::hal::spi::{MODE_0, MODE_1, MODE_2, MODE_3, Operation as SpiOperation, SpiBus, SpiDevice};
use piperine_mcu::drivers::can::{CanFrame, SimulatedCan};
use piperine_mcu::drivers::i2c::SimulatedI2c;
use piperine_mcu::drivers::spi::SimulatedSpi;
use piperine_mcu::drivers::spi_device::SimulatedSpiDevice;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{Attention, DriveCode, PadIndex, Peripheral, PeripheralBus};
use piperine_mcu::peripherals::i2c_controller::{I2cAddress, I2cController, I2cOperation};
use piperine_mcu::shape::McuShape;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

use crate::bench::{Bench, CHIP, Core};

/// The data pad of every I2C bench.
const SDA: u64 = 0;
/// The clock pad of every I2C bench.
const SCL: u64 = 1;

/// The I2C bus 0 on pads 0 and 1 at 100 kHz: a period of 10000 ticks of 1 ns, low and high of 5000 each.
struct TwoWire;

impl TwoWire {
    /// The controller.
    fn controller(chip: &mut Simulated) -> SimulatedI2c {
        let pins = I2cPins { bus: CHIP.i2c_bus(0), sda: PinId(SDA as u8), scl: PinId(SCL as u8) };
        chip.i2c(pins, &I2cConfig::default()).expect("the bus is free")
    }

    /// Both lines high from tick 1, then SDA taking each of `levels` at its tick (in increasing order): what a target and
    /// the pull-ups make of the wires where the test needs it, the acknowledges and the bits read.
    fn wires(bench: &mut Bench, levels: &[(u64, u8)]) {
        bench.set_level("top.mcu", SCL, 1, 1);
        bench.set_level("top.mcu", SDA, 1, 1);
        for &(at, level) in levels {
            bench.set_level("top.mcu", SDA, level, at);
        }
    }

    /// What the controller put on the wires: `S` for a start, `P` for a stop, and each byte in hexadecimal with the ninth
    /// bit as it drove it (`+` pulled low, `-` released). A bit is what SDA is driven with when SCL is released.
    fn decoded(bench: &Bench) -> Vec<String> {
        let mut events: Vec<(u64, u64, u8)> = Vec::new();
        for pad in [SDA, SCL] {
            events.extend(bench.drive("top.mcu", pad).into_iter().map(|(tick, code)| (tick, pad, code)));
        }
        events.sort_unstable();
        let (mut sda, mut scl) = (2u8, 2u8);
        let mut bits: Vec<u8> = Vec::new();
        let mut found = Vec::new();
        for (_, pad, code) in events {
            if pad == SCL {
                scl = code;
                if scl == 2 {
                    bits.push(u8::from(sda == 2));
                }
                if bits.len() == 9 {
                    let byte = bits[..8].iter().fold(0u8, |byte, bit| byte << 1 | bit);
                    found.push(format!("{byte:02X}{}", if bits[8] == 0 { "+" } else { "-" }));
                    bits.clear();
                }
            } else {
                sda = code;
                if scl == 2 {
                    found.push(if code == 0 { "S" } else { "P" }.to_string());
                    bits.clear();
                }
            }
        }
        found
    }

    /// The lines the firmware printed.
    fn lines(bench: &Bench) -> Vec<String> {
        bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect()
    }
}

/// Writes `A5` to the target `50` and reads one byte back, at 10 µs.
struct WriteThenRead;

impl SimulatedFirmware for WriteThenRead {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut i2c = TwoWire::controller(&mut chip);
        chip.delay_us(10);
        let mut read = [0u8; 1];
        let result = i2c.write_read(0x50u8, &[0xA5], &mut read);
        writeln!(chip.console(), "{result:?} {:02x}", read[0]).expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn an_i2c_transaction_is_the_waveform_of_its_contract() {
    // 100 kHz at 1 ns: low = high = 5000, SDA set 2500 into the low time. The start pulls SDA low at 10000 and lasts
    // the high time, to 15000. Then each bit slot of 10000 ticks: SCL low at b, SDA at b + 2500, SCL released at
    // b + 5000, read at b + 10000. A0 is 1010 0000 (15000 to 95000), its acknowledge 95000; A5 is 1010 0101 (105000 to
    // 175000), its acknowledge 185000. The repeated start at 195000: SCL low, SDA released 197500, SCL released 200000,
    // SDA low 205000 (a low time later), to 210000. A1 is 1010 0001 (210000 to 280000), acknowledge 290000; the byte
    // 3C, 0011 1100, is read at 300000 to 370000 and not acknowledged (380000). The stop at 390000: SDA low 392500, SCL
    // released 395000, SDA released 400000.
    let mut bench = Bench::of::<WriteThenRead>();
    bench.start(true).expect("the transient starts");
    // The acknowledges are read at 105000, 195000 and 300000; the data bit k of 3C at 310000 + 10000 k.
    TwoWire::wires(
        &mut bench,
        &[
            (100_000, 0),
            (115_000, 1),
            (190_000, 0),
            (200_000, 1),
            (295_000, 0),
            (305_000, 0),
            (325_000, 1),
            (365_000, 0),
            (385_000, 1),
        ],
    );
    bench.run_until(500_000).expect("the firmware runs");
    let sda = [
        (10_000, 0),
        (17_500, 2),
        (27_500, 0),
        (37_500, 2),
        (47_500, 0),
        (97_500, 2),
        (117_500, 0),
        (127_500, 2),
        (137_500, 0),
        (157_500, 2),
        (167_500, 0),
        (177_500, 2),
        (205_000, 0),
        (212_500, 2),
        (222_500, 0),
        (232_500, 2),
        (242_500, 0),
        (282_500, 2),
        (392_500, 0),
        (400_000, 2),
    ];
    assert_eq!(bench.drive("top.mcu", SDA), sda, "SDA, bit by bit");
    let bit_slots = (0..18).map(|k| 15_000 + 10_000 * k).chain([195_000]).chain((0..18).map(|k| 210_000 + 10_000 * k)).chain([390_000]);
    let scl: Vec<(u64, u8)> = bit_slots.flat_map(|b| [(b, 0), (b + 5_000, 2)]).collect();
    assert_eq!(bench.drive("top.mcu", SCL), scl, "SCL, bit by bit");
    assert_eq!(TwoWire::lines(&bench), ["Ok(()) 3c"]);
}

/// Reads one byte of the ten-bit target `2A5` at 10 µs, then writes `42` to it and reads again, 200 µs later.
struct TenBit;

impl SimulatedFirmware for TenBit {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut i2c = TwoWire::controller(&mut chip);
        chip.delay_us(10);
        let mut read = [0u8; 1];
        let alone = i2c.read(0x2A5u16, &mut read);
        chip.delay_us(200);
        let both = i2c.transaction(0x2A5u16, &mut [Operation::Write(&[0x42]), Operation::Read(&mut read)]);
        writeln!(chip.console(), "{alone:?} {both:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_ten_bit_address_is_two_bytes() {
    // 2A5 is 10 1010 0101: the first byte 11110 10 0 = F4, the second A5; to read, F5 after a repeated start. A read
    // alone gives the whole address first; after a write of the same transaction, F5 alone.
    // Every acknowledge of a target byte must read low and no other bit matters here (a controller reads nothing of
    // the bits it sends): SDA is high but in those nine-bit slots. The read alone starts at 10000, its bits from 15000:
    // F4 acknowledged in the slot 95000, A5 in 185000, repeated start 195000 to 210000, F5 in 290000. Byte 300000 to
    // 390000 (FF), stop 390000 to 400000. The wait of 200 µs ends at 600000: start to 605000, F4 in 685000, A5 in
    // 775000, 42 in 865000, repeated start 875000 to 890000, F5 in 970000.
    let mut bench = Bench::of::<TenBit>();
    bench.start(true).expect("the transient starts");
    let acknowledges = [95_000u64, 185_000, 290_000, 685_000, 775_000, 865_000, 970_000];
    let levels: Vec<(u64, u8)> = acknowledges.iter().flat_map(|slot| [(slot + 5_000, 0), (slot + 12_000, 1)]).collect();
    TwoWire::wires(&mut bench, &levels);
    bench.run_until(1_200_000).expect("the firmware runs");
    let wanted = ["S", "F4-", "A5-", "S", "F5-", "FF-", "P", "S", "F4-", "A5-", "42-", "S", "F5-", "FF-", "P"];
    assert_eq!(TwoWire::decoded(&bench), wanted);
    assert_eq!(TwoWire::lines(&bench), ["Ok(()) Ok(())"]);
}

/// Writes `11` to `50` at 10 µs, then again 100 µs after that transaction ends.
struct Refused;

impl SimulatedFirmware for Refused {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut i2c = TwoWire::controller(&mut chip);
        chip.delay_us(10);
        let address = i2c.write(0x50u8, &[0x11]);
        chip.delay_us(100);
        let data = i2c.write(0x50u8, &[0x11]);
        writeln!(chip.console(), "{address:?}").expect("a line cannot fail");
        writeln!(chip.console(), "{data:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_missing_acknowledge_names_the_address_or_the_data() {
    // The first: start 10000, bits from 15000, the acknowledge slot of the address 95000, read high at 105000: a stop
    // at 105000, done at 115000. 100 µs later, 215000: start, bits from 220000; the address acknowledge slot is 300000,
    // read low at 310000; the data byte 310000 to 390000, its acknowledge read high at 400000.
    let mut bench = Bench::of::<Refused>();
    bench.start(true).expect("the transient starts");
    TwoWire::wires(&mut bench, &[(305_000, 0), (315_000, 1)]);
    bench.run_until(600_000).expect("the firmware runs");
    assert_eq!(TwoWire::decoded(&bench), ["S", "A0-", "P", "S", "A0-", "11-", "P"]);
    assert_eq!(TwoWire::lines(&bench), ["Err(NoAcknowledge(Address))", "Err(NoAcknowledge(Data))"]);
}

/// Another device on the I2C lines, by a script: pad 2 is its SDA and pad 3 its SCL, each tied to the controller's.
struct ScriptedTarget(Vec<(u64, u8, DriveCode)>);

impl Peripheral for ScriptedTarget {
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while let Some((at, pin, code)) = self.0.first().copied() {
            if Tick(at) > bus.now() {
                return Attention::at(Tick(at));
            }
            bus.drive(PadIndex::of(PinId(pin)), code, bus.now());
            self.0.remove(0);
        }
        Attention::IDLE
    }
}

/// Addresses `50` with no data at 10 µs, on a bus whose target holds the clock from 97 µs, in the low time before the
/// acknowledge: to 130 µs, acknowledging, or for ever when `FOR_EVER`. The timeout is 50 µs.
struct HeldClock<const FOR_EVER: bool>;

impl<const FOR_EVER: bool> SimulatedFirmware for HeldClock<FOR_EVER> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut script = vec![(97_000, 3, DriveCode::Low), (98_000, 2, DriveCode::Low)];
        if !FOR_EVER {
            script.extend([(130_000, 3, DriveCode::Released), (137_000, 2, DriveCode::Released)]);
        }
        chip.clock().attach(ScriptedTarget(script));
        chip.clock().touch();
        let pins = I2cPins { bus: CHIP.i2c_bus(0), sda: PinId(SDA as u8), scl: PinId(SCL as u8) };
        let mut i2c = chip.i2c(pins, &I2cConfig::default().with_timeout_us(50)).expect("the bus is free");
        chip.delay_us(10);
        let result = i2c.write(0x50u8, &[]);
        let ended = chip.clock().now().0;
        writeln!(chip.console(), "{result:?} at {ended}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

impl<const FOR_EVER: bool> HeldClock<FOR_EVER> {
    /// The bench of the firmware, run to 400 µs.
    fn bench() -> Bench {
        let mut bench = Bench::with(vec![Core::of::<HeldClock<FOR_EVER>>("top.mcu", &[]).expect("the core creates").tied(2, 2)]);
        bench.start(true).expect("the transient starts");
        bench.run_until(400_000).expect("the firmware runs");
        bench
    }
}

#[test]
fn a_stretched_clock_is_waited_for_and_not_polled() {
    // The start at 10000, the address bits from 15000, the acknowledge slot at 95000: SCL is released at 100000 and reads
    // high at 130000, when the target lets it go. The acknowledge is read a high time later, at 135000, and the stop slot
    // begins there: SDA low 137500, SCL released 140000, SDA released 145000, which ends the transaction.
    let bench = HeldClock::<false>::bench();
    let from = |pad: u64, start: u64| -> Vec<(u64, u8)> { bench.drive("top.mcu", pad).into_iter().filter(|(tick, _)| *tick >= start).collect() };
    assert_eq!(from(SCL, 95_000), [(95_000, 0), (100_000, 2), (135_000, 0), (140_000, 2)]);
    assert_eq!(from(SDA, 120_000), [(137_500, 0), (145_000, 2)]);
    assert_eq!(TwoWire::lines(&bench), ["Ok(()) at 145000"]);
    let polls: Vec<_> = bench.firings("top.mcu").into_iter().filter(|(tick, ..)| (100_001..130_000).contains(tick)).collect();
    assert!(polls.is_empty(), "nothing runs while the clock is held: {polls:?}");
}

#[test]
fn a_clock_held_low_is_a_bus_error() {
    // SCL is released at 100000 and may be low for 50 µs more: at the tick after 150000 the transaction fails, with both
    // lines released.
    let bench = HeldClock::<true>::bench();
    assert_eq!(TwoWire::lines(&bench), ["Err(Bus) at 150001"]);
    for pad in [SDA, SCL] {
        assert_eq!(bench.drive("top.mcu", pad).last().map(|(_, code)| *code), Some(2), "pad {pad} is let go");
    }
}

/// Two controllers of one bus, on pads 0 and 1 and on pads 2 and 3, that start at 10 µs: the first addresses `50`; the second
/// addresses `52` when `CONTENDED`, and tries again at once when it loses.
struct TwoControllers<const CONTENDED: bool>;

impl<const CONTENDED: bool> SimulatedFirmware for TwoControllers<CONTENDED> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let first = TwoWire::controller(&mut chip);
        let pins = I2cPins { bus: CHIP.i2c_bus(1), sda: PinId(2), scl: PinId(3) };
        let second = chip.i2c(pins, &I2cConfig::default()).expect("the second controller is free");
        let mut console = chip.console();
        chip.delay_us(10);
        first.handle().change(|controller| controller.start(I2cAddress::SevenBit(0x50), vec![I2cOperation::Write(vec![0x00])]));
        if CONTENDED {
            for _ in 0..2 {
                second.handle().change(|controller| controller.start(I2cAddress::SevenBit(0x52), vec![I2cOperation::Write(vec![0x00])]));
                second.handle().wait(I2cController::is_done);
                let ended = chip.clock().now().0;
                writeln!(console, "second {:?} at {ended}", second.handle().ask(I2cController::take)).expect("a line cannot fail");
            }
        }
        first.handle().wait(I2cController::is_done);
        writeln!(console, "first {:?}", first.handle().ask(I2cController::take)).expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

impl<const CONTENDED: bool> TwoControllers<CONTENDED> {
    /// The bench of the firmware, both controllers on one pair of wires, run to 400 µs.
    fn bench() -> Bench {
        let mut bench = Bench::with(vec![Core::of::<TwoControllers<CONTENDED>>("top.mcu", &[]).expect("the core creates").tied(2, 2)]);
        bench.start(true).expect("the transient starts");
        bench.run_until(400_000).expect("the firmware runs");
        bench
    }
}

#[test]
fn the_loser_of_an_arbitration_lets_the_bus_go() {
    // A0 is 1010 0000 and A4 is 1010 0100: the sixth bit, in the slot of 65000, is the first that differs. The second
    // controller released SDA there and reads it low at 75000, the end of the slot. It drives nothing from then on, while the
    // first goes on as if alone: no target acknowledges it, and its stop releases SDA at 115000. The second, told to try
    // again at 75000, starts once both lines were high for a period, at 125000: its address bits from 130000, no acknowledge
    // read at 220000, and its stop ends at 230000.
    let (contended, alone) = (TwoControllers::<true>::bench(), TwoControllers::<false>::bench());
    let until = |bench: &Bench, pad: u64| -> Vec<(u64, u8)> { bench.drive("top.mcu", pad).into_iter().filter(|(tick, _)| *tick <= 125_000).collect() };
    for pad in [SDA, SCL] {
        assert_eq!(until(&contended, pad), until(&alone, pad), "pad {pad} of the winner");
    }
    let lines = ["second Err(ArbitrationLoss) at 75000", "second Err(NoAcknowledge(Address)) at 230000", "first Err(NoAcknowledge(Address))"];
    assert_eq!(TwoWire::lines(&contended), lines);
    assert_eq!(TwoWire::lines(&alone), ["first Err(NoAcknowledge(Address))"]);
    for pad in [2, 3] {
        let driven: Vec<(u64, u8)> = contended.drive("top.mcu", pad).into_iter().filter(|(tick, code)| *code == 0 && (75_000..125_000).contains(tick)).collect();
        assert!(driven.is_empty(), "pad {pad} of the loser is let go: {driven:?}");
    }
    assert_eq!(contended.drive("top.mcu", 2).into_iter().find(|(tick, code)| *tick > 75_000 && *code == 0), Some((125_000, 0)), "the second start");
}

/// The clock pad of every SPI bench.
const SCK: u64 = 2;
/// The controller's data pad.
const MOSI: u64 = 3;
/// The target's data pad.
const MISO: u64 = 4;

/// The SPI bus 0 on pads 2, 3 and 4.
struct FourWire;

impl FourWire {
    /// The controller with `config`.
    fn controller(chip: &mut Simulated, config: &SpiConfig) -> SimulatedSpi {
        let pins = SpiPins { bus: CHIP.spi_bus(0), sck: PinId(SCK as u8), mosi: Some(PinId(MOSI as u8)), miso: Some(PinId(MISO as u8)) };
        chip.spi(pins, config).expect("the bus is free")
    }
}

/// Exchanges `C5` in mode `MODE` at 1 MHz at 10 µs, `LSB` first or not, and prints what came back.
struct OneByte<const MODE: u8, const LSB: bool>;

impl<const MODE: u8, const LSB: bool> SimulatedFirmware for OneByte<MODE, LSB> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mode = [MODE_0, MODE_1, MODE_2, MODE_3][usize::from(MODE)];
        let order = if LSB { BitOrder::LeastSignificantFirst } else { BitOrder::MostSignificantFirst };
        let mut spi = FourWire::controller(&mut chip, &SpiConfig::default().with_mode(mode).with_bit_order(order));
        chip.delay_us(10);
        let mut word = [0xC5u8];
        let result = spi.transfer_in_place(&mut word);
        writeln!(chip.console(), "{result:?} {:02x}", word[0]).expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// What one mode puts on the wires and reads.
struct ModeTable {
    /// The clock's idle level.
    idle: u8,
    /// Whether data is captured on the second transition.
    second: bool,
    /// The changes of MOSI.
    mosi: &'static [(u64, u8)],
    /// What the firmware prints.
    line: &'static str,
}

impl ModeTable {
    /// Runs `F` with the target sending 0011 1010, each bit held only around the instant the mode samples it (its
    /// inverse the other half), and compares the clock, MOSI and the line.
    fn check<F: SimulatedFirmware>(&self) {
        let mut bench = Bench::of::<F>();
        bench.start(true).expect("the transient starts");
        for (k, bit) in [0u8, 0, 1, 1, 1, 0, 1, 0].into_iter().enumerate() {
            let start = 10_000 + 1_000 * k as u64;
            let (early, late) = if self.second { (1 - bit, bit) } else { (bit, 1 - bit) };
            bench.set_level("top.mcu", MISO, early, start + 100);
            bench.set_level("top.mcu", MISO, late, start + 600);
        }
        bench.run_until(40_000).expect("the firmware runs");
        let mut clock = vec![(0, self.idle)];
        clock.extend((0..8u64).flat_map(|k| [(10_500 + 1_000 * k, 1 - self.idle), (11_000 + 1_000 * k, self.idle)]));
        assert_eq!(bench.drive("top.mcu", SCK), clock, "the clock");
        assert_eq!(bench.drive("top.mcu", MOSI), self.mosi, "MOSI");
        let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
        assert_eq!(lines, [self.line]);
    }
}

#[test]
fn each_spi_mode_clocks_and_samples_at_its_edges() {
    // 1 MHz at 1 ns: a period of 1000, the leading edge 500 into the bit, the trailing one at its end, bit k from
    // 10000 + 1000 k. C5 is 1100 0101: MOSI changes where the bit does, at the bit's start when the first transition
    // captures, at the leading edge when the second does. The reply 0011 1010 is 3A, read the most significant first.
    // The least significant first, C5 goes as 1010 0011 and the reply is 0101 1100 = 5C.
    const AT_START: &[(u64, u8)] = &[(0, 0), (10_000, 1), (12_000, 0), (15_000, 1), (16_000, 0), (17_000, 1)];
    const AT_LEADING: &[(u64, u8)] = &[(0, 0), (10_500, 1), (12_500, 0), (15_500, 1), (16_500, 0), (17_500, 1)];
    ModeTable { idle: 0, second: false, mosi: AT_START, line: "Ok(()) 3a" }.check::<OneByte<0, false>>();
    ModeTable { idle: 0, second: true, mosi: AT_LEADING, line: "Ok(()) 3a" }.check::<OneByte<1, false>>();
    ModeTable { idle: 1, second: false, mosi: AT_START, line: "Ok(()) 3a" }.check::<OneByte<2, false>>();
    ModeTable { idle: 1, second: true, mosi: AT_LEADING, line: "Ok(()) 3a" }.check::<OneByte<3, false>>();
    const LSB_FIRST: &[(u64, u8)] = &[(0, 0), (10_000, 1), (11_000, 0), (12_000, 1), (13_000, 0), (16_000, 1)];
    ModeTable { idle: 0, second: false, mosi: LSB_FIRST, line: "Ok(()) 5c" }.check::<OneByte<0, true>>();
}

/// Writes `C5 3A` at 1 MHz at 10 µs.
struct WriteOnly;

impl SimulatedFirmware for WriteOnly {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut spi = FourWire::controller(&mut chip, &SpiConfig::default());
        chip.delay_us(10);
        spi.write(&[0xC5u8, 0x3A]).expect("a write cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_write_wakes_for_nothing() {
    // 16 bits of 1000 ticks from 10000, done 500 after the last: 26500. With a lookahead of 1 ms (a million ticks) every
    // edge is committed at once, and the first wake the core asks for after that of its start is past the whole transfer. MISO is never set: a
    // write that read it would read a level that never decided.
    let mut bench = Bench::with(vec![Core::of::<WriteOnly>("top.mcu", &[("lookahead", 1e-3)]).expect("the core creates")]);
    bench.start(true).expect("the transient starts");
    bench.run_until(2_000_000).expect("the firmware runs");
    let wake = McuShape::get().pins.sites.wake.position();
    let wakes = bench.commits_through("top.mcu", wake);
    assert_eq!(wakes.first(), Some(&(0, 0)), "the wake of the start");
    assert!(wakes.len() > 1, "the firmware asks for wakes once it idles");
    assert!(wakes[1..].iter().all(|(_, due)| *due > 26_500), "no wake during the write: {wakes:?}");
    assert_eq!(bench.drive("top.mcu", SCK).len(), 33, "the idle level and 16 pulses");
}

/// Asks for a bus of 600 MHz, a period under two ticks of 1 ns.
struct TooFast;

impl SimulatedFirmware for TooFast {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let _spi = FourWire::controller(&mut chip, &SpiConfig::default().with_frequency(Hertz::mega(600)));
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_bus_that_cannot_be_made_names_value_and_resolution() {
    let mut bench = Bench::of::<TooFast>();
    let failure = bench.start(true).and_then(|()| bench.run_until(100)).expect_err("600 MHz is under two ticks a period");
    let text = failure.to_string();
    for part in ["SPI controller of bus 0", "600000000 Hz", "1e-9 s"] {
        assert!(text.contains(part), "`{part}` is missing from: {text}");
    }
}

/// The chip select pad of the device bench.
const SELECT: u64 = 5;

/// Writes `9F`, reads a byte and writes `11` in one transaction, at 10 µs.
struct FailingDevice;

impl SimulatedFirmware for FailingDevice {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let bus = Rc::new(RefCell::new(FourWire::controller(&mut chip, &SpiConfig::default())));
        let select = chip.output(PinId(SELECT as u8), Level::High).expect("pad 5 is an output");
        let mut device = SimulatedSpiDevice::new(bus, select, chip.delay());
        chip.delay_us(10);
        let mut read = [0u8; 1];
        let result = device.transaction(&mut [SpiOperation::Write(&[0x9F]), SpiOperation::Read(&mut read), SpiOperation::Write(&[0x11])]);
        writeln!(chip.console(), "{result:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_device_transaction_deselects_also_after_a_failure() {
    // MISO never decides, so the read fails at its first sample, the instant of its first leading edge, which the
    // lookahead of 100 ticks has not let the controller commit: the clock rises 8 times, for the write alone, and never for
    // the read or the operation after it. The select goes high, low and high.
    let mut bench = Bench::of::<FailingDevice>();
    bench.start(true).expect("the transient starts");
    bench.set_level("top.mcu", MISO, 2, 1);
    bench.run_until(100_000).expect("the firmware runs");
    let rises = bench.drive("top.mcu", SCK).iter().filter(|(_, code)| *code == 1).count();
    assert_eq!(rises, 8, "no clock after the operation that failed");
    let select: Vec<u8> = bench.drive("top.mcu", SELECT).into_iter().map(|(_, code)| code).collect();
    assert_eq!(select, [1, 0, 1], "high at the start, low for the transaction, high after it failed");
    let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
    assert_eq!(lines, ["Err(Other)"]);
}

/// The pad to the transceiver.
const TXD: u64 = 0;
/// The pad from it.
const RXD: u64 = 1;

/// The four frames of the CAN benches, on the bus from the start of frame to the last bit of the CRC, stuffed. Each was
/// worked from ISO 11898-1: start of frame (0), identifier, RTR, IDE, r0 (extended: identifier's top 11 bits, SRR = 1,
/// IDE = 1, the low 18, RTR, r1, r0), the length, the data, the CRC of 15 bits with the polynomial 4599 from 0, then a
/// stuff bit after five equal ones.
struct CanVectors;

impl CanVectors {
    /// Standard data, identifier 123, data `A5`: the 27 bits `0 00100100011 0 0 0 0001 10100101` leave the CRC 040C. The
    /// register after each of the 27: 0000 0000 0000 4599 4EAB 58CF 319E 633C 03E1 07C2 4A1D 143A 2874 50E8 6449 0D0B
    /// 1A16 342C 2DC1 1E1B 3C36 3DF5 7BEA 324D 2103 4206 040C.
    const STANDARD: &'static str = "00010010001100000101101001010000100000101100";
    /// Standard remote, identifier 123, length 1: CRC 5E04.
    const STANDARD_REMOTE: &'static str = "000100100011100000111011110000010100";
    /// Extended data, identifier 12345678, data `11 22`: CRC 5489.
    const EXTENDED: &'static str = "01001000110111000101011001111000001000100001000100100010101010010001001";
    /// Extended remote, identifier 12345678, length 2: CRC 51F9.
    const EXTENDED_REMOTE: &'static str = "0100100011011100010101100111100010000101010001111101001";

    /// The changes of a push-pull line that puts `wire` on the bus from `start`, 2000 ticks a bit, and then stays
    /// recessive; the line was recessive before.
    fn changes(start: u64, wire: &str) -> Vec<(u64, u8)> {
        let mut last = 1;
        let mut found = Vec::new();
        for (k, bit) in wire.bytes().map(|byte| byte - b'0').chain([1]).enumerate() {
            if bit != last {
                found.push((start + 2_000 * k as u64, bit));
                last = bit;
            }
        }
        found
    }

    /// The controller of port 0 on pads 0 and 1 at 500 kbit/s.
    fn controller(chip: &mut Simulated) -> SimulatedCan {
        let pins = CanPins { port: CHIP.can_port(0), tx: PinId(TXD as u8), rx: PinId(RXD as u8) };
        chip.can(pins, &CanConfig::default()).expect("the controller is free")
    }

    /// A frame as the firmware prints it.
    fn printed(frame: &CanFrame) -> String {
        let id = match frame.id() {
            Id::Standard(id) => format!("s{:x}", id.as_raw()),
            Id::Extended(id) => format!("x{:x}", id.as_raw()),
        };
        format!("{id} {} {} {:02x?}", frame.is_remote_frame(), frame.dlc(), frame.data())
    }
}

/// Sends the four frames, 100 µs apart from 10 µs, then prints the four it receives.
struct EachKind;

impl SimulatedFirmware for EachKind {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut can = CanVectors::controller(&mut chip);
        let standard = StandardId::new(0x123).expect("eleven bits");
        let extended = ExtendedId::new(0x1234_5678).expect("29 bits");
        let frames = [
            CanFrame::new(standard, &[0xA5]),
            CanFrame::new_remote(standard, 1),
            CanFrame::new(extended, &[0x11, 0x22]),
            CanFrame::new_remote(extended, 2),
        ];
        chip.delay_us(10);
        for frame in frames.into_iter().flatten() {
            let sent = blocking::Can::transmit(&mut can, &frame);
            writeln!(chip.console(), "{sent:?}").expect("a line cannot fail");
            chip.delay_us(100);
        }
        loop {
            let line = match blocking::Can::receive(&mut can) {
                Ok(frame) => CanVectors::printed(&frame),
                Err(fault) => format!("{fault:?}"),
            };
            writeln!(chip.console(), "{line}").expect("a line cannot fail");
        }
    }
}

#[test]
fn a_can_frame_of_each_kind_goes_through() {
    // 500 kbit/s at 1 ns: 2000 ticks a bit, sampled at 1600. A frame of n stuffed bits is followed by the delimiter, the
    // acknowledge slot (bit n + 1), its delimiter and seven bits of end of frame: the sender is done at the sample of bit
    // n + 9, prints its line, a call of 10 ticks, and 100 µs later starts the next. n is 44, 36, 71, 55, so the frames start
    // at 10000, 217610, 409220 and 670830. TXD and RXD are one wire; the acknowledge of the frames sent is put on RXD by
    // the test, and the frames received are put there from 2 ms, 500 µs apart, where the controller pulls its own acknowledge slot.
    let wires = [CanVectors::STANDARD, CanVectors::STANDARD_REMOTE, CanVectors::EXTENDED, CanVectors::EXTENDED_REMOTE];
    let core = Core::of::<EachKind>("top.mcu", &[]).expect("the core creates").tied(1, 1);
    let mut bench = Bench::with(vec![core]);
    bench.start(true).expect("the transient starts");
    let mut levels: Vec<(u64, u8)> = Vec::new();
    let mut txd = vec![(0, 1)];
    for (start, wire) in [10_000, 217_610, 409_220, 670_830].into_iter().zip(wires) {
        let acknowledge = start + 2_000 * (wire.len() as u64 + 1);
        levels.extend([(acknowledge, 0), (acknowledge + 2_000, 1)]);
        txd.extend(CanVectors::changes(start, wire));
    }
    for (k, wire) in wires.into_iter().enumerate() {
        let start = 2_000_000 + 500_000 * k as u64;
        levels.extend(CanVectors::changes(start, wire));
        let acknowledge = start + 2_000 * (wire.len() as u64 + 1);
        txd.extend([(acknowledge, 0), (acknowledge + 2_000, 1)]);
    }
    for (at, level) in levels {
        bench.run_until(at - 1).expect("the firmware runs");
        bench.set_level("top.mcu", RXD, level, at);
        // A crossing is counted while the core watches the pad, as the circuit counts it: it is what tells of a start of frame.
        if bench.element("top.mcu.watch", RXD) == [1] {
            let counted = bench.element("top.mcu.edge", RXD).try_into().map(u32::from_le_bytes).expect("a count is four bytes");
            bench.set_edge("top.mcu", RXD, counted + 1, at);
        }
    }
    bench.run_until(4_000_000).expect("the firmware runs");
    assert_eq!(bench.drive("top.mcu", TXD), txd, "the frames sent, stuffed, and the acknowledges given");
    let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
    let wanted = [
        "Ok(())",
        "Ok(())",
        "Ok(())",
        "Ok(())",
        "s123 false 1 [a5]",
        "s123 true 1 []",
        "x12345678 false 2 [11, 22]",
        "x12345678 true 2 []",
    ];
    assert_eq!(lines, wanted);
}

/// Sends one frame with nobody to acknowledge it.
struct Alone;

impl SimulatedFirmware for Alone {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut can = CanVectors::controller(&mut chip);
        chip.delay_us(10);
        if let Some(frame) = CanFrame::new(StandardId::new(0x123).expect("eleven bits"), &[0xA5]) {
            let sent = blocking::Can::transmit(&mut can, &frame);
            writeln!(chip.console(), "{sent:?}").expect("a line cannot fail");
        }
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_frame_alone_on_the_bus_is_not_acknowledged() {
    // TXD and RXD are one wire, so the controller reads itself and nobody pulls its acknowledge slot: the blocking send
    // gives the frame up, and nothing more is sent.
    let core = Core::of::<Alone>("top.mcu", &[]).expect("the core creates").tied(1, 1);
    let mut bench = Bench::with(vec![core]);
    bench.start(true).expect("the transient starts");
    bench.run_until(1_000_000).expect("the firmware runs");
    let mut txd = vec![(0, 1)];
    txd.extend(CanVectors::changes(10_000, CanVectors::STANDARD));
    assert_eq!(bench.drive("top.mcu", TXD), txd, "one attempt");
    let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
    assert_eq!(lines, ["Err(Acknowledge)"]);
}
