//! Scope: chapter 10 of the Book, "Mixed-signal": the cycle
//! counter through its comparator with hysteresis, the `D2A` converter, the delta-sigma modulator, the
//! buck converter's control loop (its `settle` check, the comparator without hysteresis and the SAR
//! ADC are refused today, asserted refused with their diagnostics), and each mistake of the chapter's
//! table, run through `piperine::`. Each test opens with the inventory ids it holds, from
//! `tests/book/inventory.tsv`.

use crate::support;

use piperine::{TableCell, RecordField, RequestOverrides};
use support::chapter::Chapter;
use support::faulty::Faulty;
use support::model::Model;
use support::printed::Printed;
use support::records::Fields;
use support::refusal::Refusal;

/// A DC source, the stimulus of most small designs of the chapter.
const SOURCE: &str = "module Vdc(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vdc { v(p) +> dc; }\n";

/// The runs the chapter's commands make.
struct Commands;

impl Commands {
    /// A transient of the top `top` to `stop`, printing every `print_step` seconds when given.
    fn transient(top: &str, stop: f64, print_step: Option<f64>) -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".to_string()), top: Some(top.to_string()), stop: Some(stop), print_step, ..RequestOverrides::default() }
    }

    /// `piperine run cycles.msl --analysis transient --stop 3e-3 --print-step 1e-3 --print count --stream pulse`.
    fn cycles() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".to_string()), stop: Some(3e-3), print_step: Some(1e-3), print: vec!["count".to_string()], streams: vec!["pulse".to_string()], ..RequestOverrides::default() }
    }

    /// `piperine run buck.msl --analysis transient --stop 12e-3 --print vout --print-step 1e-3 --stream loop`.
    fn buck() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".to_string()), stop: Some(12e-3), print: vec!["vout".to_string()], print_step: Some(1e-3), streams: vec!["loop".to_string()], ..RequestOverrides::default() }
    }
}

/// The cycle counter of the chapter's first example.
struct CycleCounter;

impl CycleCounter {
    /// The Book's `cycles.msl`: the comparator block and the complete design.
    fn model(chapter: &Chapter) -> Model {
        chapter.marked("cycles.msl", "mixed#2")
    }

}

/// The buck converter of the chapter's second example.
struct Buck;

impl Buck {
    /// The `loop` records of a run of `model` to 12 ms, as `(time, vout, err, duty)`.
    fn loop_records(model: &Model) -> Vec<(f64, f64, f64, f64)> {
        let ran = model.run(Commands::buck()).unwrap_or_else(|failure| panic!("{failure}"));
        ran.stream("loop").iter().map(|record| (record.time.expect("a time"), Fields::real(record, "vout"), Fields::real(record, "err"), Fields::real(record, "duty"))).collect()
    }

    /// The converter with the integral gain `ki` (the Book's text has `1m`).
    fn with_gain(chapter: &Chapter, ki: &str) -> Model {
        let text = chapter.text("mixed#12");
        let from = "ki: f64 = 1m where ki > 0.0;";
        assert!(text.contains(from), "the Book's text holds `{from}`");
        Model::written("buck.msl", &text.replace(from, &format!("ki: f64 = {ki} where ki > 0.0;")))
    }
}

#[test]
fn the_cycle_counter_counts_the_located_crossings_of_the_sine() {
    // mixed#1 and mixed#2 (run): the comparator block and the complete design, one file (`cycles.msl`);
    // mixed#5 holds the listing of the command; mixed~ba1dc599 "EdgeCounter's reaction runs, emits the
    // record and commits count"; mixed~b52d3509 "With a threshold of 0 V and 0.2 V of hysteresis, the
    // comparator goes high when the sine rises through +0.1 V, which first happens 15.9 us into each
    // period"; mixed~306eca43 "It prints three record lines from CycleCounter.ctr, with n=1, n=2 and n=3,
    // about 15.9 us into each millisecond. --print-step 1e-3 keeps the table to one row per millisecond, and
    // --print count to the one signal that matters, so its last row shows CycleCounter.count at 3. The
    // record times are the located crossings, not rows of the table, and bound_step keeps every step of the
    // sine at most 20 us"
    let chapter = Chapter::read();
    let ran = CycleCounter::model(&chapter).run(Commands::cycles()).unwrap_or_else(|failure| panic!("{failure}"));
    let pulses = ran.stream("pulse");
    assert_eq!(pulses.len(), 3, "three record lines");
    for ((record, count), instant) in pulses.iter().zip(1..).zip(["1.594214e-5", "1.015942e-3", "2.015942e-3"]) {
        assert_eq!(record.instance, "CycleCounter.ctr");
        assert_eq!(Fields::of(record, "n"), &piperine::RecordField::Integer(count), "n counts the pulses");
        Printed::holds(instant, record.time.expect("a time"), "the located crossing");
        Printed::holds(instant, Fields::real(record, "t"), "the record's own `t`");
    }
    let rising_through_a_tenth = (0.1f64).asin() / (2.0 * std::f64::consts::PI * 1e3);
    assert!((pulses[0].time.expect("a time") - rising_through_a_tenth).abs() < 5e-9, "the sine reaches +0.1 V at {rising_through_a_tenth:e} s, about 15.9 us");
    assert_eq!(ran.table.columns, ["time", "CycleCounter.count"], "--print count keeps the one signal");
    assert_eq!(ran.table.rows.len(), 4, "one row per millisecond, from 0 to 3 ms");
    assert_eq!(ran.table.rows[3][1], TableCell::Integer(3), "the last row shows the count at 3");
    let every_step = CycleCounter::model(&chapter).run(RequestOverrides { print_step: None, print: Vec::new(), ..Commands::cycles() }).unwrap_or_else(|failure| panic!("{failure}"));
    let times: Vec<f64> = (0..every_step.table.rows.len()).map(|row| every_step.real(row, "time")).collect();
    assert!(times.len() > 150, "a row for every accepted step: {}", times.len());
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] <= 20e-6 * (1.0 + 1e-6)), "bound_step keeps every step of the sine at most 20 us");
}

#[test]
fn the_math_methods_and_the_settle_event_run() {
    // The chapter's introduction no longer lists `settle` among what is refused, and "the math methods of
    // f64 such as sin (the sine sources) run": the sine source runs (the cycle counter above) and so does
    // the `settle` check (mixed#14), since unknown-semantics-events T5 (L52); the sentence is gone (T22)
    let chapter = Chapter::read();
    CycleCounter::model(&chapter).run(Commands::cycles()).unwrap_or_else(|failure| panic!("`sin` runs: {failure}"));
    chapter.marked("buck.msl", "mixed#14").run(Commands::buck()).unwrap_or_else(|failure| panic!("the `settle` check runs (mixed#14): {failure}"));
}

#[test]
fn the_comparator_without_hysteresis_reads_its_event_as_a_bool() {
    // mixed#10 (run): `Comparator`, `on up || dn { q <- up; }`: "in the body, up read as a bool says
    // whether it was the rising one" (§13 rule 2, design D2): `above` fires at the start, where the
    // voltage already is above, so with `a` over `b` the `up` read commits true and with `b` over `a`
    // `dn` fired, `up` reads false and `q` stays low
    let chapter = Chapter::read();
    for (a, b, wanted) in [(1.0, 0.5, true), (0.5, 1.0, false)] {
        let after = format!("{SOURCE}module Top() {{ signal a: Electrical; signal b: Electrical; signal q: Bit; let s = Vdc(a) {{ dc: {a:?} }}; let s2 = Vdc(b) {{ dc: {b:?} }}; let c = Comparator(a, b, q); }}\n");
        let ran = chapter.wrapped("comparator.msl", "", "mixed#10", &after).run(Commands::transient("Top", 1e-6, None)).unwrap_or_else(|failure| panic!("the comparator runs: {failure}"));
        let last = ran.table.rows.len() - 1;
        assert_eq!(ran.cell(last, "Top.q"), &TableCell::Bool(wanted), "a = {a} V, b = {b} V: `q` is `up` read as a `bool`");
    }
}

#[test]
fn the_digital_to_analog_converter_drives_the_supply_or_ground() {
    // mixed#11 (run): `D2A`; mixed~e784c042 "d is a bool, so the output goes to the supply or to
    // ground" (replaces the sentence "d.known() gives three cases, and the model drives half the supply for
    // 'don't know'", whose test `the_digital_to_analog_converter_drives_half_the_supply_for_unknown` ran the
    // unknown input); mixed~f53cc3cb "A converter for a Logic input makes the other choice in its own text,
    // d.to_volts(1.0), which gives half the supply for x and z" (refused with it: `Logic` is not in the library
    // yet). transition turns the stepped level into a ramp of duration tr, so the output has a real edge: with
    // vdd = 2 V and `tr` = 1 us, a low input gives 0 V, a high at 1 us ramps to 2 V (1.5 V halfway) and a low at
    // 3 us ramps back to 0 V. `D2A` reads `d` in a `let` of its body, which the earlier front end accepts: the row stays `run`
    let chapter = Chapter::read();
    let after = format!("{SOURCE}module Top() {{ signal d: Bit = false; signal a: Electrical; signal vdd: Electrical; let s = Vdc(vdd) {{ dc: 2.0 }}; let c = D2A(d, a, vdd) {{ tr: 1u }}; }}\ndigital for Top {{ on at(1u) {{ d <- true; }} on at(3u) {{ d <- false; }} }}\n");
    let ran = chapter.wrapped("d2a.msl", "", "mixed#11", &after).run(Commands::transient("Top", 5e-6, Some(5e-7))).unwrap_or_else(|failure| panic!("{failure}"));
    let level = |microseconds: f64| {
        let row = ran.table.rows.iter().position(|row| matches!(row[0], TableCell::Real(time) if (time - microseconds * 1e-6).abs() < 1e-9)).unwrap_or_else(|| panic!("no row at {microseconds} us"));
        ran.real(row, "Top.a")
    };
    assert!(level(0.5).abs() < 1e-6, "a low input is ground: {}", level(0.5));
    assert!((level(1.5) - 1.0).abs() < 1e-6, "halfway up the ramp of `tr`: {}", level(1.5));
    assert!((level(2.5) - 2.0).abs() < 1e-6, "high is the supply: {}", level(2.5));
    assert!((level(4.5)).abs() < 1e-6, "low is zero: {}", level(4.5));
}

#[test]
fn the_buck_control_loop_regulates_at_3_3_volts_with_a_duty_of_0_28() {
    // mixed#12 (run): the converter, the controller and the load, without the `digital for Buck` check
    // ("Leave the `digital for Buck` block out and the converter runs, loop records and all"); mixed#14
    // (run): with it the file runs, the `settle` event is compiled (L52); mixed~9d07c4b9 "It checks, at every
    // time point after start-up, that the output stays within 50 mV of the target" (run with it);
    // mixed~117bf721 "With the check in the file, every time point after 10 ms is tested, and the run completes
    // with every regulated record passing"; mixed~758eca03 "A buck converter steps 12 V down to 3.3 V ... the output settles near d . 12 V";
    // mixed~26ab40fd "emit(\"loop\", ...) is the window into the loop: one record per period with the sample,
    // the error and the duty just decided. duty: d prints the new value"; mixed~3bce4014 "At the end the error
    // is zero and the duty sits where 12 V times the duty, less the small drop in the switch, equals 3.3 V:
    // about 0.28"
    let chapter = Chapter::read();
    let mut with_checks = Commands::buck();
    with_checks.streams.push("checks".to_string());
    let checked = chapter.marked("buck.msl", "mixed#14").run(with_checks).unwrap_or_else(|failure| panic!("mixed#14, the converter with its `settle` check: {failure}"));
    // UE-06 AC 2: every `regulated` check record after 10 ms is a pass (the bound is 50 mV, the Book's own)
    let regulated: Vec<&_> = checked.stream("checks").into_iter().filter(|record| matches!(Fields::of(record, "name"), RecordField::Text(name) if name == "regulated")).collect();
    assert!(!regulated.is_empty(), "the check runs at the time points after 10 ms");
    for record in &regulated {
        assert!(record.time.expect("a time") > 10e-3, "the check is guarded by now() > 10m: {}", record.time.expect("a time"));
        assert_eq!(Fields::of(record, "pass"), &RecordField::Bool(true), "regulated at {:e} s: {:?}", record.time.expect("a time"), record.fields);
    }
    let records = Buck::loop_records(&chapter.marked("buck.msl", "mixed#12"));
    assert_eq!(records.len(), 1201, "one record per switching period of 10 us over 12 ms, the first at 0");
    assert!((records[1].0 - 1e-5).abs() < 1e-12 && (records[1200].0 - 12e-3).abs() < 1e-9, "the periods");
    let (_, vout, err, duty) = records[1200];
    assert!((vout - 3.3).abs() < 1e-3, "the output settles at 3.3 V: {vout}");
    assert!(err.abs() < 1e-3, "the error is zero at the end: {err}");
    assert!((duty - 0.28).abs() < 0.005, "the duty sits at about 0.28: {duty}");
    assert!((vout - duty * 12.0).abs() < 0.1, "near d . 12 V (the switch's drop is the difference): {} against {vout}", duty * 12.0);
    for pair in records.windows(2).skip(2).take(300) {
        let expected = (pair[0].3 + 1e-3 * pair[1].2).clamp(0.0, 0.9);
        assert!((pair[1].3 - expected).abs() < 1e-12, "`duty = d` is the new value: the duty of one record plus ki times the next error: {pair:?}");
    }
}

#[test]
fn the_buck_starts_from_the_operating_point_with_the_first_tick_applied() {
    // mixed~b62fd2ca "It is what a SPICE .op gives with the switch on: the output rests near 11.8 V, not at 0,
    // and the transient starts from there"; mixed~a450dbb4 "The next sample reads 11.56 V, the error is
    // negative, and the clamp holds the duty at 0 while the output falls through the filter"; mixed~67cd15b4
    // "Once it drops under 3.3 V the error turns positive and each period adds ki . err to the duty";
    // mixed~c38f7ab4 "Read the duty field down the lines: it stays at 0 while the output falls from the 11.8 V
    // of the operating point, then climbs and settles near 0.28, while the Buck.vout column of the table
    // starts at 11.8 and falls to 3.3". The tick fires at (0, 1), inside the operating point's instant (part V
    // section 16 step 4): its `hs <- true` is committed at (0, 2), the `RSwitch` reads it, and the equilibrium
    // is solved again with the switch closed, so the transient starts from 11.8 V. The first record is the
    // sample before that commit (vout 0, err 3.3, duty 0.0033)
    let chapter = Chapter::read();
    let model = chapter.marked("buck.msl", "mixed#12");
    let records = Buck::loop_records(&model);
    Printed::holds("3.299999e0", records[0].2, "the first error, the Book's 3.300");
    Printed::holds("3.299999e-3", records[0].3, "the first duty, the Book's 0.0033");
    assert!((records[1].1 - 11.56).abs() < 0.05 && (records[1].2 + 8.26).abs() < 0.05, "10 us: vout and err: {:?}", records[1]);
    assert!((records[2].1 - 10.79).abs() < 0.05 && (records[2].2 + 7.49).abs() < 0.05, "20 us: vout and err: {:?}", records[2]);
    assert!(records[1].3 == 0.0 && records[2].3 == 0.0, "the clamp holds the duty at 0: {:?} {:?}", records[1], records[2]);
    let first_positive = records.iter().skip(1).position(|record| record.3 > 0.0).expect("the duty leaves 0") + 1;
    assert!((records[first_positive].0 - 70e-6).abs() < 1e-9, "the duty leaves 0 at 70 us: {:?}", records[first_positive]);
    assert!((records[first_positive].1 - 2.0).abs() < 0.05 && (records[first_positive].3 - 0.0013).abs() < 1e-4, "vout under 3.3 V, the duty ki . err: {:?}", records[first_positive]);
    for pair in records[first_positive - 1..].windows(2).take(50) {
        assert!((pair[1].3 - (pair[0].3 + 1e-3 * pair[1].2)).abs() < 1e-12, "each period adds ki . err to the duty: {pair:?}");
    }
    let settled = records.iter().find(|record| record.0 > 1e-3 && record.2.abs() < 1e-3).expect("the error closes");
    assert!((settled.0 - 7e-3).abs() < 1e-3, "the error is under 1 mV at about 7 ms: {settled:?}");
    let ran = model.run(Commands::buck()).unwrap_or_else(|failure| panic!("{failure}"));
    assert!((ran.real(0, "Buck.vout") - 11.82).abs() < 0.05, "the table's first row is the operating point: {}", ran.real(0, "Buck.vout"));
    assert!((ran.real(ran.table.rows.len() - 1, "Buck.vout") - 3.3).abs() < 1e-3, "the column ends at 3.3");
}

#[test]
fn a_faster_integral_gain_makes_the_buck_loop_swing() {
    // mixed~41a87153: "In the buck, raise ki to 20m and look at the loop stream: does duty still settle, or
    // does it swing around 0.28? (It swings: the loop now reacts faster than the LC filter can follow.)": over
    // the last two milliseconds the duty still covers most of its range, and the output swings by volts
    let chapter = Chapter::read();
    let records = Buck::loop_records(&Buck::with_gain(&chapter, "20m"));
    let last: Vec<&(f64, f64, f64, f64)> = records.iter().filter(|record| record.0 > 10e-3).collect();
    let duties = last.iter().map(|record| record.3);
    let swing = duties.clone().fold(f64::NEG_INFINITY, f64::max) - duties.fold(f64::INFINITY, f64::min);
    assert!(swing > 0.5, "the duty does not settle: it covers {swing} of its range of 0 to 0.9");
    let outputs = last.iter().map(|record| record.1);
    let volts = outputs.clone().fold(f64::NEG_INFINITY, f64::max) - outputs.fold(f64::INFINITY, f64::min);
    assert!(volts > 5.0, "the output swings by {volts} V");
}

#[test]
fn the_delta_sigma_modulator_averages_its_input_and_starts_held_at_zero() {
    // mixed#18 (run): `DeltaSigma1` with a clock; mixed~8ab17f2d "x has one branch, so KCL gives c . dv(x)/dt
    // = (v(vin) - fb) / r": with vref = 1 V and 0.3 V in, the loop keeps the integrator bounded by driving the
    // bit high 65 % of the clocks; mixed~ac0aefe3 "Its = 0.0 holds it at 0 V through the transient's
    // operating point": the transient runs, where a Dc solve is singular and names `x` (the Book's step 6)
    let chapter = Chapter::read();
    let clock = chapter.text("values#1");
    let clock = clock.split_once("/// Counts rising edges").expect("the clock comes first").0;
    let after = format!("{SOURCE}module Top() {{ signal vin: Electrical; signal clk: Bit; signal bit: Bit; let s = Vdc(vin) {{ dc: 0.3 }}; let m = DeltaSigma1(vin, clk, bit); let o = Osc(clk) {{ f: 1M }}; }}\n{clock}");
    let model = chapter.wrapped("delta_sigma.msl", "", "mixed#18", &after);
    let ran = model.run(Commands::transient("Top", 200e-6, Some(1e-6))).unwrap_or_else(|failure| panic!("{failure}"));
    let high = (0..ran.table.rows.len()).filter(|row| ran.cell(*row, "Top.bit") == &TableCell::Bool(true)).count();
    let density = high as f64 / ran.table.rows.len() as f64;
    assert!((density - 0.65).abs() < 0.03, "the average of the bit is (0.3 / 1 + 1) / 2: {density}");
    let singular = Refusal::of(model.run(Faulty::operating_point_of("Top")), "mixed~ac0aefe3");
    assert_eq!(singular.len(), 1, "{singular:?}");
    assert_eq!(singular[0].0, "E0503");
    assert!(singular[0].1.contains("node of Top.m.x"), "a Dc solve is singular and names x: {}", singular[0].1);
}

#[test]
fn the_sar_adc_runs_with_its_comparator_and_its_field_access() {
    // mixed#19 (run): `SarAdc` and its `analog for SarAdc { i(dac.core) +> ... }` on a public node of its
    // DAC (`analog-structure`, L36) with the chapter's own `Comparator` (mixed#10: its `q <- up` reads an
    // event as a `bool`, §13 rule 2, unknown-semantics-events), the pieces the chapter does not show
    // written by the test (a source, a sample-hold, `Dac8`, `SarLogic`)
    let chapter = Chapter::read();
    let pieces = "module Vdc(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vdc { v(p) +> dc; }\nmodule SampleHold(vin: Electrical, vout: Electrical, in clk: Bit) { signal held: Bit<f64> = 0.0; }\ndigital for SampleHold { on clk.rise() { held <- v(vin); } }\nanalog for SampleHold { v(vout) +> held; }\nmodule Dac8(in code: Bit<u8>, vout: Electrical) { pub signal core: Electrical; }\nanalog for Dac8 { v(core) +> 0.5; v(vout) +> v(core); }\nmodule SarLogic(in clk: Bit, in start: Bit, in cmp: Bit, out code: Bit<u8> = 0, out done: Bit = false) {}\n";
    let after = "module Top(in clk: Bit = false, in start: Bit = false) { signal vin: Electrical; signal code: Bit<u8>; signal done: Bit; let s = Vdc(vin) { dc: 0.3 }; let a = SarAdc(vin, clk, start, code, done); }\n";
    let before = format!("{}\n{pieces}", chapter.text("mixed#10"));
    chapter.wrapped("sar.msl", &before, "mixed#19", after).run(Commands::transient("Top", 1e-6, None)).unwrap_or_else(|failure| panic!("the SAR ADC runs: {failure}"));
}

#[test]
fn e0250_a_node_cannot_go_to_a_bit_port() {
    // mixed~42ab6e1d: "E0250 EdgeCounter(vin, count) with vin: Electrical": put an A2D in between
    let source = "module EdgeCounter(in pulse: Bit, out count: Bit<u16> = 0) {}\nmodule Top() { signal vin: Electrical; signal count: Bit<u16>; let c = EdgeCounter(vin, count); }\n";
    let faulty = Faulty::elaborating("mixed~42ab6e1d", source, "Top");
    assert_eq!(faulty.first("E0250").message, "a node is connected to a port of a discrete nature (§6.1)");
}

#[test]
fn e0430_a_comparison_is_a_bool_and_the_crossing_is_the_event() {
    // mixed~54ec481d: "E0430 on v(vin) > 0.1 { ... }": the event is the crossing, `on above(over)` of a signal that holds `v(vin) - 0.1`;
    // mixed~fa428686 "For 'when the voltage reaches...' use above": the fix runs and fires at the start,
    // where the voltage is already above
    let faulty = Faulty::elaborating("mixed~54ec481d", "module Top() { signal vin: Electrical; }\ndigital for Top { on v(vin) > 0.1 { } }\n", "Top");
    assert_eq!(faulty.first("E0430").message, "the head of `on` has type `bool`: it must be an `Event`; a `bool` alone is not an event (§12.1.10)");
    let fixed = format!("{SOURCE}module Top() {{ signal over: Tracked; signal vin: Electrical; let s = Vdc(vin) {{ dc: 0.5 }}; }}\nanalog for Top {{ potential(over) +> v(vin) - 0.1; }}\ndigital for Top {{ on above(over) {{ emit(\"t\", t: now()); }} }}\n");
    let ran = Model::written("above.msl", &fixed).run(Commands::transient("Top", 3e-5, None)).unwrap_or_else(|failure| panic!("`above` is an event: {failure}"));
    assert_eq!(ran.stream("t").len(), 1, "one crossing, at time 0");
}

#[test]
fn e0336_a_definition_cannot_read_a_probe() {
    // mixed~4bcf1b1d: "E0336 hit = v(vin) > 0.1; in a module body": a definition is digital
    let faulty = Faulty::elaborating("mixed~4bcf1b1d", "module Top() { signal vin: Electrical; signal hit: Bit; hit = v(vin) > 0.1; }\n", "Top");
    // re-pinned with T218: the judge of row 12 of T1 says it, naming the position and the read
    assert!(faulty.first("E0336").message.starts_with("a definition admits at most `discrete`") && faulty.first("E0336").message.contains("it reads `potential` through `v`"), "{}", faulty.first("E0336").message);
}

#[test]
fn e0316_an_in_port_takes_a_digital_expression_only() {
    // mixed~4bc81b1d: "E0316 EdgeCounter(v(vin) > 0.1, count)": the same mistake through a port
    let source = "module EdgeCounter(in pulse: Bit, out count: Bit<u16> = 0) {}\nmodule Top() { signal vin: Electrical; signal count: Bit<u16>; let c = EdgeCounter(v(vin) > 0.1, count); }\n";
    let faulty = Faulty::elaborating("mixed~4bc81b1d", source, "Top");
    // re-pinned with T218: the judge of row 13 of T1 says it, naming the position and the read
    assert!(faulty.first("E0316").message.starts_with("an argument of an `in` port admits at most `discrete`") && faulty.first("E0316").message.contains("it reads `potential` through `v`"), "{}", faulty.first("E0316").message);
}

#[test]
fn a_bit_control_in_a_division_is_read_as_its_value() {
    // mixed~39a9371d (the former E0150 row, `i(a, b) +> v(a, b) / if ctl { ron } else { roff };`): the read needs
    // no gate (part I section 3.3.6). From 1 V through the switch into 1 MOhm, `a` sits at 1 MOhm / (1 MOhm + ron)
    // with the control high and at half of 1 V with it low
    let top = |ctl: &str| format!("module Sw(a: Electrical, b: Electrical, in ctl: Bit) {{ ron: f64 = 50m; roff: f64 = 1M; }}\nanalog for Sw {{ i(a, b) +> v(a, b) / if ctl {{ ron }} else {{ roff }}; }}\nmodule Src(p: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Src {{ v(p) +> dc; }}\nmodule Load(p: Electrical) {{ r: f64 = 1M; }}\nanalog for Load {{ i(p, gnd) +> v(p, gnd) / r; }}\nmodule Top() {{ signal s: Electrical; signal a: Electrical; signal c: Bit = {ctl}; let v1 = Src(s); let sw = Sw(s, a, c); let l = Load(a); }}\n");
    for (ctl, volts) in [("true", 1e6 / (1e6 + 50e-3)), ("false", 0.5)] {
        let ran = Model::written("m.msl", &top(ctl)).run(Faulty::operating_point_of("Top")).unwrap_or_else(|failure| panic!("{failure}"));
        assert!((ran.signal("Top.a") - volts).abs() < 1e-6, "control {ctl}: v(a) = {:e}, wanted {volts}", ran.signal("Top.a"));
    }
}

#[test]
fn e0188_at_takes_a_discrete_time() {
    // mixed~39ba3d1d: "E0188 on at(v(vin)) { ... }": at takes a time computed from digital values
    let faulty = Faulty::elaborating("mixed~39ba3d1d", "module Top() { signal vin: Electrical; }\ndigital for Top { on at(v(vin)) { } }\n", "Top");
    // re-pinned: `t` of `at` is a staged parameter like any other (row 5 of T1), so the judge names the parameter
    assert!(faulty.first("E0188").message.starts_with("the argument of the parameter `t` admits at most `discrete`") && faulty.first("E0188").message.contains("it reads `potential` through `v`"), "{}", faulty.first("E0188").message);
}

#[test]
fn e0350_every_is_not_placed_in_a_fn_and_a_named_tick_runs() {
    // mixed~4bd60d1d: "E0350 on every(0.0, 10u) { ... } written inside another reaction, or every called in
    // a fn": an `every` called in a `fn` is `E0350`; mixed~6430a6c6 "Name them in the module body: let tick
    // = every(0.0, 10u);": the named tick runs, firing at 0, 10, 20 and 30 us
    let in_function = "fn f() -> f64 { let t = every(0.0, 10u); 1.0 }\nmodule Top() { signal vin: Electrical; }\nanalog for Top { v(vin) +> f(); }\n";
    let faulty = Faulty::elaborating("mixed~4bd60d1d", in_function, "Top");
    // re-pinned by T221 and T223 (rows 22 and 24 of T1): the one judge of positions says the placement, in the words of its row
    assert_eq!(faulty.first("E0350").message, "`every` is placed in the body of a `fn`, a method or a closure, which admits no instance (Appendix B.2.1, row 24)");
    let named = format!("{SOURCE}module Top() {{ signal vin: Electrical; let s = Vdc(vin); let tick = every(0.0, 10u); }}\ndigital for Top {{ on tick {{ emit(\"t\", t: now()); }} }}\n");
    let ran = Model::written("tick.msl", &named).run(Commands::transient("Top", 3e-5, None)).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(ran.stream("t").len(), 4, "at 0, 10, 20 and 30 us");
}

#[test]
fn an_every_written_inside_a_reaction_is_e0350() {
    // mixed~98e4dc1b: "on every(0.0, 10u) { ... } written inside another reaction, or every called in a fn"
    // (the code of the row is E0350): both forms are `E0350`, the first a placement in a reaction body
    let faulty = Faulty::running("mixed~98e4dc1b", "module Top() { signal vin: Electrical; }\ndigital for Top { on at(1u) { on every(0.0, 10u) { } } }\n", Commands::transient("Top", 1e-6, None));
    assert_eq!(faulty.first("E0350").message, "`every` is placed in a reaction body: it places no instance (§8.3.4)");
    assert!(faulty.given.iter().all(|reported| reported.code != "E0404"), "E0404 is not given for this form");
}

#[test]
fn e0504_the_step_after_a_jump_that_does_not_converge_names_the_carrier() {
    // mixed~5c44ed1d: "E0504 a run error at a digital edge": a node with no solution after the carrier `lvl`
    // jumps (`v^2 + v/1k + lvl = 0` has no real root at lvl = 1) fails at the smallest step, and the error
    // names the delivery of `Top.lvl`
    let source = "module Top() { signal b: Electrical; signal lvl: Bit<f64> = 0.0; }\nanalog for Top { i(b, gnd) +> v(b) * v(b) + v(b) / 1k + lvl; }\ndigital for Top { on at(1u) { lvl <- 1.0; } }\n";
    let given = Refusal::of(Model::written("jump.msl", source).run(Commands::transient("Top", 3e-6, Some(1e-6))), "mixed~5c44ed1d");
    assert_eq!(given.len(), 1, "{given:?}");
    assert_eq!(given[0].0, "E0504");
    assert!(given[0].1.contains("the step after a jump fails at the smallest step; it reads the delivery of Top.lvl"), "{}", given[0].1);
}

#[test]
fn e0180_a_logic_read_in_analog_is_a_mismatch() {
    // mixed~39ba351d (E0180): the mistakes table's "E0180 if flags { … } in analog, flags a Bit<Logic>": a `Logic` where a
    // `bool` is required is E0180. The library struct `Logic` is a type since composite-values CV-09 (it was `P0001`
    // before), so the code is raised and names both types.
    let faulty = Faulty::running("mixed~39ba351d", "module Top(in flags: Bit<Logic>) { signal a: Electrical; }\nanalog for Top { if flags { v(a) +> 1.0; } }\n", Faulty::operating_point_of("Top"));
    assert_eq!(faulty.first("E0180").message, "mismatched types: expected `bool`, found `struct `Logic<1>``");
}
