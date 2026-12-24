//! The ADC and the DAC of `std::mcu` through `Session`: the cells driven by hand, and the firmware library
//! `mcu_converters` in the generic chip.

use piperine_api::{Project, Record, RecordField, RequestOverrides, Session, Table, TableCell, Verdict};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A design over the converters' cells, written to a directory of its own.
struct ConverterBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl ConverterBench {
    /// The parts every bench may use: a source to ground, a resistor and a capacitor.
    const PARTS: &'static str = "\
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { c: f64; }
analog for Capacitor { i(p, n) +> c * ddt(p, n); }
";

    /// The firmware library `mcu_converters` in the generic chip of 18 pads, 8 ADC inputs and 2 DAC outputs, both
    /// converters against the supply of 3.3 V, with the circuit `circuit` over the signals `gpio`, `adc`, `dac` and `vdd`.
    fn chip(circuit: &str) -> ConverterBench {
        ConverterBench::of(&format!(
            "use std::mcu::{{Mcu, McuIo}};
#[link(\"{path}\")]
extern \"cosim\" module Firmware(io: McuIo) {{}}
module Top() {{
    signal gpio: [Electrical; 18];
    signal adc: [Electrical; 8];
    signal dac: [Electrical; 2];
    signal vdd: Electrical;
    let supply = Supply(vdd) {{ volts: 3.3 }};
    let mcu = Mcu(gpio, adc, dac, vdd, vdd, gnd) {{ firmware: Firmware }};
{circuit}}}",
            path = McuFixtureLibrary::path(McuFixtureLibrary::CONVERTERS).display()
        ))
    }

    /// The bench of `source`, after the parts.
    fn of(source: &str) -> ConverterBench {
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), format!("{source}\n{}", ConverterBench::PARTS)).expect("the design is written");
        ConverterBench { directory }
    }

    /// A transient to `stop` with steps of at most `stop / 400`, printing `print`: its table and its records.
    fn run(&self, stop: f64, print: &[&str]) -> (ConverterTable, Vec<Record>) {
        let project = Project::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            max_step: Some(stop / 400.0),
            print: print.iter().map(|probe| probe.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let mut kept = Kept::default();
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        (ConverterTable(table), kept.0)
    }
}

/// The table of a bench's run, read by column name.
struct ConverterTable(Table);

impl ConverterTable {
    /// The integer of the column `name` in the last row at or before `time` seconds.
    fn integer_at(&self, name: &str, time: f64) -> i128 {
        let column = self.0.columns.iter().position(|column| column.strip_prefix("Top.") == Some(name)).unwrap_or_else(|| panic!("no column {name} in {:?}", self.0.columns));
        let row = self
            .0
            .rows
            .iter()
            .take_while(|row| matches!(row[0], TableCell::Real(at) if at <= time + 1e-15))
            .last()
            .expect("a row at or before the time");
        match row[column] {
            TableCell::Integer(value) => value,
            ref other => panic!("{name} is an integer: {other:?}"),
        }
    }

    /// The time and value of each row of the real column `name`.
    fn reals(&self, name: &str) -> Vec<(f64, f64)> {
        let column = self.0.columns.iter().position(|column| column.ends_with(name)).unwrap_or_else(|| panic!("no column {name} in {:?}", self.0.columns));
        self.0
            .rows
            .iter()
            .map(|row| match (&row[0], &row[column]) {
                (TableCell::Real(time), TableCell::Real(value)) => (*time, *value),
                other => panic!("{name} is real: {other:?}"),
            })
            .collect()
    }

    /// The integer of the column `name` at the end of the run.
    fn last(&self, name: &str) -> i128 {
        self.integer_at(name, f64::MAX)
    }
}

#[test]
fn a_high_impedance_source_reads_low_by_its_settling_error() {
    // 100 kOhm over 100 kOhm from 3.3 V is 1.65 V behind 50 kOhm. The capacitor of 10 pF, empty, is connected through
    // 500 Ohm for 1 us: tau = 50500 * 10p = 505 ns, so it reaches 1 - exp(-1000 / 505) = 0.861958 of 1.65 V, and the code is
    // round(0.861958 * 0.5 * 4095) = round(1764.86) = 1765, where the settled one would be 2048.
    //
    // With 100 nF at the pin the pin gives its charge: the capacitor takes 10p / (100n + 10p) of the 1.65 V, and the divider
    // gives back under 1 part in 5000 of that in 1 us: 0.5 * (100000 / 100010) * 4095 = 2047.30, the code 2047.
    //
    // The leak of the input, 1 TOhm, takes 50k / 1T = 5e-8 of either: under 0.0002 of a code.
    let bench = ConverterBench::of(
        "use std::mcu::McuAdcInput;
module Top() {
    signal v3: Electrical;
    signal bare: Electrical;
    signal held_up: Electrical;
    signal sample: Bit<u8> = 0;
    signal convert: Bit<u32> = 0;
    signal done_bare: Bit<u32>;
    signal done_held: Bit<u32>;
    signal code_bare: Bit<u32>;
    signal code_held: Bit<u32>;
    let rail = Supply(v3) { volts: 3.3 };
    let top_bare = Resistor(v3, bare) { r: 100k };
    let bottom_bare = Resistor(bare, gnd) { r: 100k };
    let top_held = Resistor(v3, held_up) { r: 100k };
    let bottom_held = Resistor(held_up, gnd) { r: 100k };
    let at_pin = Capacitor(held_up, gnd) { c: 100n };
    let high_impedance = McuAdcInput(sample, convert, done_bare, code_bare, bare, v3, gnd);
    let with_capacitor = McuAdcInput(sample, convert, done_held, code_held, held_up, v3, gnd);
}
digital for Top {
    on at(1u) { sample <- 1; }
    on at(2u) { sample <- 0; convert <- 1; }
}",
    );
    let (table, _) = bench.run(3e-6, &["code_bare", "code_held"]);
    assert_eq!(table.last("code_bare"), 1765, "the source did not settle");
    assert_eq!(table.last("code_held"), 2047, "the capacitor at the pin supplies the charge");
}

#[test]
fn the_code_follows_the_formula_over_each_reference() {
    // Every input is an ideal source (tau = 500 * 10p = 5 ns, settled in 1 us). The code is
    // round(clamp((gain * v + offset) / vref, 0, 1) * 4095, bent by the INL):
    // - 1.0 V over an internal 1.25 V: 0.8 * 4095 = 3276; over the supply of 3.3 V: 1240.91 -> 1241; over a pin at 2.5 V:
    //   0.4 * 4095 = 1638.
    // - 1.5 V over 1.25 V is over the scale: 4095. -0.5 V is under it: 0.
    // - gain 1.1 and offset 0.1 V on 1.0 V over 3.3 V: 1.2 V, 1489.09 -> 1489.
    // - INL [4, 8, 2] codes at 1/4, 1/2, 3/4, straight between and 0 at the ends:
    //   1/8 of the scale (0.4125 V): 511.875 + 2 = 513.875 -> 514;
    //   3/8 (1.2375 V): 1535.625 + 6 = 1541.625 -> 1542;
    //   5/8 (2.0625 V): 2559.375 + 5 = 2564.375 -> 2564;
    //   7/8 (2.8875 V): 3583.125 + 1 = 3584.125 -> 3584.
    let inputs = [
        ("internal", "1.0", "internal_reference", "", 3276),
        ("supply", "1.0", "rail", "", 1241),
        ("pin", "1.0", "pin_reference", "", 1638),
        ("over", "1.5", "internal_reference", "", 4095),
        ("under", "-0.5", "rail", "", 0),
        ("trimmed", "1.0", "rail", "gain: 1.1, offset: 0.1", 1489),
        ("first", "0.4125", "rail", "inl: [4.0, 8.0, 2.0]", 514),
        ("second", "1.2375", "rail", "inl: [4.0, 8.0, 2.0]", 1542),
        ("third", "2.0625", "rail", "inl: [4.0, 8.0, 2.0]", 2564),
        ("fourth", "2.8875", "rail", "inl: [4.0, 8.0, 2.0]", 3584),
    ];
    let channels: String = inputs
        .iter()
        .map(|(name, volts, reference, params, _)| {
            format!(
                "    signal in_{name}: Electrical;\n    signal done_{name}: Bit<u32>;\n    signal code_{name}: Bit<u32>;\n    \
                 let source_{name} = Supply(in_{name}) {{ volts: {volts} }};\n    \
                 let channel_{name} = McuAdcInput(sample, convert, done_{name}, code_{name}, in_{name}, {reference}, gnd) {{ {params} }};\n"
            )
        })
        .collect();
    let bench = ConverterBench::of(&format!(
        "use std::mcu::McuAdcInput;
module Top() {{
    signal rail: Electrical;
    signal internal_reference: Electrical;
    signal pin_reference: Electrical;
    signal sample: Bit<u8> = 0;
    signal convert: Bit<u32> = 0;
    let supply = Supply(rail) {{ volts: 3.3 }};
    let internal = Supply(internal_reference) {{ volts: 1.25 }};
    let at_pin = Supply(pin_reference) {{ volts: 2.5 }};
{channels}}}
digital for Top {{
    on at(1u) {{ sample <- 1; }}
    on at(2u) {{ sample <- 0; convert <- 1; }}
}}"
    ));
    let columns: Vec<String> = inputs.iter().map(|(name, ..)| format!("code_{name}")).collect();
    let print: Vec<&str> = columns.iter().map(String::as_str).collect();
    let (table, _) = bench.run(3e-6, &print);
    for ((name, _, _, _, code), column) in inputs.iter().zip(&columns) {
        assert_eq!(table.last(column), *code, "the channel `{name}`");
    }
}

#[test]
fn the_noise_is_the_seeds_and_each_channels_own() {
    // 1.65 V over 3.3 V with 10 mV of noise, one standard deviation: 12.4 codes. The draws are those of the generator, so
    // the test holds the relations: one seed gives one sequence of codes, in the same run and in the next; another seed
    // (the chip gives channel `k` the seed `seed + k`) gives another; and the conversions of one channel differ.
    let bench = ConverterBench::of(
        "use std::mcu::McuAdcInput;
module Top() {
    signal middle: Electrical;
    signal rail: Electrical;
    signal sample: Bit<u8> = 0;
    signal convert: Bit<u32> = 0;
    signal done_one: Bit<u32>;
    signal done_again: Bit<u32>;
    signal done_other: Bit<u32>;
    signal one: Bit<u32>;
    signal again: Bit<u32>;
    signal other: Bit<u32>;
    let supply = Supply(rail) { volts: 3.3 };
    let source = Supply(middle) { volts: 1.65 };
    let first = McuAdcInput(sample, convert, done_one, one, middle, rail, gnd) { noise: 0.01, seed: 1 };
    let second = McuAdcInput(sample, convert, done_again, again, middle, rail, gnd) { noise: 0.01, seed: 1 };
    let third = McuAdcInput(sample, convert, done_other, other, middle, rail, gnd) { noise: 0.01, seed: 2 };
}
digital for Top {
    on at(1u) { sample <- 1; }
    on at(2u) { convert <- 1; }
    on at(3u) { convert <- 2; }
    on at(4u) { convert <- 3; }
    on at(5u) { convert <- 4; }
}",
    );
    let sequence = |table: &ConverterTable, name: &str| -> Vec<i128> { [2.5e-6, 3.5e-6, 4.5e-6, 5.5e-6].iter().map(|time| table.integer_at(name, *time)).collect() };
    let (table, _) = bench.run(6e-6, &["one", "again", "other"]);
    let one = sequence(&table, "one");
    assert_eq!(sequence(&table, "again"), one, "one seed, one sequence");
    assert_ne!(sequence(&table, "other"), one, "another seed, another sequence");
    assert!(one.iter().any(|code| *code != one[0]), "a draw for each conversion: {one:?}");
    let (repeated, _) = bench.run(6e-6, &["one", "again", "other"]);
    assert_eq!(sequence(&repeated, "one"), one, "the next run draws the same");
}

#[test]
fn a_reference_of_zero_volts_fails_the_run_by_name() {
    // The reference is a source of 0 V: the conversion at 2 us fails the run. The record of the volts and the `fatal` are
    // of the instance `channel`, the converter.
    let bench = ConverterBench::of(
        "use std::mcu::McuAdcInput;
module Top() {
    signal middle: Electrical;
    signal dead: Electrical;
    signal sample: Bit<u8> = 0;
    signal convert: Bit<u32> = 0;
    signal done: Bit<u32>;
    signal code: Bit<u32>;
    let source = Supply(middle) { volts: 1.0 };
    let reference = Supply(dead) { volts: 0.0 };
    let channel = McuAdcInput(sample, convert, done, code, middle, dead, gnd);
}
digital for Top {
    on at(1u) { sample <- 1; }
    on at(2u) { sample <- 0; convert <- 1; }
}",
    );
    let (_, records) = bench.run(3e-6, &["code"]);
    let verdict = Verdict::judge(&records);
    let fatal = verdict.fatal().expect("the run fails");
    assert!(fatal.instance.ends_with("channel"), "the converter is named: {}", fatal.instance);
    assert_eq!(
        fatal.fields.last(),
        Some(&("msg".to_string(), RecordField::Text("the reference of an ADC is at 0 V or less: see the record `adc_reference` of this converter".into())))
    );
    let volts = records.iter().find(|record| record.stream == "adc_reference").expect("the volts are recorded");
    assert_eq!(volts.instance, fatal.instance);
    assert_eq!(volts.fields, vec![("volts".to_string(), RecordField::Real(0.0))]);
}

/// What the firmware of a chip's bench printed.
struct PrintedLines;

impl PrintedLines {
    /// The text of each record of the stream `serial`.
    fn of(records: &[Record]) -> Vec<String> {
        records
            .iter()
            .filter(|record| record.stream == "serial")
            .map(|record| match record.fields.as_slice() {
                [(_, RecordField::Text(text))] => text.clone(),
                other => panic!("one text field, not {other:?}"),
            })
            .collect()
    }
}

#[test]
fn the_four_traits_share_one_queue() {
    // Each input is an ideal source, settled in the sample time of 1 us (tau = 5 ns), over 3.3 V: the codes are
    // round(v / 3.3 * 4095): 1.0 V -> 1241 (inputs 0 and 1, read blocking and awaited), 2.0 V -> 2482 and 0.5 V -> 620 (the
    // sequence), 1.5 V -> 1861 (triggered at the centre of the PWM), 2.5 V -> 3102 and 3.0 V -> 3723 (the stream, two
    // rounds). Every conversion of the one converter goes through its queue: a code of another request is a wrong number.
    let volts = [1.0, 1.0, 2.0, 0.5, 1.5, 2.5, 3.0, 0.0];
    let mut circuit = String::from("    let select = Resistor(gpio[8], gnd) { r: 1k };\n");
    for (input, volts) in volts.iter().enumerate() {
        circuit.push_str(&format!("    let source_{input} = Supply(adc[{input}]) {{ volts: {volts:?} }};\n"));
    }
    let (_, records) = ConverterBench::chip(&circuit).run(100e-6, &[]);
    assert_eq!(PrintedLines::of(&records), ["one=1241 async=1241 sequence=[2482, 620] triggered=1861 stream=[3102, 3723, 3102, 3723]"]);
}

#[test]
fn the_dac_is_a_level_behind_its_resistance() {
    // Code 100 of 255 over 3.3 V is 1.294118 V. DAC 0 has a load of 1 kOhm behind its own 1 kOhm, so the node holds half,
    // 0.647059 V. Each call takes 1 us: the firmware takes pad 8 and reads it, takes the two outputs, at
    // code 0, waits 10 us and writes at 14 us, and the level moves in tr = 10 ns: a straight ramp from 0 at 14.00 us to the end
    // value at 14.01 us. The code 300 is refused and moves nothing.
    // DAC 1 drives ADC input 0 alone, which draws nothing once settled: 1.294118 / 3.3 * 4095 = 1605.88 -> 1606.
    let mut circuit = String::from(
        "    let select = Resistor(gpio[8], vdd) { r: 1k };
    let load = Resistor(dac[0], gnd) { r: 1k };
    let back = Resistor(dac[1], adc[0]) { r: 1.0 };
",
    );
    for input in 1..8 {
        circuit.push_str(&format!("    let source_{input} = Supply(adc[{input}]) {{ volts: 0.0 }};\n"));
    }
    let (table, records) = ConverterBench::chip(&circuit).run(40e-6, &["dac[0]"]);
    let full = 100.0 / 255.0 * 3.3 / 2.0;
    let rows = table.reals("dac[0]");
    for (time, volts) in &rows {
        let ramp = ((time - 14e-6) / 10e-9).clamp(0.0, 1.0) * full;
        assert!((volts - ramp).abs() <= 1e-6, "at {time:e} s the node is at {volts} V, not {ramp}");
    }
    assert!(rows.iter().any(|(time, _)| *time < 14e-6) && rows.iter().any(|(time, _)| *time > 22e-6), "the run covers both writes");
    assert_eq!(PrintedLines::of(&records), ["max=255 back=1606 over=the DAC code 300 is out of the range 0..=255"]);
}

#[test]
fn a_channel_nothing_is_wired_to_reads_ground() {
    // the leak of the input is all that holds its node: 0 V, the code 0
    let bench = ConverterBench::of(
        "use std::mcu::McuAdcInput;
module Top() {
    signal rail: Electrical;
    signal alone: Electrical;
    signal sample: Bit<u8> = 0;
    signal convert: Bit<u32> = 0;
    signal done: Bit<u32>;
    signal code: Bit<u32>;
    let supply = Supply(rail) { volts: 3.3 };
    let channel = McuAdcInput(sample, convert, done, code, alone, rail, gnd);
}
digital for Top {
    on at(1u) { sample <- 1; }
    on at(2u) { sample <- 0; convert <- 1; }
}",
    );
    let (table, _) = bench.run(3e-6, &["done", "code"]);
    assert_eq!((table.last("done"), table.last("code")), (1, 0));
}

#[test]
fn a_dac_nobody_took_is_off_its_pad() {
    // Until 2 us no firmware has the two DACs. A pad that drives high behind 25 ohm into 1 kOhm is at 3.3 * 1000 / 1025 =
    // 3.219512 V, with a DAC on it or not, and a released pad with its pull-up of 45 kOhm is at 3.3 V. The leaks of 1e12 ohm
    // move them by less than 0.2 uV. Then both are taken: at full scale, 3.3 V behind 1 kOhm on the same load, now released, is
    // 1.65 V; at code 0, 0 V behind 1 kOhm against the pull-up is 3.3 / 46 = 0.071739 V.
    let bench = ConverterBench::of(
        "use std::mcu::{McuDacOutput, McuPadCell};
module Top() {
    signal rail: Electrical;
    signal plain: Electrical;
    signal shared: Electrical;
    signal pulled: Electrical;
    signal high: Bit<u8> = 1;
    signal none: Bit<u8> = 0;
    signal released: Bit<u8> = 2;
    signal up: Bit<u8> = 1;
    signal drive: Bit<u8> = 1;
    signal full: Bit<u32> = 0;
    signal empty: Bit<u32> = 0;
    signal levels: [Bit<u8>; 3];
    signal edges: [Bit<u32>; 3];
    let supply = Supply(rail) { volts: 3.3 };
    let plain_pad = McuPadCell(high, none, none, none, levels[0], edges[0], plain, rail, gnd);
    let plain_load = Resistor(plain, gnd) { r: 1k };
    let shared_pad = McuPadCell(drive, none, none, none, levels[1], edges[1], shared, rail, gnd);
    let shared_load = Resistor(shared, gnd) { r: 1k };
    let shared_dac = McuDacOutput(full, shared, rail, gnd);
    let pulled_pad = McuPadCell(released, up, none, none, levels[2], edges[2], pulled, rail, gnd);
    let pulled_dac = McuDacOutput(empty, pulled, rail, gnd);
}
digital for Top {
    on at(2u) {
        drive <- 2;
        full <- 2147483648 + 255;
        empty <- 2147483648;
    }
}",
    );
    let (table, _) = bench.run(4e-6, &["plain", "shared", "pulled"]);
    let near = |name: &str, time: f64, wanted: f64| {
        let (_, volts) = table.reals(name).into_iter().take_while(|(at, _)| *at <= time + 1e-15).last().expect("a row at or before the time");
        assert!((volts - wanted).abs() <= 1e-6, "{name} at {time:e} s: {volts} V, not {wanted}");
    };
    near("plain", 1e-6, 3.3 * 1000.0 / 1025.0);
    near("shared", 1e-6, 3.3 * 1000.0 / 1025.0);
    near("pulled", 1e-6, 3.3);
    near("shared", 3e-6, 1.65);
    near("pulled", 3e-6, 3.3 / 46.0);
}
