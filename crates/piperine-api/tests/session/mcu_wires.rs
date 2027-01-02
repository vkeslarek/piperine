//! The devices and monitors of `std::bus` through `Session`, and the UART.
//!
//! Each bench places the far ends beside a hand-written controller in MSL; no firmware runs. An instant in a comment is
//! worked from the bench's own clocks.

use piperine_api::{At, HostValue, JsonRecord, Project, Record, RequestOverrides, RunSink, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use serde_json::{Value, json};

/// A design of the far ends of `std::bus`, written to a directory of its own.
struct WireBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl WireBench {
    /// The design that takes `uses` of `std::bus` and has `body` after `PARTS`.
    fn of(uses: &str, body: &str) -> WireBench {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let source = format!("use std::bus::{{{uses}}};\n{PARTS}\n{body}");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        WireBench { directory }
    }

    /// A session of a transient to `stop` printing `print`.
    fn open(&self, stop: f64, print: &[&str]) -> Session {
        let file = self.directory.path().join("top.msl");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            print: print.iter().map(|probe| probe.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }

    /// Runs `session` to its stop: its records and its table.
    fn run(session: &mut Session) -> (WireRecords, Table) {
        let mut records = WireRecords::default();
        let table = session.run(&mut records).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        (records, table)
    }

    /// The records of a transient of the design to `stop`.
    fn records(&self, stop: f64) -> WireRecords {
        WireBench::run(&mut self.open(stop, &[])).0
    }
}

/// The records of a run, each as the object of its JSON line.
#[derive(Default)]
struct WireRecords(Vec<Value>);

impl RunSink for WireRecords {
    /// Keeps the record.
    fn record(&mut self, record: &Record) {
        let mut line = Vec::new();
        JsonRecord::write(record, &mut line).expect("a vector takes writes");
        self.0.push(serde_json::from_slice(&line).expect("a record is one JSON object"));
    }
}

impl WireRecords {
    /// The records `instance` wrote to `stream` in the transient.
    fn of(&self, instance: &str, stream: &str) -> Vec<&Value> {
        self.0.iter().filter(|r| r["instance"] == instance && r["stream"] == stream && r["analysis"] == "transient").collect()
    }

    /// The field `name` of each record `instance` wrote to `stream`.
    fn field(&self, instance: &str, stream: &str, name: &str) -> Vec<Value> {
        self.of(instance, stream).iter().map(|r| r["fields"][name].clone()).collect()
    }

    /// The times of the records `instance` wrote to `stream`, in seconds.
    fn times(&self, instance: &str, stream: &str) -> Vec<f64> {
        self.of(instance, stream).iter().map(|r| r["time"].as_f64().expect("a transient record has a time")).collect()
    }

    /// Whether each of `seen` is the instant of `wanted_us` microseconds, at most `late_us` after it.
    fn at_instants(seen: &[f64], wanted_us: &[f64], late_us: f64) -> bool {
        seen.len() == wanted_us.len() && seen.iter().zip(wanted_us).all(|(t, w)| (0.0..=late_us).contains(&(t * 1e6 - w)))
    }
}

/// The last value of the integer column `name` of `table`.
struct LastValue;

impl LastValue {
    /// The value in the last row.
    fn of(table: &Table, name: &str) -> i128 {
        let column = table.columns.iter().position(|c| c == name).unwrap_or_else(|| panic!("no column {name} in {:?}", table.columns));
        match table.rows.last().expect("a row")[column] {
            TableCell::Integer(value) => value,
            ref other => panic!("{name} is an integer: {other:?}"),
        }
    }
}

/// The parts every bench may use.
const PARTS: &str = r##"module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { c: f64; }
analog for Capacitor { i(p, n) +> c * ddt(p, n); }
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
"##;

/// The controller of the I2C benches, a script of operations a quarter of a bit (5 us) at a time that waits for SCL to rise, and a probe of the times SCL stays low.
const I2C_CONTROLLER: &str = r##"// The controller of the bench: it runs a script (0x1bb writes byte bb, 0x200 a start, 0x300 a stop, 0x400 a read it
// acknowledges, 0x500 a read it does not, 0 ends), a quarter of a bit at a time, and waits for SCL to be high after it
// released it.
module Controller<const L: usize>(sda: Electrical, scl: Electrical, vdd: Electrical, vss: Electrical, in script: [Bit<u16>; L]) {
    signal sda_high: Bit;
    signal scl_high: Bit;
    signal pull_sda: Bit = false;
    signal pull_scl: Bit = false;
    signal step: Bit<u32> = 0;
    signal quarter: Bit<u8> = 0;
    signal bit: Bit<u8> = 0;
    signal byte: Bit<u8> = 0;
    let data_in = LineReceiver(sda, vdd, vss, sda_high);
    let clock_in = LineReceiver(scl, vdd, vss, scl_high);
    let data = OpenDrain(pull_sda, sda, vss);
    let clock = OpenDrain(pull_scl, scl, vss);
}

digital<L> for Controller<L> {
    on every(5u, 5u) {
        let op = if step < L as u32 { script[step] } else { 0 };
        let kind = op >> 8;
        let next = quarter == 3;
        if op != 0 {
            if kind == 2 {
                // SCL is pulled first, so that a repeated start releases SDA while it is low.
                if quarter == 0 {
                    pull_scl <- true;
                } else if quarter == 1 {
                    pull_sda <- false;
                } else if quarter == 2 {
                    pull_scl <- false;
                } else if scl_high {
                    pull_sda <- true;
                }
                if quarter != 3 || scl_high {
                    quarter <- if next { 0 } else { quarter + 1 };
                    if next { step <- step + 1; }
                }
            } else if kind == 3 {
                if quarter == 0 {
                    pull_scl <- true;
                } else if quarter == 1 {
                    pull_sda <- true;
                } else if quarter == 2 {
                    pull_scl <- false;
                } else if scl_high {
                    pull_sda <- false;
                }
                if quarter != 3 || scl_high {
                    quarter <- if next { 0 } else { quarter + 1 };
                    if next { step <- step + 1; }
                }
            } else {
                let reading = kind != 1;
                if quarter == 0 {
                    pull_scl <- true;
                } else if quarter == 1 {
                    if bit == 8 {
                        pull_sda <- kind == 4;
                    } else {
                        pull_sda <- !reading && ((op >> (7 - bit)) & 1) == 0;
                    }
                } else if quarter == 2 {
                    pull_scl <- false;
                } else if scl_high {
                    if bit == 8 {
                        if reading {
                            emit("controller.byte", value: byte);
                        } else {
                            emit("controller.ack", got: !sda_high);
                        }
                        byte <- 0;
                    } else if reading {
                        byte <- (byte << 1) | (if sda_high { 1 } else { 0 });
                    }
                }
                if quarter != 3 || scl_high {
                    quarter <- if next { 0 } else { quarter + 1 };
                    if next {
                        if bit == 8 {
                            bit <- 0;
                            step <- step + 1;
                        } else {
                            bit <- bit + 1;
                        }
                    }
                }
            }
        }
    }
}

// The times SCL stays low.
module LowProbe(scl: Electrical, vdd: Electrical, vss: Electrical) {
    signal high: Bit;
    signal fell: Bit<f64> = 0.0;
    let line = LineReceiver(scl, vdd, vss, high);
}

digital for LowProbe {
    on high.changed() {
        if !high {
            fell <- now();
        } else {
            emit("low", seconds: now() - fell);
        }
    }
}
"##;

/// One target at 0x44 that stretches 30 us, on 4.7 kOhm and 100 pF, a monitor and the probe. The script: a write of two bytes, a read of three, a write to another address.
const I2C_BENCH: &str = r##"module Top() {
    signal v3: Electrical;
    signal sda: Electrical;
    signal scl: Electrical;
    signal script: [Bit<u16>; 15] = [0x200, 0x188, 0x10F, 0x1A5, 0x300, 0x200, 0x189, 0x400, 0x400, 0x500, 0x300, 0x200, 0x120, 0x155, 0x300];
    signal ready: Bit = true;
    signal reply: [Bit<u8>; 3] = [0x5A, 0xC3, 0x00];
    signal received: Bit<u8>;
    signal written: Bit<u32>;
    let rail = Supply(v3) { volts: 3.3 };
    let up_data = Resistor(v3, sda) { r: 4.7k };
    let up_clock = Resistor(v3, scl) { r: 4.7k };
    let trace_data = Capacitor(sda, gnd) { c: 100p };
    let trace_clock = Capacitor(scl, gnd) { c: 100p };
    let controller = Controller(sda, scl, v3, gnd, script);
    let target = I2cTarget(sda, scl, v3, gnd, ready, reply, received, written) { address: 0x44, stretch: 30u };
    let monitor = I2cMonitor(sda, scl, v3, gnd);
    let probe = LowProbe(scl, v3, gnd);
}
"##;

/// A target at the ten-bit address 0x2A5, and one at 0x44 that is not ready, each on its own bus with its monitor.
const TEN_BIT_BENCH: &str = r##"module Bus<const L: usize>(vdd: Electrical, in script: [Bit<u16>; L]) {
    address: u16 = 0x2A5;
    ten_bit: bool = true;
    signal sda: Electrical;
    signal scl: Electrical;
    signal ready: Bit = true;
    signal reply: [Bit<u8>; 1] = [0x77];
    signal received: Bit<u8>;
    signal written: Bit<u32>;
    let up_data = Resistor(vdd, sda) { r: 4.7k };
    let up_clock = Resistor(vdd, scl) { r: 4.7k };
    let trace_data = Capacitor(sda, gnd) { c: 100p };
    let trace_clock = Capacitor(scl, gnd) { c: 100p };
    let controller = Controller(sda, scl, vdd, gnd, script);
    let target = I2cTarget(sda, scl, vdd, gnd, ready, reply, received, written) { address: address, ten_bit: ten_bit };
    let monitor = I2cMonitor(sda, scl, vdd, gnd);
}

module Sleepy<const L: usize>(vdd: Electrical, in script: [Bit<u16>; L]) {
    signal sda: Electrical;
    signal scl: Electrical;
    signal ready: Bit = false;
    signal reply: [Bit<u8>; 1] = [0x77];
    signal received: Bit<u8>;
    signal written: Bit<u32>;
    let up_data = Resistor(vdd, sda) { r: 4.7k };
    let up_clock = Resistor(vdd, scl) { r: 4.7k };
    let trace_data = Capacitor(sda, gnd) { c: 100p };
    let trace_clock = Capacitor(scl, gnd) { c: 100p };
    let controller = Controller(sda, scl, vdd, gnd, script);
    let target = I2cTarget(sda, scl, vdd, gnd, ready, reply, received, written);
}

module Top() {
    signal v3: Electrical;
    // a write at the ten-bit address, a repeated start and a read of two bytes; another low byte; a read with no write before
    signal ten: [Bit<u16>; 16] = [0x200, 0x1F4, 0x1A5, 0x111, 0x200, 0x1F5, 0x400, 0x500, 0x300, 0x200, 0x1F4, 0x15A, 0x300, 0x200, 0x1F5, 0x300];
    // a read of a target that is not ready, then a write to it
    signal sleepy: [Bit<u16>; 7] = [0x200, 0x189, 0x300, 0x200, 0x188, 0x101, 0x300];
    let rail = Supply(v3) { volts: 3.3 };
    let long = Bus(v3, ten);
    let nap = Sleepy(v3, sleepy);
}
"##;

/// Four selections of two bytes, one in each mode, each with its controller, target, monitor and what is behind the target; a fifth that is deselected after five pulses.
const SPI_BENCH: &str = r##"// A push-pull output of the bench's controller.
module PushPull(in level: Bit, line: Electrical, vdd: Electrical, vss: Electrical) {
    let ramp = transition(if level { 1.0 } else { 0.0 }, 0.0, 10n, 10n);
}
analog for PushPull { i(line, vss) +> (v(line, vss) - ramp * v(vdd, vss)) / 40.0; }

// The controller of the bench: two bytes in one selection, in the mode `mode`, a half period of 5 us; it reports each
// byte it sampled on MISO.
module Controller(sck: Electrical, mosi: Electrical, miso: Electrical, select: Electrical, vdd: Electrical, vss: Electrical) {
    mode: u8 = 0;
    pulses: u32 = 16;
    let polarity = mode >= 2;
    let phase = mode == 1 || mode == 3;
    signal clock: Bit = false;
    signal data: Bit = false;
    signal chosen: Bit = true;
    signal started: Bit = false;
    signal miso_high: Bit;
    signal edge: Bit<u32> = 0;
    signal shift: Bit<u8> = 0;
    signal bytes: [Bit<u8>; 2] = [0x3C, 0x81];
    let level = clock != polarity;
    let drive_clock = PushPull(level, sck, vdd, vss);
    let drive_data = PushPull(data, mosi, vdd, vss);
    let drive_select = PushPull(chosen, select, vdd, vss);
    let read = LineReceiver(miso, vdd, vss, miso_high);
}

digital for Controller {
    on every(5u, 5u) {
        if !started {
            started <- true;
        } else if edge == 0 && chosen {
            chosen <- false;
            data <- !phase && (bytes[0] & 0x80) != 0;
        } else if edge < 2 * pulses {
            let next = edge + 1;
            let leading = (next & 1) == 1;
            let bit = ((next - 1) >> 1) & 7;
            let byte = bytes[((next - 1) >> 4) & 1];
            clock <- leading;
            edge <- next;
            if leading == !phase {
                // the sampling edge
                let value: u8 = (shift << 1) | (if miso_high { 1 } else { 0 });
                shift <- value;
                if bit == 7 {
                    emit("controller.byte", value: value);
                }
            } else {
                // the other edge sets MOSI: the bit of the pulse that leads, or the one after the pulse that trails
                let following = if phase { next - 1 } else { next };
                let out_bit = (following >> 1) & 7;
                let out_byte = bytes[(following >> 4) & 1];
                data <- (out_byte & ((0x80 as u8) >> out_bit)) != 0;
            }
        } else if !chosen {
            chosen <- true;
        }
    }
}

// What is behind a target: it answers each byte with the one after it.
module Behind(in received: Bit<u8>, in count: Bit<u32>, out reply: Bit<u8> = 0xA5) {}
digital for Behind {
    on count.changed() && count != 0 {
        emit("behind", value: received);
        reply <- received + 1;
    }
}

module Probe(line: Electrical) {}
digital for Probe {
    on at(200u) { emit("level", volts: v(line)); }
}

module Bench(vdd: Electrical) {
    mode: u8 = 0;
    pulses: u32 = 16;
    signal sck: Electrical;
    signal mosi: Electrical;
    signal miso: Electrical;
    signal select: Electrical;
    signal reply: Bit<u8>;
    signal received: Bit<u8>;
    signal count: Bit<u32>;
    let controller = Controller(sck, mosi, miso, select, vdd, gnd) { mode: mode, pulses: pulses };
    let target = SpiTarget(sck, mosi, miso, select, vdd, gnd, reply, received, count) { mode: mode };
    let monitor = SpiMonitor(sck, mosi, miso, select, vdd, gnd) { mode: mode };
    let behind = Behind(received, count, reply);
    let pull = Resistor(miso, gnd) { r: 10k };
    let probe = Probe(miso);
}

module Top() {
    signal v3: Electrical;
    let rail = Supply(v3) { volts: 3.3 };
    let zero = Bench(v3) { mode: 0 };
    let one = Bench(v3) { mode: 1 };
    let two = Bench(v3) { mode: 2 };
    let three = Bench(v3) { mode: 3 };
    let cut = Bench(v3) { pulses: 5 };
}
"##;

/// A sender that the host drives, a receiver, two monitors and the edges of one line, whose pull-up has no supply until 20 us.
const UART_BENCH: &str = r##"// The pull-ups' supply: off until 20 us, so the lines are low at the operating point.
module LateSupply(p: Electrical) { signal up: Bit = false; }
digital for LateSupply { on at(20u) { up <- true; } }
analog for LateSupply { v(p) +> transition(if up { 3.3 } else { 0.0 }, 0.0, 1u, 1u); }

module Edges(line: Electrical, vdd: Electrical) {
    signal high: Bit;
    let level = LineReceiver(line, vdd, gnd, high);
}
digital for Edges { on high.changed() && now() > 30u { emit("edge", rising: high); } }

module Behind(in count: Bit<u32>, in value: Bit<u8>) {}
digital for Behind { on count.changed() && count != 0 { emit("got", value: value); } }

module Top(in value: Bit<u8> = 0, in count: Bit<u32> = 0) {
    signal v3: Electrical;
    signal pulls: Electrical;
    signal wire: Electrical;
    signal unused_tx: Electrical;
    signal unused_rx: Electrical;
    signal none_value: Bit<u8> = 0;
    signal none_count: Bit<u32> = 0;
    signal first_value: Bit<u8>;
    signal first_count: Bit<u32>;
    signal second_value: Bit<u8>;
    signal second_count: Bit<u32>;
    let rail = Supply(v3) { volts: 3.3 };
    let late = LateSupply(pulls);
    let up = Resistor(pulls, wire) { r: 4.7k };
    let cap = Capacitor(wire, gnd) { c: 10p };
    let idle_tx = Resistor(v3, unused_tx) { r: 4.7k };
    let idle_rx = Resistor(v3, unused_rx) { r: 4.7k };
    let sender = UartEnd(unused_tx, wire, v3, gnd, value, count, first_value, first_count) { baud: 100k, parity: 1, stop_bits: 2 };
    let receiver = UartEnd(wire, unused_rx, v3, gnd, none_value, none_count, second_value, second_count) { baud: 100k, parity: 1 };
    let monitor = UartMonitor(wire, v3, gnd) { baud: 100k, parity: 1 };
    let odd = UartMonitor(wire, v3, gnd) { baud: 100k, parity: 2 };
    let edges = Edges(wire, v3);
    let behind = Behind(second_count, second_value);
}
"##;

/// A pair with two terminators and one with one, each with a sender and a listener; and a receiver alone on a pair a triangle drives.
const CAN_BENCH: &str = r##"module Sends(out txd: Bit = true) {}
digital for Sends { on at(10u) { txd <- false; } on at(30u) { txd <- true; } }

module Watch(in rxd: Bit) {}
digital for Watch { on rxd.changed() && now() > 1u { emit("rxd", level: rxd); } }

module Pair(vdd: Electrical, in txd: Bit) {
    terminators: bool = false;
    signal high: Electrical;
    signal low: Electrical;
    signal rxd: Bit;
    signal listener_txd: Bit = true;
    signal listener_rxd: Bit;
    let sender = CanTransceiver(txd, rxd, high, low, vdd, gnd);
    let listener = CanTransceiver(listener_txd, listener_rxd, high, low, vdd, gnd);
    let near = Resistor(high, low) { r: 120.0 };
    let line = Capacitor(high, low) { c: 10n };
    if terminators {
        let far = Resistor(high, low) { r: 120.0 };
    }
    let watch = Watch(listener_rxd);
}

// A receiver alone, its pair driven by a triangle from 0 to 1 V at 100 us and back.
module Triangle(p: Electrical, n: Electrical) {}
analog for Triangle { v(p, n) +> 1.0 - (now() / 100u - 1.0).abs(); }

module Listens(vdd: Electrical) {
    signal high: Electrical;
    signal low: Electrical;
    signal rxd: Bit;
    signal quiet: Bit = true;
    let receiver = CanTransceiver(quiet, rxd, high, low, vdd, gnd);
    let source = Triangle(high, low);
    let bias = Resistor(low, gnd) { r: 1k };
    let watch = Watch(rxd);
}

module Top() {
    signal v3: Electrical;
    signal txd: Bit;
    let rail = Supply(v3) { volts: 3.3 };
    let sends = Sends(txd);
    let both = Pair(v3, txd) { terminators: true };
    let one = Pair(v3, txd);
    let alone = Listens(v3);
}
"##;

#[test]
fn a_target_acknowledges_its_address_and_stretches_the_clock() {
    let bench = WireBench::of("I2cMonitor, I2cTarget, LineReceiver, OpenDrain", &format!("{I2C_CONTROLLER}\n{I2C_BENCH}"));
    let (records, table) = WireBench::run(&mut bench.open(2e-3, &["Top.received", "Top.written"]));
    // TGT-02: 0x88 (0x44, write), 0x0F, 0xA5 and 0x89 (read) are acknowledged; 0x20 (0x10) and the byte after it are not,
    // so the target never drove SDA in the transaction of another address
    let acks = records.field("Top.controller", "controller.ack", "got");
    assert_eq!(acks, [true, true, true, true, false, false].map(Value::from));
    // the read gives `reply` from its start, and the controller's NACK of the third byte ends it: the stop that follows is
    // seen, which a target that went on driving SDA would have held
    assert_eq!(records.field("Top.controller", "controller.byte", "value"), [0x5A, 0xC3, 0x00].map(Value::from));
    assert_eq!(LastValue::of(&table, "Top.written"), 2, "the two bytes written to the target");
    assert_eq!(LastValue::of(&table, "Top.received"), 0xA5, "the last byte written");
    // SCL low: a pulse of the controller lasts two quarters (10 us) and the rise to 70 % of the supply (4.7 kOhm and
    // 100 pF: 0.47 us * ln(1/0.3) = 0.57 us). The target holds it 30 us after each acknowledge of its own transactions:
    // the address and two bytes written, then the address and the two bytes the controller acknowledged; the third byte
    // was not acknowledged, and the other address is not its own
    let lows: Vec<f64> = records.field("Top.probe", "low", "seconds").iter().map(|s| s.as_f64().expect("seconds")).collect();
    let (stretched, plain): (Vec<f64>, Vec<f64>) = lows.iter().partition(|low| **low > 20e-6);
    assert_eq!(stretched.len(), 6, "{lows:?}");
    assert!(stretched.iter().all(|low| (30e-6..31e-6).contains(low)), "{stretched:?}");
    assert!(!plain.is_empty() && plain.iter().all(|low| (10e-6..11e-6).contains(low)), "{plain:?}");
}

#[test]
fn a_ten_bit_target_answers_after_a_repeated_start() {
    let bench = WireBench::of("I2cMonitor, I2cTarget, LineReceiver, OpenDrain", &format!("{I2C_CONTROLLER}\n{TEN_BIT_BENCH}"));
    let records = bench.records(2e-3);
    // 0x2A5: the first byte is 11110 10 and the direction (0xF4), the second 0xA5. Written: 0xF4, 0xA5, 0x11 acknowledged;
    // after the repeated start 0xF5 alone is, and the read gives the one byte of `reply`, then 0xFF past its end. Another
    // low byte (0x5A) is not acknowledged, nor a read with no write of the address before it
    let acks = records.field("Top.long.controller", "controller.ack", "got");
    assert_eq!(acks, [true, true, true, true, true, false, false].map(Value::from));
    assert_eq!(records.field("Top.long.controller", "controller.byte", "value"), [0x77, 0xFF].map(Value::from));
    // a target that is not ready does not acknowledge a read, and does acknowledge a write
    let acks = records.field("Top.nap.controller", "controller.ack", "got");
    assert_eq!(acks, [false, true, true].map(Value::from));
}

#[test]
fn each_far_end_gives_and_takes_its_bytes() {
    let spi = WireBench::of("LineReceiver, SpiMonitor, SpiTarget", SPI_BENCH).records(220e-6);
    for mode in ["zero", "one", "two", "three"] {
        // the controller sends 0x3C and 0x81; the target gives its `reply` (0xA5, from what is behind it), then the byte
        // after the one it received (0x3D)
        assert_eq!(spi.field(&format!("Top.{mode}.behind"), "behind", "value"), [0x3C, 0x81].map(Value::from), "{mode}");
        assert_eq!(spi.field(&format!("Top.{mode}.controller"), "controller.byte", "value"), [0xA5, 0x3D].map(Value::from), "{mode}");
        // deselected, the target leaves MISO to the 10 kOhm that pulls it down, though its last bit was high
        assert_eq!(spi.field(&format!("Top.{mode}.probe"), "level", "volts"), [json!(0.0)], "{mode}");
    }
    // the frame the sender puts on the line is a byte of the receiver, given to what is behind it
    let bench = WireBench::of("LineReceiver, UartEnd, UartMonitor", UART_BENCH);
    let mut session = bench.open(350e-6, &[]);
    session.drive("value", HostValue::Integer(0xA3), At::Time(100e-6)).expect("the byte");
    session.drive("count", HostValue::Integer(1), At::Time(100e-6)).expect("the frame");
    let (records, _) = WireBench::run(&mut session);
    assert_eq!(records.field("Top.behind", "got", "value"), [json!(0xA3)]);
}

#[test]
fn a_byte_of_the_host_is_a_frame_on_the_line() {
    let bench = WireBench::of("LineReceiver, UartEnd, UartMonitor", UART_BENCH);
    let mut session = bench.open(600e-6, &[]);
    // the same byte twice is two frames
    for (count, at) in [(1, 100e-6), (2, 400e-6)] {
        session.drive("value", HostValue::Integer(0xA3), At::Time(at)).expect("the byte");
        session.drive("count", HostValue::Integer(count), At::Time(at)).expect("the frame");
    }
    let (records, _) = WireBench::run(&mut session);
    // 0xA3 at 100 kbit/s with even parity and two stop bits: start 0, data from the least significant 1 1 0 0 0 1 0 1,
    // parity 0 (four ones), stops 1 1. From idle the line changes at 0, 10, 30, 60, 70, 80, 90 and 100 us of the frame;
    // the rise of 4.7 kOhm and 10 pF is under 0.1 us
    let edges: Vec<f64> = [100.0, 400.0].iter().flat_map(|start| [0.0, 10.0, 30.0, 60.0, 70.0, 80.0, 90.0, 100.0].map(|offset| start + offset)).collect();
    assert!(WireRecords::at_instants(&records.times("Top.edges", "edge"), &edges, 0.2), "{:?}", records.times("Top.edges", "edge"));
    let rising = records.field("Top.edges", "edge", "rising");
    assert_eq!(rising, [false, true].repeat(8).into_iter().map(Value::from).collect::<Vec<_>>());
    assert_eq!(records.field("Top.receiver", "rx", "byte"), [0xA3, 0xA3].map(Value::from));

    // a byte while the frame before it (120 us) is on the line is refused by name
    let mut busy = bench.open(300e-6, &[]);
    for (count, at) in [(1, 100e-6), (2, 150e-6)] {
        busy.drive("value", HostValue::Integer(0x01), At::Time(at)).expect("the byte");
        busy.drive("count", HostValue::Integer(count), At::Time(at)).expect("the frame");
    }
    // `fatal` ends the run with its record, which fails the verdict
    let mut ended = WireRecords::default();
    busy.run(&mut ended).unwrap_or_else(|f| panic!("the run ends by its record: {}", f.report()));
    let failed: Vec<&Value> = ended.0.iter().filter(|r| r["stream"] == "sim" && r["fields"]["failed"] == true).collect();
    assert_eq!(failed.len(), 1, "one byte is refused: {:?}", ended.0);
    let message = failed[0]["fields"]["msg"].as_str().expect("a message");
    assert!(message.contains("a byte driven while the frame before it is on the line"), "{message}");
}

#[test]
fn each_monitor_records_what_went_by() {
    let i2c = WireBench::of("I2cMonitor, I2cTarget, LineReceiver, OpenDrain", &format!("{I2C_CONTROLLER}\n{I2C_BENCH}")).records(2e-3);
    // one record at each stop: the write, the read and the write to an address nobody has
    let of = |name: &str| i2c.field("Top.monitor", "i2c.transaction", name);
    assert_eq!(of("address"), [0x44, 0x44, 0x10].map(Value::from));
    assert_eq!(of("ten_bit"), [false, false, false].map(Value::from));
    assert_eq!(of("read"), [false, true, false].map(Value::from));
    assert_eq!(of("acknowledged"), [true, true, false].map(Value::from));
    assert_eq!(of("count"), [2, 3, 1].map(Value::from));
    let data: Vec<Vec<Value>> = of("bytes").iter().zip(of("count")).map(|(b, n)| b.as_array().expect("an array")[..n.as_u64().expect("a count") as usize].to_vec()).collect();
    assert_eq!(data, [vec![json!(0x0F), json!(0xA5)], vec![json!(0x5A), json!(0xC3), json!(0x00)], vec![json!(0x55)]]);
    let acks: Vec<Vec<Value>> = of("acks").iter().zip(of("count")).map(|(a, n)| a.as_array().expect("an array")[..n.as_u64().expect("a count") as usize].to_vec()).collect();
    assert_eq!(acks, [vec![json!(true); 2], vec![json!(true), json!(true), json!(false)], vec![json!(false)]]);
    assert_eq!(of("more"), [false, false, false].map(Value::from));
    assert_eq!(of("incomplete"), [false, false, false].map(Value::from));
    // the controller's quarters are 5 us and each of the target's stretches costs four of them: the starts fall at 20, 660
    // and 1480 us, the stops release SDA at 640, 1460 and 1860 us, and the line rises in under 1 us
    let started: Vec<f64> = of("started").iter().map(|s| s.as_f64().expect("seconds")).collect();
    assert!(WireRecords::at_instants(&started, &[20.0, 660.0, 1480.0], 0.1), "{started:?}");
    let stopped = i2c.times("Top.monitor", "i2c.transaction");
    assert!(WireRecords::at_instants(&stopped, &[640.0, 1460.0, 1860.0], 1.0), "{stopped:?}");

    let spi = WireBench::of("LineReceiver, SpiMonitor, SpiTarget", SPI_BENCH).records(220e-6);
    // the eighth sampling edge: of clock edge 15 and 31 when the leading edge samples (10 us + 5 us each), of 16 and 32
    // when the trailing one does
    for (mode, instants) in [("zero", [85.0, 165.0]), ("one", [90.0, 170.0]), ("two", [85.0, 165.0]), ("three", [90.0, 170.0])] {
        let monitor = format!("Top.{mode}.monitor");
        assert_eq!(spi.field(&monitor, "spi.byte", "index"), [0, 1].map(Value::from), "{mode}");
        assert_eq!(spi.field(&monitor, "spi.byte", "mosi"), [0x3C, 0x81].map(Value::from), "{mode}");
        assert_eq!(spi.field(&monitor, "spi.byte", "miso"), [0xA5, 0x3D].map(Value::from), "{mode}");
        assert!(WireRecords::at_instants(&spi.times(&monitor, "spi.byte"), &instants, 0.1), "{mode}: {:?}", spi.times(&monitor, "spi.byte"));
    }
    // five pulses are no byte: the deselection says what was left
    assert_eq!(spi.field("Top.cut.monitor", "spi.partial", "bits"), [json!(5)]);
    assert!(spi.of("Top.cut.monitor", "spi.byte").is_empty());

    let bench = WireBench::of("LineReceiver, UartEnd, UartMonitor", UART_BENCH);
    let mut session = bench.open(350e-6, &[]);
    session.drive("value", HostValue::Integer(0xA3), At::Time(100e-6)).expect("the byte");
    session.drive("count", HostValue::Integer(1), At::Time(100e-6)).expect("the frame");
    let (uart, _) = WireBench::run(&mut session);
    // the line has no supply at the operating point and until 20 us, and none of that is a frame: the first record is the
    // host's byte, at the centre of its stop bit, 10.5 bits after its start (205 us)
    assert_eq!(uart.field("Top.monitor", "uart.byte", "byte"), [json!(0xA3)]);
    assert_eq!(uart.field("Top.monitor", "uart.byte", "framed"), [json!(true)]);
    assert_eq!(uart.field("Top.monitor", "uart.byte", "parity_ok"), [json!(true)]);
    assert!(WireRecords::at_instants(&uart.times("Top.monitor", "uart.byte"), &[205.0], 0.1), "{:?}", uart.times("Top.monitor", "uart.byte"));
    // read as odd parity the same frame is at fault
    assert_eq!(uart.field("Top.odd", "uart.byte", "parity_ok"), [json!(false)]);
}

#[test]
fn a_can_pair_is_dominant_or_recessive() {
    let records = WireBench::of("CanTransceiver", CAN_BENCH).records(200e-6);
    // TXD is low from 10 to 30 us. The dominant drive is 3.3 V behind 30 Ohm on each wire: across two terminators
    // (60 Ohm) 1.65 V, across one (120 Ohm) 2.2 V. Released, the pair discharges its 10 nF through the terminators and
    // RXD rises at 0.7 - 0.2/2 = 0.6 V: after RC*ln(v/0.6), 606.96 ns with two (RC 600 ns) and 1559.1 ns with one
    // (RC 1200 ns), counted from the start or the end of the 20 ns release
    for (pair, recessive) in [("both", 0.60696), ("one", 1.55910)] {
        let watch = format!("Top.{pair}.watch");
        assert_eq!(records.field(&watch, "rxd", "level"), [false, true].map(Value::from), "{pair}");
        let times = records.times(&watch, "rxd");
        assert!((10.0..10.3).contains(&(times[0] * 1e6)), "{pair} is dominant: {times:?}");
        assert!((recessive..=recessive + 0.020).contains(&(times[1] * 1e6 - 30.0)), "{pair} is recessive: {times:?}");
    }
    // the hysteresis: a pair driven from 0 to 1 V at 100 us and back reads dominant as it passes 0.8 V (80 us) and
    // recessive as it passes 0.6 V on the way down (140 us)
    assert_eq!(records.field("Top.alone.watch", "rxd", "level"), [false, true].map(Value::from));
    assert!(WireRecords::at_instants(&records.times("Top.alone.watch", "rxd"), &[79.999, 139.999], 0.002), "{:?}", records.times("Top.alone.watch", "rxd"));
}
