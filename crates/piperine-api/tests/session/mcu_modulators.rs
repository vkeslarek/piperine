//! The PWM, the power PWM with its break and the timers through `Session`, on a buck stage.
//!
//! The library `mcu_buck` drives a synchronous buck of 5 V in, 10 µH and 47 µF, with 2.5 Ω of load: pad 1 is its high gate,
//! pad 2 its low gate, pad 3 the output of a comparator on the inductor's current, and ADC input 0 half its output. Pads 4
//! and 5 are straps: 4 high is no dead time, 5 high is a fixed duty of a half from the start.

use piperine_api::{Project, Record, RecordField, RequestOverrides, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The stage and the chip that drives it, written to a directory of its own.
struct BuckBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl BuckBench {
    /// The input, in volts.
    const INPUT: f64 = 5.0;
    /// The inductor, in henries.
    const INDUCTANCE: f64 = 10e-6;
    /// The output capacitor, in farads.
    const CAPACITANCE: f64 = 47e-6;
    /// The period of the PWM, in seconds: 200 kHz.
    const PERIOD: f64 = 5e-6;
    /// The supply of the chip, the full scale of its ADC.
    const SUPPLY: f64 = 3.3;
    /// The step of a gate and of a switch, in seconds: the pads' `tr`.
    const RAMP: f64 = 10e-9;

    /// The parts of the bench. Each switch is a resistance that follows its gate, with a diode of 0.7 V and 20 mΩ across it:
    /// the inductor's current needs a way in the dead time. The comparator is high while that current is over `limit`.
    const PARTS: &'static str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
module BuckStage(input: Electrical, output: Electrical, high: Electrical, low: Electrical, over: Electrical, vss: Electrical) {
    l: f64 = 10u where l > 0.0;
    c: f64 = 47u where c > 0.0;
    ron: f64 = 20m where ron > 0.0;
    roff: f64 = 1e6 where roff > 0.0;
    vth: f64 = 1.65;
    limit: f64 = 2.5;
    signal switch_node: Electrical;
    signal linkage: Flux;
    signal current: Tracked;
    signal excess: Tracked;
    signal shortfall: Tracked;
    signal tripped: Bit<u8> = 0;
    let upper = 0.5 + 0.5 * ((v(high, vss) - vth) * 5.0).tanh();
    let lower = 0.5 + 0.5 * ((v(low, vss) - vth) * 5.0).tanh();
    let above_input = v(switch_node, input) - 0.7;
    let below_ground = v(vss, switch_node) - 0.7;
    let ramp = transition(if tripped == 1 { 3.3 } else { 0.0 }, 0.0, 10n, 10n);
}
analog for BuckStage {
    i(input, switch_node) +> v(input, switch_node) * (upper / ron + (1.0 - upper) / roff);
    i(switch_node, vss) +> v(switch_node, vss) * (lower / ron + (1.0 - lower) / roff);
    i(switch_node, input) +> 0.5 / ron * (above_input + (above_input * above_input + 2.5e-5).sqrt());
    i(vss, switch_node) +> 0.5 / ron * (below_ground + (below_ground * below_ground + 2.5e-5).sqrt());
    flux(linkage) +> l * i(switch_node, output);
    v(switch_node, output) +> ddt(linkage);
    i(output, vss) +> c * ddt(output, vss);
    potential(current) +> i(switch_node, output);
    potential(excess) +> i(switch_node, output) - limit;
    potential(shortfall) +> limit - i(switch_node, output);
    i(over, vss) +> (v(over, vss) - ramp) / 25.0;
}
digital for BuckStage {
    on above(excess) { tripped <- 1; }
    on above(shortfall) { tripped <- 0; }
}
";

    /// The bench with strap 4 (no dead time) and strap 5 (a fixed duty) at the supply where asked, and at the ground where
    /// not.
    fn strapped(no_dead_time: bool, fixed_duty: bool) -> BuckBench {
        let strap = |is_high: bool| if is_high { "vdd" } else { "gnd" };
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{parts}#[link(\"{library}\")]\nextern \"cosim\" module Control(io: McuIo) {{}}\n\
             module Top() {{\n    signal pad: [Electrical; 18];\n    signal adc: [Electrical; 4];\n    signal dac: [Electrical; 2];\n    \
             signal vdd: Electrical;\n    signal vin: Electrical;\n    signal vout: Electrical;\n    \
             let logic = Supply(vdd) {{ volts: 3.3 }};\n    let rail = Supply(vin) {{ volts: 5.0 }};\n    \
             let mcu = Mcu(pad, adc, dac, vdd, vdd, gnd) {{ firmware: Control }};\n    \
             let stage = BuckStage(vin, vout, pad[1], pad[2], pad[3], gnd);\n    let load = Resistor(vout, gnd) {{ r: 2.5 }};\n    \
             let upper = Resistor(vout, adc[0]) {{ r: 10k }};\n    let lower = Resistor(adc[0], gnd) {{ r: 10k }};\n    \
             for k in 1..4 {{\n        let unused = Resistor(adc[k], gnd) {{ r: 10k }};\n    }}\n    \
             let no_dead_time = Resistor({dead}, pad[4]) {{ r: 1k }};\n    let fixed_duty = Resistor({fixed}, pad[5]) {{ r: 1k }};\n}}\n",
            parts = BuckBench::PARTS,
            library = McuFixtureLibrary::path(McuFixtureLibrary::BUCK).display(),
            dead = strap(no_dead_time),
            fixed = strap(fixed_duty),
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        BuckBench { directory }
    }

    /// A transient to `stop` seconds printing `print`, in steps of a 25th of the period at most, with every record kept.
    fn run(&self, stop: f64, print: &[&str]) -> BuckRun {
        let project = Project::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            max_step: Some(BuckBench::PERIOD / 25.0),
            print: print.iter().map(|probe| probe.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let mut kept = Kept::default();
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        BuckRun { table, records: kept.0 }
    }

    /// The ripple of the output about `output` volts, peak to peak: the triangle of the inductor's current, `V (1 − D) T / L`
    /// from end to end, charges the capacitor for half a period by a quarter of that, `V (1 − D) T² / (8 L C)`.
    fn ripple(output: f64) -> f64 {
        BuckBench::current_ripple(output) * BuckBench::PERIOD / (8.0 * BuckBench::CAPACITANCE)
    }

    /// The ripple of the inductor's current at `output` volts, peak to peak.
    fn current_ripple(output: f64) -> f64 {
        output * (1.0 - output / BuckBench::INPUT) * BuckBench::PERIOD / BuckBench::INDUCTANCE
    }
}

/// The table and the records of one run.
struct BuckRun {
    /// The table of the printed probes.
    table: Table,
    /// The records, in the order the run delivered them.
    records: Vec<Record>,
}

impl BuckRun {
    /// The column `name` as numbers: the time of each row from `from` seconds on, and its value.
    fn column(&self, name: &str, from: f64) -> Vec<(f64, f64)> {
        let index = self.table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", self.table.columns));
        let number = |cell: &TableCell| match cell {
            TableCell::Real(value) => *value,
            TableCell::Integer(value) => *value as f64,
            other => panic!("{name} is a number, not {other:?}"),
        };
        self.table.rows.iter().map(|row| (number(&row[0]), number(&row[index]))).filter(|(time, _)| *time >= from).collect()
    }

    /// The greatest size of the column `name`.
    fn peak(&self, name: &str) -> f64 {
        self.column(name, 0.0).into_iter().map(|(_, value)| value.abs()).fold(0.0, f64::max)
    }

    /// The first time from `from` on the column `name` is `value`.
    fn first(&self, name: &str, value: f64, from: f64) -> f64 {
        self.column(name, from).into_iter().find(|(_, found)| *found == value).unwrap_or_else(|| panic!("{name} is never {value} after {from} s")).0
    }

    /// The codes the firmware printed from `from` seconds on.
    fn codes(&self, from: f64) -> Vec<i32> {
        let lines = self.records.iter().filter(|record| record.stream == "serial" && record.time.is_some_and(|time| time >= from));
        lines
            .map(|record| match record.fields.as_slice() {
                [(_, RecordField::Text(text))] => text.strip_prefix("code=").and_then(|code| code.parse().ok()).unwrap_or_else(|| panic!("a code, not {text}")),
                other => panic!("one text, not {other:?}"),
            })
            .collect()
    }
}

#[test]
fn a_buck_sampled_at_the_centre_holds_its_set_point() {
    // The firmware holds the 8 high bits of the code at 96: the code of 12 bits from 1536 to 1551. One step of that is 16
    // codes, at the output 16 / 4095 · 3.3 V · 2 = 25.8 mV, and one count of the duty is 5 V / 500 = 10 mV, so a duty of the
    // set point exists. The set point is the voltage of code 1536, 1536 / 4095 · 3.3 V · 2 = 2.4756 V.
    let volts = |code: f64| code / 4095.0 * BuckBench::SUPPLY * 2.0;
    let (set_point, step) = (volts(1536.0), volts(16.0));
    // 2.4756 · 0.505 · (5 µs)² / (8 · 10 µH · 47 µF) = 8.3 mV.
    let ripple = BuckBench::ripple(set_point);
    assert!((ripple - 8.3e-3).abs() < 0.1e-3, "the ripple is {ripple} V");
    // The duty goes up by 4 counts a period to 240 of 500, 0.3 ms, about 17 under that of the set point. From there each
    // correction, 0.16 ms apart, leaves 1 − 10 / 25.8 = 0.61 of the error: 17 counts are under one step after 4 of them, 1 ms.
    // The output filter rings meanwhile, with a time constant of 2 · 2.5 Ω · 47 µF = 0.24 ms: 2.3 ms is 5 of those later.
    let run = BuckBench::strapped(false, false).run(2.6e-3, &["Top.vout"]);
    let held = run.column("Top.vout", 2.3e-3);
    assert!(held.len() > 60 * 10, "60 periods, some points in each");
    // The code is in its step, so the output is over the set point by a step and its ripple at most.
    for (time, output) in &held {
        assert!((output - set_point).abs() <= step + ripple, "{output} V at {time} s is more than {step} + {ripple} V from {set_point} V");
    }
    let (least, most) = held.iter().fold((f64::MAX, f64::MIN), |(least, most), (_, output)| (least.min(*output), most.max(*output)));
    assert!(most - least > 0.5 * ripple, "the output has its ripple: {least} to {most} V");
    // The ripple is 8.3 mV / 2 / 3.3 V · 4095 = 5 codes at the ADC. Taken at the centre of each pulse every time, the reading
    // is the same place of it: the codes differ by the rounding alone.
    let codes = run.codes(2.3e-3);
    assert!(codes.len() >= 7, "a line each 8 periods, 40 µs, of 0.3 ms: {codes:?}");
    let (least, most) = (codes.iter().min().expect("there are codes"), codes.iter().max().expect("there are codes"));
    assert!(most - least <= 1, "the reading carries no ripple: {codes:?}");
    assert!(*least >= 1536 && *most <= 1551, "the reading is in the step of the set point: {codes:?}");
}

#[test]
fn a_dead_time_keeps_the_stage_from_shooting_through() {
    // With 50 ns between the gates the input gives the inductor's current and no more: at each instant the switch or its diode
    // carries it, and the 0.1 A over it is far more than the leaks. With none, both gates cross 1.65 V together, each switch
    // half on: two times 40 mΩ over 5 V, 62.5 A.
    let print = ["i(Top.rail)", "Top.stage.current"];
    let with = BuckBench::strapped(false, false).run(0.3e-3, &print);
    let (input, inductor) = (with.peak("i(Top.rail)"), with.peak("Top.stage.current"));
    assert!(inductor > 0.2, "the stage switches: {inductor} A");
    assert!(input <= inductor + 0.1, "no current but the inductor's: {input} A of the input, {inductor} A of the inductor");
    let without = BuckBench::strapped(true, false).run(0.3e-3, &print);
    let input = without.peak("i(Top.rail)");
    assert!(input > 30.0, "the two switches conduct together: {input} A");
}

#[test]
fn a_comparator_on_the_inductor_current_stops_both_gates() {
    // A duty of a half from the start on an empty output: the inductor's current would reach 2.5 V / √(10 µH / 47 µF) = 5.4 A
    // and passes the 2.5 A of the comparator on the way. The break pad then rises for 10 ns and is high at 0.7 of the supply,
    // 7 ns after the crossing; both gates are commanded low at that instant, and stay low.
    let print = ["Top.stage.tripped", "Top.stage.current", "Top.mcu.io.level[3]", "Top.mcu.io.drive[1]", "Top.mcu.io.drive[2]"];
    let run = BuckBench::strapped(false, true).run(0.3e-3, &print);
    let crossed = run.first("Top.stage.tripped", 1.0, 0.0);
    let seen = run.first("Top.mcu.io.level[3]", 1.0, crossed);
    assert!(seen > crossed && seen - crossed <= BuckBench::RAMP, "the pad is high at {seen} s, {} s after the crossing", seen - crossed);
    assert!(run.column("Top.mcu.io.drive[1]", 0.0).iter().any(|(time, drive)| *time < seen && *drive == 1.0), "the high gate switched before");
    for gate in ["Top.mcu.io.drive[1]", "Top.mcu.io.drive[2]"] {
        // At the instant of the crossing a row may still have the level before it: the rows after that instant count.
        let after = run.column(gate, seen);
        assert!(after.iter().filter(|(time, _)| *time > seen).all(|(_, drive)| *drive == 0.0), "{gate} is low after the break");
    }
    // The current stops within what the inductor takes in the pad's delay and the gate's fall, 5 V / 10 µH · 20 ns = 10 mA.
    let peak = run.peak("Top.stage.current");
    assert!((2.5..2.5 + 0.02).contains(&peak), "the current stops at {peak} A");
}
