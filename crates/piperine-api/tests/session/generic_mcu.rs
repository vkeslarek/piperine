//! `std::mcu::Mcu` through `Session` (§22.15): a firmware library of `piperine-mcu-fixtures` placed in the generic chip
//! drives and reads its pads, pulls, ADC channels and DACs as the formulas of §22.15 give them, at the firmware's
//! instants. The instants follow the firmware's costs (1 µs a call and a pass of the loop, those of the generic chip).

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A design that places `Mcu` over a firmware library, written to a directory of its own.
struct McuBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl McuBench {
    /// The parts every bench may use: a resistor, a capacitor, a DC source to ground, a source that steps from `v0` to
    /// `v1` at `t1` and to `v2` at `t2`, and a triangle from 0 up to `peak` at `half` and back to 0 at twice `half`.
    const PARTS: &'static str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
module Steps(p: Electrical) { v0: f64; v1: f64; v2: f64; t1: f64; t2: f64; signal first: Bit = false; signal second: Bit = false; }
digital for Steps { on at(t1) { first <- true; } on at(t2) { second <- true; } }
analog for Steps { v(p) +> if second { v2 } else if first { v1 } else { v0 }; }
module Triangle(p: Electrical) { peak: f64; half: f64; }
analog for Triangle { v(p) +> peak * (1.0 - (now() / half - 1.0).abs()); }
";

    /// The bench of the firmware library `library` placed as `mcu` with `params` (`, name: value` text), its `vss` at
    /// `vss` volts, and the circuit `circuit` (statements of `Top`, over the signals `gpio`, `vdd` and `vss`; the supply is
    /// 3.3 V). The chip has 18 pads, 4 ADC channels (channel 2 on pad 2, the others on pads 8 to 10) and 2 DAC channels on
    /// pads 16 and 17; the supply is the converters' reference.
    fn of(library: &str, params: &str, vss: f64, circuit: &str) -> McuBench {
        McuBench::with_reference(library, "vdd", params, vss, circuit)
    }

    /// The bench of `McuBench::of` whose converters' full scale is the node `reference`.
    fn with_reference(library: &str, reference: &str, params: &str, vss: f64, circuit: &str) -> McuBench {
        let path = McuFixtureLibrary::path(library);
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{parts}#[link(\"{path}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{}}\n\
             module Top() {{\n    signal gpio: [Electrical; 18];\n    signal vdd: Electrical;\n    signal vss: Electrical;\n    \
             let supply = Supply(vdd) {{ volts: 3.3 }};\n    let ground = Supply(vss) {{ volts: {vss:?} }};\n    \
             let mcu = Mcu(gpio, [gpio[8], gpio[9], gpio[2], gpio[10]], [gpio[16], gpio[17]], {reference}, vdd, vss) {{ firmware: Firmware{params} }};\n{circuit}}}\n",
            parts = McuBench::PARTS,
            path = path.display()
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        McuBench { directory }
    }

    /// A transient to `stop` printing `print`, run to its table.
    fn run(&self, stop: f64, print: &[&str]) -> McuTable {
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
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        McuTable(session.run(&mut Ignore).unwrap_or_else(|f| panic!("the transient runs: {}", f.report())))
    }
}

/// The table of a bench's run, read by column name.
struct McuTable(Table);

impl McuTable {
    /// The index of the column `name`.
    fn column(&self, name: &str) -> usize {
        self.0.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", self.0.columns))
    }

    /// The time of a row, in femtoseconds.
    fn femtoseconds(row: &[TableCell]) -> i64 {
        match row[0] {
            TableCell::Real(time) => (time * 1e15).round() as i64,
            ref other => panic!("a time, not {other:?}"),
        }
    }

    /// The value of a discrete column `name` from its first row and at each change, with the time of the change in
    /// femtoseconds.
    fn changes(&self, name: &str) -> Vec<(i64, i128)> {
        let column = self.column(name);
        let mut found: Vec<(i64, i128)> = Vec::new();
        for row in &self.0.rows {
            let TableCell::Integer(value) = row[column] else { panic!("{name} is a discrete integer column: {:?}", row[column]) };
            if found.last().is_none_or(|(_, last)| *last != value) {
                found.push((McuTable::femtoseconds(row), value));
            }
        }
        found
    }

    /// The codes the firmware gave the DAC channel of the column `name` and when, from the instant it took the channel: bit
    /// 31 of the word, 2^31, says that it has it.
    fn dac_codes(&self, name: &str) -> Vec<(i64, i128)> {
        const TAKEN: i128 = 2_147_483_648;
        self.changes(name).into_iter().filter(|(_, word)| *word >= TAKEN).map(|(at, word)| (at, word - TAKEN)).collect()
    }

    /// The value of the column `name` in the last row at or before `time` seconds.
    fn at(&self, name: &str, time: f64) -> f64 {
        let column = self.column(name);
        let row = self.0.rows.iter().take_while(|row| McuTable::femtoseconds(row) <= (time * 1e15).round() as i64).last().expect("a row at or before the time");
        match row[column] {
            TableCell::Real(value) => value,
            TableCell::Integer(value) => value as f64,
            ref other => panic!("{name} is a number: {other:?}"),
        }
    }
}

/// The formulas of the pins (§22.15) at the default params.
struct Formula;

impl Formula {
    /// The pad's resistance driving high or low (`ron`).
    const RON: f64 = 25.0;
    /// The pull's resistance (`rpull`).
    const RPULL: f64 = 45e3;
    /// A pin's leakage to `vss` (`rleak`).
    const RLEAK: f64 = 1e12;
    /// A DAC's output resistance (`rdac`).
    const RDAC: f64 = 1e3;
    /// The supply, the converters' full scale with `vss` at 0.
    const VDD: f64 = 3.3;

    /// The node voltage of conductances to fixed voltages: `(Σ v/r) / (Σ 1/r)` over `(volts, ohms)`.
    fn node(branches: &[(f64, f64)]) -> f64 {
        branches.iter().map(|(volts, ohms)| volts / ohms).sum::<f64>() / branches.iter().map(|(_, ohms)| 1.0 / ohms).sum::<f64>()
    }

    /// The ADC code of `volts` over `vref` with `bits` bits.
    fn code(volts: f64, vref: f64, bits: u32) -> i128 {
        ((volts / vref).clamp(0.0, 1.0) * f64::from((1u32 << bits) - 1)).round() as i128
    }

    /// Whether `seen` is `wanted` to a part in 10^9.
    fn close(seen: f64, wanted: f64) -> bool {
        (seen - wanted).abs() <= 1e-9 * wanted.abs().max(1e-3)
    }
}

/// An instant in microseconds, in femtoseconds.
const US: i64 = 1_000_000_000;

#[test]
fn firmware_library_binds_as_mcu_io() {
    // `Blink` drives GPIO 0 low at `output(0)` (0), then toggles it after each pass's cost and its 1 ms delay
    let bench = McuBench::of(McuFixtureLibrary::BLINK, "", 0.0, "");
    let table = bench.run(2.5e-3, &["Top.mcu.io.drive[0]", "Top.mcu.io.pull[0]"]);
    assert_eq!(table.changes("Top.mcu.io.drive[0]"), vec![(0, 0), (2 * US, 1), (1004 * US, 0), (2006 * US, 1)]);
    assert_eq!(table.changes("Top.mcu.io.pull[0]"), vec![(0, 0)], "an output has no pull");
}

#[test]
fn driven_gpio_is_vdd_or_zero_behind_ron() {
    // GPIO 0 loaded by 1 kΩ to 1.65 V: driving high it is v(vdd) behind `ron`, driving low 0 behind `ron`
    let bench = McuBench::of(McuFixtureLibrary::BLINK, "", 0.0, "    signal mid: Electrical;\n    let half = Supply(mid) { volts: 1.65 };\n    let load = Resistor(gpio[0], mid) { r: 1k };\n");
    let table = bench.run(2e-3, &["Top.gpio[0]"]);
    let high = Formula::node(&[(Formula::VDD, Formula::RON), (1.65, 1e3), (0.0, Formula::RLEAK)]);
    let low = Formula::node(&[(0.0, Formula::RON), (1.65, 1e3), (0.0, Formula::RLEAK)]);
    let (seen_high, seen_low) = (table.at("Top.gpio[0]", 0.5e-3), table.at("Top.gpio[0]", 1.5e-3));
    assert!(Formula::close(seen_high, high), "high: {seen_high} V, the formula {high} V");
    assert!(Formula::close(seen_low, low), "low: {seen_low} V, the formula {low} V");
}

#[test]
fn released_gpio_draws_only_its_pull() {
    // `InputReport` releases GPIO 1 with a pull-down; GPIO 5 is never taken (released, no pull). Each is fed 3.3 V
    // through 10 kΩ: the pad draws only its pull (and its leakage), no driver current
    let circuit = "    let r1 = Resistor(vdd, gpio[1]) { r: 10k };\n    let r5 = Resistor(vdd, gpio[5]) { r: 10k };\n";
    let table = McuBench::of(McuFixtureLibrary::READER, "", 0.0, circuit).run(1e-3, &["Top.gpio[1]", "Top.gpio[5]", "Top.mcu.io.drive[1]", "Top.mcu.io.pull[1]"]);
    assert_eq!((table.at("Top.mcu.io.drive[1]", 0.5e-3), table.at("Top.mcu.io.pull[1]", 0.5e-3)), (2.0, 2.0), "GPIO 1 is released, pulled down");
    let pulled = Formula::node(&[(Formula::VDD, 10e3), (0.0, Formula::RPULL), (0.0, Formula::RLEAK)]);
    let free = Formula::node(&[(Formula::VDD, 10e3), (0.0, Formula::RLEAK)]);
    let (seen_pulled, seen_free) = (table.at("Top.gpio[1]", 0.5e-3), table.at("Top.gpio[5]", 0.5e-3));
    assert!(Formula::close(seen_pulled, pulled), "GPIO 1: {seen_pulled} V, the formula {pulled} V");
    assert!(Formula::close(seen_free, free), "GPIO 5: {seen_free} V, the formula {free} V");
}

#[test]
fn pull_up_and_down_are_rpull_to_vdd_and_vss() {
    // `vss` at 0.5 V. `FlexToggle` holds GPIO 3 released with a pull-up from 1.004 ms to 2.008 ms, loaded by 100 kΩ to
    // ground: `rpull` to vdd. `InputReport` pulls GPIO 1 down, fed by 100 kΩ from vdd: `rpull` to vss
    let up = McuBench::of(McuFixtureLibrary::FLEX, "", 0.5, "    let load = Resistor(gpio[3], gnd) { r: 100k };\n").run(1.8e-3, &["Top.gpio[3]", "Top.mcu.io.drive[3]", "Top.mcu.io.pull[3]"]);
    assert_eq!((up.at("Top.mcu.io.drive[3]", 1.5e-3), up.at("Top.mcu.io.pull[3]", 1.5e-3)), (2.0, 1.0), "GPIO 3 is released, pulled up");
    let wanted = Formula::node(&[(Formula::VDD, Formula::RPULL), (0.0, 100e3), (0.5, Formula::RLEAK)]);
    let seen = up.at("Top.gpio[3]", 1.5e-3);
    assert!(Formula::close(seen, wanted), "pull-up: {seen} V, the formula {wanted} V");
    let down = McuBench::of(McuFixtureLibrary::READER, "", 0.5, "    let feed = Resistor(vdd, gpio[1]) { r: 100k };\n").run(1e-3, &["Top.gpio[1]"]);
    let wanted = Formula::node(&[(Formula::VDD, 100e3), (0.5, Formula::RPULL), (0.5, Formula::RLEAK)]);
    let seen = down.at("Top.gpio[1]", 0.5e-3);
    assert!(Formula::close(seen, wanted), "pull-down: {seen} V, the formula {wanted} V");
}

#[test]
fn gpio_read_thresholds_with_hysteresis_and_x_is_unknown() {
    // GPIO 1 follows a triangle 0 → 3.3 V → 0 over 4 ms: its level turns 1 where it rises past `vih` · 3.3 = 2.31 V, at
    // 2.31/3.3 · 2 ms = 1.4 ms, and 0 where it falls past `vil` · 3.3 = 0.99 V, at 4 ms − 0.99/3.3 · 2 ms = 3.4 ms; a
    // digital net resolved to X or Z is the code 2, which the HAL reads as unknown
    let circuit = "    let wave = Triangle(gpio[1]) { peak: 3.3, half: 2m };\n    signal unknown: Bit<u8>;\n    signal open: Bit<u8>;\n    \
                   unknown = std::mcu::PadLevel::code(Driven { v: Logic::X, s: Strength::Strong });\n    open = std::mcu::PadLevel::code(Driven::Z);\n";
    let table = McuBench::of(McuFixtureLibrary::READER, "", 0.0, circuit).run(4e-3, &["Top.gpio[1]", "Top.mcu.io.level[1]", "Top.unknown", "Top.open"]);
    let changes = table.changes("Top.mcu.io.level[1]");
    assert_eq!(changes.iter().map(|(_, level)| *level).collect::<Vec<_>>(), vec![0, 1, 0], "{changes:?}");
    let (rise, fall) = (changes[1].0 as f64 * 1e-15, changes[2].0 as f64 * 1e-15);
    assert!((rise - 1.4e-3).abs() < 1e-9, "the rise at {rise} s");
    assert!((fall - 3.4e-3).abs() < 1e-9, "the fall at {fall} s");
    assert_eq!((table.at("Top.unknown", 1e-3), table.at("Top.open", 1e-3)), (2.0, 2.0), "X and Z are the code 2");
}

#[test]
fn flex_pin_switches_at_the_call_instant() {
    // `FlexToggle` on GPIO 3. Taken at 0 (released, one call); after a pass of the loop it is an output at high at 2 µs;
    // after 1 ms and a pass, an input with a pull-up at 1.004 ms, read and printed (two calls); an open-drain pin with no
    // pull at 2.008 ms (released) and low a call later, 2.009 ms; released at 3.011 ms. Each change is the call's instant,
    // and the pad follows from it
    let table = McuBench::of(McuFixtureLibrary::FLEX, "", 0.0, "    let load = Resistor(gpio[3], gnd) { r: 100k };\n").run(3.5e-3, &["Top.gpio[3]", "Top.mcu.io.drive[3]", "Top.mcu.io.pull[3]"]);
    assert_eq!(table.changes("Top.mcu.io.drive[3]"), vec![(0, 2), (2 * US, 1), (1004 * US, 2), (2009 * US, 0), (3011 * US, 2)]);
    assert_eq!(table.changes("Top.mcu.io.pull[3]"), vec![(0, 0), (1004 * US, 1), (2008 * US, 0)]);
    let high = Formula::node(&[(Formula::VDD, Formula::RON), (0.0, 100e3), (0.0, Formula::RLEAK)]);
    assert!(table.at("Top.gpio[3]", 2e-6) < 1e-6, "still low at the call's instant: the ramp starts there");
    assert!(Formula::close(table.at("Top.gpio[3]", 2e-6 + 20e-9), high), "high a rise time after: {}", table.at("Top.gpio[3]", 2e-6 + 20e-9));
    // open-drain low with no pull: `ron` and the load to ground
    let low = Formula::node(&[(0.0, Formula::RON), (0.0, 100e3), (0.0, Formula::RLEAK)]);
    assert!(Formula::close(table.at("Top.gpio[3]", 2.009e-3 + 20e-9), low), "open-drain low: {}", table.at("Top.gpio[3]", 2.009e-3 + 20e-9));
}

/// The reads of the ADC of a run of `InputReport`, which converts channel 2.
struct AdcReads;

impl AdcReads {
    /// The probes of channel 2.
    const PROBES: [&'static str; 4] = ["Top.mcu.io.adc_sample[2]", "Top.mcu.io.adc_convert[2]", "Top.mcu.io.adc_done[2]", "Top.mcu.io.adc_code[2]"];

    /// The instant each sampling ends, in femtoseconds: the switch opens and the capacitor holds.
    fn held(table: &McuTable) -> Vec<i64> {
        table.changes(AdcReads::PROBES[0]).into_iter().skip(1).filter(|(_, closed)| *closed == 0).map(|(at, _)| at).collect()
    }

    /// The code of each conversion, at the instant it ends; the conversions are numbered 1, 2, …
    fn codes(table: &McuTable) -> Vec<i128> {
        let done = table.changes(AdcReads::PROBES[2]);
        assert_eq!(done.iter().map(|(_, number)| *number).collect::<Vec<_>>(), (0..done.len() as i128).collect::<Vec<_>>(), "each conversion ends once, in order");
        done.iter().skip(1).map(|(at, _)| table.at(AdcReads::PROBES[3], *at as f64 * 1e-15) as i128).collect()
    }
}

#[test]
fn adc_code_follows_the_quantize_formula() {
    // `InputReport` reads ADC 2 each pass, about 6 µs, 1.01 ms, 2.02 ms and 3.03 ms; the input steps from −0.5 V (below 0)
    // to 1.234 V (inside) at 1.5 ms and to 4 V (above the reference) at 2.5 ms. The sampling capacitor settles in
    // 500 Ω · 10 pF = 5 ns, far under the 1 µs of the sample, so each code is of the input at its read
    let circuit = "    let input = Steps(gpio[2]) { v0: -0.5, v1: 1.234, v2: 4.0, t1: 1.5m, t2: 2.5m };\n";
    let table = McuBench::of(McuFixtureLibrary::READER, "", 0.0, circuit).run(3.5e-3, &AdcReads::PROBES);
    let wanted = [-0.5, -0.5, 1.234, 4.0].map(|volts| Formula::code(volts, Formula::VDD, 12));
    assert_eq!(AdcReads::codes(&table), wanted, "0 below, round(1.234 / 3.3 · 4095) inside, 4095 above");
    // the full scale is the reference node's: 2 V
    let source = "    signal full: Electrical;\n    let scale = Supply(full) { volts: 2.0 };\n";
    let narrow = McuBench::with_reference(McuFixtureLibrary::READER, "full", "", 0.0, &format!("{source}{circuit}")).run(2.5e-3, &AdcReads::PROBES);
    assert_eq!(AdcReads::codes(&narrow).last(), Some(&Formula::code(1.234, 2.0, 12)), "round(1.234 / 2 · 4095)");
    // the code is of the pad over `vss`, over the reference over `vss`: with `vss` at 0.5 V, 1.234 V reads as 0.734 V of 2.8 V
    let raised = McuBench::of(McuFixtureLibrary::READER, "", 0.5, circuit).run(2.5e-3, &AdcReads::PROBES);
    assert_eq!(AdcReads::codes(&raised).last(), Some(&Formula::code(1.234 - 0.5, Formula::VDD - 0.5, 12)), "round(0.734 / 2.8 · 4095)");
}

#[test]
fn adc_read_returns_the_code_of_the_accepted_solution() {
    // ADC 2 on a triangle of 3.3 V that peaks at 4.5 ms, read about every millisecond: each code is the quantized voltage
    // of the accepted solution at the instant the sample ends. The capacitor lags the ramp by 5 ns · 733 V/s = 4 µV, under
    // a two hundredth of a step of the converter
    let circuit = "    let ramp = Triangle(gpio[2]) { peak: 3.3, half: 4.5m };\n";
    let probes = ["Top.gpio[2]", AdcReads::PROBES[0], AdcReads::PROBES[1], AdcReads::PROBES[2], AdcReads::PROBES[3]];
    let table = McuBench::of(McuFixtureLibrary::READER, "", 0.0, circuit).run(4.5e-3, &probes);
    let held = AdcReads::held(&table);
    assert_eq!(held.len(), 5, "five reads: {held:?}");
    let wanted: Vec<i128> = held.iter().map(|at| Formula::code(table.at("Top.gpio[2]", *at as f64 * 1e-15), Formula::VDD, 12)).collect();
    assert_eq!(AdcReads::codes(&table), wanted, "the reads ending at {held:?} fs");
}

#[test]
fn adc_read_and_edge_at_one_instant_follow_the_microstep() {
    // A step of ADC 2 from 1 V to 2 V at the instant the second sample ends, which a first run with no step says: the read
    // keeps the solution accepted at that instant, before the step moves the node, and two runs agree
    let steps = |at: f64| format!("    let input = Steps(gpio[2]) {{ v0: 1.0, v1: 2.0, v2: 2.0, t1: {at:e}, t2: {:e} }};\n", at + 1e-6);
    let probes = ["Top.gpio[2]", AdcReads::PROBES[0], AdcReads::PROBES[1], AdcReads::PROBES[2], AdcReads::PROBES[3]];
    let unstepped = McuBench::of(McuFixtureLibrary::READER, "", 0.0, &steps(9e-3)).run(2.5e-3, &probes);
    let at = AdcReads::held(&unstepped)[1] as f64 * 1e-15;
    let bench = McuBench::of(McuFixtureLibrary::READER, "", 0.0, &steps(at));
    let first = bench.run(2.5e-3, &probes);
    assert_eq!(AdcReads::held(&first)[1] as f64 * 1e-15, at, "the step does not move the read");
    let codes = [1.0, 1.0, 2.0].map(|volts| Formula::code(volts, Formula::VDD, 12));
    assert_eq!(AdcReads::codes(&first), codes, "the read at the step's instant keeps the code of 1 V, the next one sees the step");
    assert_eq!(first.at("Top.gpio[2]", at), 1.0, "the accepted solution at the instant is 1 V");
    let second = bench.run(2.5e-3, &probes);
    assert_eq!(AdcReads::codes(&second), codes, "the order at the instant is the same in every run");
}

#[test]
fn dac_is_a_source_behind_rdac() {
    // `DacRamp` writes DAC 0 (pad 16) the codes 0, 16, 32, … each millisecond; loaded by 1 kΩ to ground, the pin is
    // `code / 255` of the reference behind `rdac`, and moves in `tr`
    let table = McuBench::of(McuFixtureLibrary::DAC, "", 0.0, "    let load = Resistor(gpio[16], gnd) { r: 1k };\n").run(3.5e-3, &["Top.gpio[16]", "Top.mcu.io.dac_code[0]"]);
    let codes = table.dac_codes("Top.mcu.io.dac_code[0]");
    assert_eq!(codes.iter().map(|(_, code)| *code).collect::<Vec<_>>(), vec![0, 16, 32, 48], "{codes:?}");
    for (at, code) in &codes[1..] {
        let settled = *at as f64 * 1e-15 + 0.5e-3;
        let wanted = Formula::node(&[(*code as f64 / 255.0 * Formula::VDD, Formula::RDAC), (0.0, 1e3), (0.0, Formula::RLEAK)]);
        let seen = table.at("Top.gpio[16]", settled);
        assert!(Formula::close(seen, wanted), "code {code}: {seen} V, the formula {wanted} V");
        let at_write = table.at("Top.gpio[16]", *at as f64 * 1e-15);
        assert!(at_write < wanted, "the source moves in `tr` from the write: {at_write} V at the write");
        let moved = table.at("Top.gpio[16]", *at as f64 * 1e-15 + 20e-9);
        assert!(Formula::close(moved, wanted), "code {code}: {moved} V two rise times (`tr`, 10 ns) after the write, the formula {wanted} V");
    }
    // the source is relative to `vss`, of a reference of 2.8 V over it: with `vss` at 0.5 V and the load to `vss`, code 16
    // is 0.5 V + 16 / 255 · 2.8 V behind `rdac`
    let raised = McuBench::of(McuFixtureLibrary::DAC, "", 0.5, "    let load = Resistor(gpio[16], vss) { r: 1k };\n").run(1.5e-3, &["Top.gpio[16]", "Top.mcu.io.dac_code[0]"]);
    let (at, code) = raised.dac_codes("Top.mcu.io.dac_code[0]")[1];
    let wanted = Formula::node(&[(0.5 + code as f64 / 255.0 * (Formula::VDD - 0.5), Formula::RDAC), (0.5, 1e3), (0.5, Formula::RLEAK)]);
    let seen = raised.at("Top.gpio[16]", at as f64 * 1e-15 + 0.4e-3);
    assert!(Formula::close(seen, wanted), "code {code} over vss at 0.5 V: {seen} V, the formula {wanted} V");
}
