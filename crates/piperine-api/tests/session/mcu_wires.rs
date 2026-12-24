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
