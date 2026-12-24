//! I2C, SPI and CAN, bit by bit.

use std::fmt::Write;

use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::ProvidesI2c;
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::i2c::{I2c, Operation};
use piperine_mcu::drivers::i2c::SimulatedI2c;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::simulated::Simulated;

use crate::bench::{Bench, CHIP};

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
