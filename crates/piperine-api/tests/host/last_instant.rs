//! An analysis at a transient's last instant: `op`, `dc`, `ac` and `noise` from the state the transient reached,
//! their tables, what they leave untouched and what is refused. Expected values are closed forms of the designs below.

use piperine_api::{At, Failure, HostValue, Project, RequestAnalysis, RequestGrid, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// The temperature and the Boltzmann constant the noisy resistor of the designs writes into its density.
const THERMAL_DENSITY: f64 = 4.0 * 1.380649e-23 * 300.15;

/// A conductance whose current `v³ - v` mA is zero at -1, 0 and 1 V, a current into a node, a noisy resistor, a source with a unit `ac` stimulus, a ramp with one, a diode, a capacitor, a source that steps to 1 V
/// after the operating point, a conductance that depends on `is_static()`, a source scaled by a flag and a clock that raises that flag at 0.5 us.
const PARTS: &str = "pub module Cubic(p: Electrical, n: Electrical) {}\n\
analog for Cubic { i(p, n) +> 0.001 * (v(p, n) * v(p, n) * v(p, n) - v(p, n)); }\n\
pub module Kick(p: Electrical, n: Electrical) { level: f64 = 0.0; }\n\
analog for Kick { i(p, n) +> -level; }\n\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r + white_noise(4.0 * 1.380649e-23 * 300.15 / r, \"thermal\"); }\n\
pub module Source(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Source { v(p, n) +> dc + ac_stim(1.0); }\n\
pub module Ramp(p: Electrical, n: Electrical) { slope: f64 = 1000000.0; }\n\
analog for Ramp { v(p, n) +> slope * now() + ac_stim(1.0); }\n\
pub module Diode(p: Electrical, n: Electrical) {}\n\
analog for Diode { i(p, n) +> 1e-14 * ((v(p, n) / 0.025852).exp() - 1.0); }\n\
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\n\
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
pub module Step(p: Electrical, n: Electrical) {}\n\
analog for Step { v(p, n) +> (if is_static() { 0.0 } else { 1.0 }) + ac_stim(1.0); }\n\
pub module Choosy(p: Electrical, n: Electrical) {}\n\
analog for Choosy { i(p, n) +> v(p, n) / (if is_static() { 1000.0 } else { 3000.0 }); }\n\
pub module Scaled(p: Electrical, n: Electrical, in hi: Bit) { level: f64 = 1.0; }\n\
analog for Scaled { v(p, n) +> if hi { 2.0 * level } else { level }; }\n\
module Arm(out armed: Bit = false) {}\n\
digital for Arm { on armed.changed() { if !armed { armed <- true after 500n; } } }\n";

/// The designs, each a top over `PARTS`.
struct LastInstantBench;

impl LastInstantBench {
    /// A divider of 1 kOhm over a conductance that reads 1/1000 when static and 1/3000 when not.
    const CONDITIONAL: &'static str = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Source(a, gnd) { dc: 1.0 };\n let r1 = Resistor(a, mid) { r: 1k };\n let m = Choosy(mid, gnd);\n}\n";

    /// The divider of `CONDITIONAL` with a conductance that asks `is_operating_point()` in place of `is_static()`.
    const OPERATING: &'static str = "module Pointed(p: Electrical, n: Electrical) {}\nanalog for Pointed { i(p, n) +> v(p, n) / (if is_operating_point() { 1000.0 } else { 3000.0 }); }\n\
        module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Source(a, gnd) { dc: 1.0 };\n let r1 = Resistor(a, mid) { r: 1k };\n let m = Pointed(mid, gnd);\n}\n";

    /// A HiSIM2 transistor whose gate a ramp takes to 1 V at 1 us, multiplied so that its charges are far above the floor of
    /// the contract they are held to.
    const TRANSISTOR: &'static str = "use std::spice::hisim::Hisim2;\nmodule Top() {\n signal d: Electrical;\n signal g: Electrical;\n let vd = Source(d, gnd) { dc: 1.0 };\n let vg = Ramp(g, gnd);\n \
        let m1 = Hisim2(d, g, gnd, gnd) { l: 1e-7, w: 1e-5, m: Some(1000000.0) };\n}\n";

    /// A divider of two noisy resistors, 1 kOhm over 3 kOhm: 750 Ohm seen at `mid`.
    const DIVIDER: &'static str = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Source(a, gnd) { dc: 1.0 };\n let r1 = Resistor(a, mid) { r: 1k };\n let r2 = Resistor(mid, gnd) { r: 3k };\n}\n";

    /// A diode behind 1 kOhm, fed by a ramp that reaches 1 V at 1 us.
    const DIODE: &'static str = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Ramp(a, gnd);\n let r1 = Resistor(a, mid) { r: 1k };\n let d = Diode(mid, gnd);\n}\n";

    /// A current from ground to ground, so a design with no analog unknown: 1 uA per microsecond of the run and as much of small signal,
    /// three times it once the clock raised `armed`, at 0.5 us.
    const GROUNDED: &'static str = "module Loop(p: Electrical, n: Electrical, in hi: Bit) {}\n\
        analog for Loop { let level = now() * if hi { 3.0 } else { 1.0 }; i(p, n) +> level + ac_stim(level); }\n\
        module Top() {\n signal armed: Bit;\n let clock = Arm(armed);\n let s = Loop(gnd, gnd, armed);\n}\n";

    /// A source whose value doubles once the clock raised `armed`, at 0.5 us, over 1 kOhm.
    const ARMED: &'static str = "module Top() {\n signal mid: Electrical;\n signal armed: Bit;\n let clock = Arm(armed);\n let s = Scaled(mid, gnd, armed);\n let r1 = Resistor(mid, gnd) { r: 1k };\n}\n";

    /// A node with the three equilibria -1, 0 and 1 V, on 1 nF, and a current the host sets.
    const LATCH: &'static str = "module Top() {\n signal mid: Electrical;\n let k1 = Kick(mid, gnd);\n let g1 = Cubic(mid, gnd);\n let c1 = Capacitor(mid, gnd);\n}\n";

    /// An RC low-pass, 1 kOhm and 1 nF, charging from 0 toward 1 V.
    const RC: &'static str = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Step(a, gnd);\n let r1 = Resistor(a, mid) { r: 1k };\n let c1 = Capacitor(mid, gnd);\n}\n";

    /// A mixed design: a source over 1 kOhm, beside a flag the clock raises at 0.5 us.
    const MIXED: &'static str = "module Top() {\n signal mid: Electrical;\n signal armed: Bit;\n let clock = Arm(armed);\n let v1 = Source(mid, gnd) { dc: 1.0 };\n let r1 = Resistor(mid, gnd) { r: 1k };\n}\n";

    /// A source over 1 kOhm and a guard that records the voltage at each settled point and ends the run past 2.5 V.
    const GUARDED: &'static str = "module Guard(a: Electrical) {}\ndigital for Guard { on settle() { emit(\"seen\", v: v(a)); if v(a) > 2.5 { finish(); } } }\n\
        module Top() {\n signal mid: Electrical;\n let v1 = Source(mid, gnd) { dc: 1.0 };\n let r1 = Resistor(mid, gnd) { r: 1k };\n let guard = Guard(mid);\n}\n";

    /// A session over `top` with the request of `analysis`.
    fn open(top: &str, analysis: &str, extra: RequestOverrides) -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, format!("{PARTS}{top}")).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), ..extra };
        let overrides = if overrides.print.is_empty() { RequestOverrides { print: vec!["mid".into()], ..overrides } } else { overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// A transient of `top` to 1 us, run to its stop, with its table.
    fn finished(top: &str) -> (Session, Table) {
        LastInstantBench::finished_printing(top, &["mid"])
    }

    /// [`LastInstantBench::finished`] with the run's `print`.
    fn finished_printing(top: &str, print: &[&str]) -> (Session, Table) {
        let print = print.iter().map(|entry| entry.to_string()).collect();
        let mut session = LastInstantBench::open(top, "transient", RequestOverrides { stop: Some(1e-6), max_step: Some(1e-8), print, ..RequestOverrides::default() });
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        (session, table)
    }
}

/// What the tests read of a table and of a refusal.
struct LastInstantOutput;

impl LastInstantOutput {
    /// The analysis at the instant of `session`.
    fn here(session: &mut Session, analysis: RequestAnalysis) -> Table {
        session.analyze_here(analysis, &[], &mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The `ac` request at 1 kHz alone.
    fn ac() -> RequestAnalysis {
        RequestAnalysis::Ac { from: 1e3, to: 1e3, grid: RequestGrid::Points(1) }
    }

    /// The `noise` request of `mid` at 1 kHz alone.
    fn noise() -> RequestAnalysis {
        RequestAnalysis::Noise { output: "mid".into(), input: None, from: 1e3, to: 1e3, grid: RequestGrid::Points(1) }
    }

    /// The real in row `row`, column `column`.
    fn real(table: &Table, row: usize, column: usize) -> f64 {
        match table.rows[row][column] {
            TableCell::Real(value) => value,
            ref other => panic!("a real, found {other:?}"),
        }
    }

    /// The code of a refusal and its text.
    fn refusal(result: Result<Table, Failure>) -> (&'static str, String) {
        match result {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal with a code, found {other:?}"),
        }
    }
}

#[test]
fn a_dc_sweep_starts_from_the_instant() {
    // HIII-12 AC 49: `armed` is true at the last instant, so the swept level is doubled; a `dc` run alone starts before the
    // clock and is not
    let (mut session, transient) = LastInstantBench::finished(LastInstantBench::ARMED);
    let sweep = RequestAnalysis::Dc { sweep: "s.level".into(), from: 1.0, to: 3.0, step: 1.0 };
    let table = LastInstantOutput::here(&mut session, sweep);
    let mut alone = LastInstantBench::open(LastInstantBench::ARMED, "dc", RequestOverrides { sweep: Some("s.level".into()), from: Some(1.0), to: Some(3.0), step: Some(1.0), ..RequestOverrides::default() });
    let alone = alone.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, alone.columns);
    for (row, level) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        let point = Point::new("armed", "v(mid)", Coordinate::Sweep(level));
        ToleranceContract::DC_VOLTAGE.assert(&point, 2.0 * level, LastInstantOutput::real(&table, row, 1));
        ToleranceContract::DC_VOLTAGE.assert(&point, level, LastInstantOutput::real(&alone, row, 1));
    }
    assert_eq!(format!("{:?}", session.table()), format!("{transient:?}"), "the transient's table is untouched");
}

#[test]
fn ac_linearizes_a_ramped_diode() {
    // HIII-12 AC 50: the diode's conductance at the bias the ramp reached, 1 V through 1 kOhm, solved here by bisection
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::DIODE);
    let table = LastInstantOutput::here(&mut session, LastInstantOutput::ac());
    let current = |vd: f64| 1e-14 * ((vd / 0.025852).exp() - 1.0);
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..100 {
        let middle = 0.5 * (low + high);
        if middle + 1e3 * current(middle) > 1.0 { high = middle } else { low = middle }
    }
    let conductance = (current(low) + 1e-14) / 0.025852;
    assert_eq!(table.columns, ["freq", "mag(Top.mid)", "phase(Top.mid)"]);
    ToleranceContract::AC_MAGNITUDE.assert(&Point::new("diode", "mag(mid)", Coordinate::Frequency(1e3)), 1.0 / (1.0 + 1e3 * conductance), LastInstantOutput::real(&table, 0, 1));
}

#[test]
fn ac_after_a_run_with_no_unknown_reads_the_state_of_the_stop() {
    // Part V §16.4 rule 2: such a run takes no analog step, and `ac` at its last instant still reads the time and the carrier of the stop,
    // 3 * 1 us; the state of the start gives 0
    let (mut session, transient) = LastInstantBench::finished_printing(LastInstantBench::GROUNDED, &["armed"]);
    let ends = [transient.rows.first(), transient.rows.last()].map(|row| row.expect("a row").to_vec());
    assert_eq!(ends, [[TableCell::Real(0.0), TableCell::Bool(false)], [TableCell::Real(1e-6), TableCell::Bool(true)]]);
    let table = session.analyze_here(LastInstantOutput::ac(), &["i(s)".to_string()], &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["freq", "mag(i(Top.s))", "phase(i(Top.s))"]);
    let point = Point::new("loop", "mag(i(s))", Coordinate::Frequency(1e3));
    ToleranceContract::AC_MAGNITUDE.assert(&point, 3e-6, LastInstantOutput::real(&table, 0, 1));
}

#[test]
fn no_analysis_there_is_static() {
    // HIII-12 AC 51: 3/4 is the divider with the conductance a model reads when `is_static()` is false; 1/2 the static one
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::CONDITIONAL);
    let at = |quantity| Point::new("choosy", quantity, Coordinate::OperatingPoint);
    let op = LastInstantOutput::here(&mut session, RequestAnalysis::Op);
    assert_eq!(op.columns, ["signal", "value"]);
    ToleranceContract::DC_VOLTAGE.assert(&at("op"), 0.75, LastInstantOutput::real(&op, 0, 1));
    let dc = LastInstantOutput::here(&mut session, RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 1.0, to: 1.0, step: 1.0 });
    ToleranceContract::DC_VOLTAGE.assert(&at("dc"), 0.75, LastInstantOutput::real(&dc, 0, 1));
    let ac = LastInstantOutput::here(&mut session, LastInstantOutput::ac());
    ToleranceContract::AC_MAGNITUDE.assert(&at("ac"), 0.75, LastInstantOutput::real(&ac, 0, 1));
    let noise = LastInstantOutput::here(&mut session, LastInstantOutput::noise());
    ToleranceContract::NOISE_CLOSED_FORM.assert(&at("noise"), (THERMAL_DENSITY / 1e3).sqrt() * 750.0, LastInstantOutput::real(&noise, 0, 1));
}

#[test]
fn no_analysis_there_is_an_operating_point() {
    // §11.1.1, §16.4 rule 2: `is_operating_point()` is true only where `is_static()` is, so the divider is 3/4 in each analysis
    // there and 1/2 in an `op` alone
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::OPERATING);
    let at = |quantity| Point::new("pointed", quantity, Coordinate::OperatingPoint);
    let dc = RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 1.0, to: 1.0, step: 1.0 };
    for (name, contract, analysis) in [("op", ToleranceContract::DC_VOLTAGE, RequestAnalysis::Op), ("dc", ToleranceContract::DC_VOLTAGE, dc), ("ac", ToleranceContract::AC_MAGNITUDE, LastInstantOutput::ac())] {
        contract.assert(&at(name), 0.75, LastInstantOutput::real(&LastInstantOutput::here(&mut session, analysis), 0, 1));
    }
    let alone = LastInstantBench::open(LastInstantBench::OPERATING, "op", RequestOverrides::default()).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::DC_VOLTAGE.assert(&at("op alone"), 0.5, LastInstantOutput::real(&alone, 0, 1));
}

#[test]
fn an_operating_point_there_reports_the_charges_of_the_transient() {
    // HiSIM2 reports its charges in a step of a transient and not at a point of a sweep: an `op` at the last instant, whose
    // nodes the sources hold at the voltages of the last step, reports the current and the charges of that step
    let entries = ["Top.m1.analog.ids", "Top.m1.analog.qg", "Top.m1.analog.qd", "Top.m1.analog.qb"];
    let (mut session, transient) = LastInstantBench::finished_printing(LastInstantBench::TRANSISTOR, &entries);
    let op = LastInstantOutput::here(&mut session, RequestAnalysis::Op);
    let last = transient.rows.len() - 1;
    for (row, entry) in entries.into_iter().enumerate() {
        let step = LastInstantOutput::real(&transient, last, row + 1);
        assert!(step.abs() > 100.0 * ToleranceContract::DC_CURRENT.abstol(), "{entry} is {step:e} in the last step");
        ToleranceContract::DC_CURRENT.assert(&Point::new("hisim2", entry, Coordinate::Time(1e-6)), step, LastInstantOutput::real(&op, row, 1));
    }
}

#[test]
fn an_operating_point_there_is_of_the_time_and_from_the_solution_of_the_transient() {
    // HIII-12 AC 48. The time stays: the ramp is at slope * 1 us = 1 V, where an `op` run alone solves it at 0 V
    let print = |entry: &str| vec![entry.to_string()];
    let (mut ramp, _) = LastInstantBench::finished(LastInstantBench::DIODE);
    let op = ramp.analyze_here(RequestAnalysis::Op, &print("a"), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("ramp", "v(a)", Coordinate::Time(1e-6)), 1.0, LastInstantOutput::real(&op, 0, 1));
    let mut alone = LastInstantBench::open(LastInstantBench::DIODE, "op", RequestOverrides { print: print("a"), ..RequestOverrides::default() });
    let alone = alone.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("ramp alone", "v(a)", Coordinate::OperatingPoint), 0.0, LastInstantOutput::real(&alone, 0, 1));

    // Newton starts from the transient's solution: 1 mA from 0.1 us puts the node past 1 V, and after it, from 3 us, the node
    // falls to 1 V with a time constant of 1 nF / (2 mS) = 0.5 us, over by 20 us. An `op` run alone starts at 0 V, an equilibrium too, and stays
    let mut latch = LastInstantBench::open(LastInstantBench::LATCH, "transient", RequestOverrides { stop: Some(2e-5), max_step: Some(1e-7), ..RequestOverrides::default() });
    latch.set("k1.level", HostValue::Real(1e-3), At::Time(1e-7)).unwrap_or_else(|f| panic!("{f}"));
    latch.set("k1.level", HostValue::Real(0.0), At::Time(3e-6)).unwrap_or_else(|f| panic!("{f}"));
    latch.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let op = LastInstantOutput::here(&mut latch, RequestAnalysis::Op);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("latch", "v(mid)", Coordinate::Time(2e-5)), 1.0, LastInstantOutput::real(&op, 0, 1));
    let mut alone = LastInstantBench::open(LastInstantBench::LATCH, "op", RequestOverrides::default());
    let alone = alone.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("latch alone", "v(mid)", Coordinate::OperatingPoint), 0.0, LastInstantOutput::real(&alone, 0, 1));
}

#[test]
fn noise_of_a_divider_is_the_closed_form() {
    // HIII-12 AC 53: 4kT times 1 kOhm in parallel with 3 kOhm
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::DIVIDER);
    let table = LastInstantOutput::here(&mut session, LastInstantOutput::noise());
    assert_eq!(table.columns, ["freq", "onoise"]);
    ToleranceContract::NOISE_CLOSED_FORM.assert(&Point::new("divider", "onoise", Coordinate::Frequency(1e3)), (THERMAL_DENSITY * 750.0).sqrt(), LastInstantOutput::real(&table, 0, 1));
    assert!(session.outcome().noise.is_none(), "the transient's outcome is untouched");
}

#[test]
fn a_continuation_after_it_is_byte_equal() {
    // HIII-13 AC 54: the same run with and without analyses at its stop, a refused one among them
    let run_on = |session: &mut Session| {
        session.continue_to(2e-6).unwrap_or_else(|f| panic!("{f}"));
        format!("{:?}", session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")))
    };
    let (mut plain, _) = LastInstantBench::finished(LastInstantBench::RC);
    let (mut analyzed, _) = LastInstantBench::finished(LastInstantBench::RC);
    LastInstantOutput::here(&mut analyzed, RequestAnalysis::Op);
    LastInstantOutput::here(&mut analyzed, RequestAnalysis::Dc { sweep: "r1.r".into(), from: 2e3, to: 4e3, step: 1e3 });
    LastInstantOutput::here(&mut analyzed, LastInstantOutput::ac());
    LastInstantOutput::here(&mut analyzed, LastInstantOutput::noise());
    let refused = analyzed.analyze_here(RequestAnalysis::Dc { sweep: "r1.r".into(), from: 1e3, to: -1e3, step: -1e3 }, &[], &mut Ignore);
    assert!(refused.is_err(), "a resistance of 0 fails the `where` of `r`: {refused:?}");
    assert_eq!(run_on(&mut analyzed), run_on(&mut plain));
}

#[test]
fn another_analysis_or_state_is_refused() {
    // HIII-12 AC 55: `P0010` names the analysis, `P0012` the state
    let transient = RequestOverrides { stop: Some(1e-6), ..RequestOverrides::default() };
    let mut session = LastInstantBench::open(LastInstantBench::RC, "transient", transient);
    let (code, text) = LastInstantOutput::refusal(session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore));
    assert_eq!(code, "P0012", "{text}");
    session.run_until(&[], Some(5e-7), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let (code, text) = LastInstantOutput::refusal(session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore));
    assert!(code == "P0012" && text.contains("suspended"), "{code}: {text}");
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let tf = RequestAnalysis::Tf { input: "v1".into(), output: "mid".into() };
    let (code, text) = LastInstantOutput::refusal(session.analyze_here(tf, &[], &mut Ignore));
    assert!(code == "P0010" && text.contains("`tf`"), "{code}: {text}");
    let mut op = LastInstantBench::open(LastInstantBench::RC, "op", RequestOverrides::default());
    op.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let (code, text) = LastInstantOutput::refusal(op.analyze_here(RequestAnalysis::Op, &[], &mut Ignore));
    assert_eq!(code, "P0012", "{text}");
}

#[test]
fn an_end_of_a_sweep_that_is_not_finite_is_refused_at_the_instant() {
    // Part VIII §23.1: the ends a request refuses for a run alone are refused here too, `P0010` naming the end, and the run stays
    let (mut session, transient) = LastInstantBench::finished_printing(LastInstantBench::RC, &["mid"]);
    let swept = |from: f64, to: f64| RequestAnalysis::Dc { sweep: "r1.r".into(), from, to, step: 1e3 };
    let frequency = |from: f64, to: f64| RequestAnalysis::Ac { from, to, grid: RequestGrid::PerDecade(1) };
    let cases = [
        (swept(1e3, f64::INFINITY), "`to`"),
        (swept(f64::NAN, 1e3), "`from`"),
        (frequency(1.0, f64::INFINITY), "`to`"),
        (frequency(f64::NAN, 1e3), "`from`"),
        (frequency(0.0, 1e3), "`from`"),
        // more points than the limit of 10000000: 1e9 of a step of 1e3, and a ratio `to / from` that is infinite
        (swept(1e3, 1e12), "`step`"),
        (frequency(1e-300, 1e300), "`per_decade`"),
    ];
    for (analysis, key) in cases {
        let (code, text) = LastInstantOutput::refusal(session.analyze_here(analysis, &[], &mut Ignore));
        assert!(code == "P0010" && text.contains(key), "{key}: {code}: {text}");
    }
    assert_eq!(format!("{:?}", session.table()), format!("{transient:?}"));
}

#[test]
fn a_mixed_design_runs_each_analysis_with_the_entries_it_can_give() {
    // with no `print` of its own an analysis takes the entries of the run's `print` it can give: the discrete net `armed`
    // is in `op` and `dc`, and left out of `ac` and `noise`
    let (mut session, transient) = LastInstantBench::finished_printing(LastInstantBench::MIXED, &["mid", "armed"]);
    let op = LastInstantOutput::here(&mut session, RequestAnalysis::Op);
    assert_eq!(op.rows.len(), 2);
    assert_eq!(op.rows[1][1], TableCell::Bool(true));
    let ac = LastInstantOutput::here(&mut session, LastInstantOutput::ac());
    assert_eq!(ac.columns, ["freq", "mag(Top.mid)", "phase(Top.mid)"]);
    ToleranceContract::AC_MAGNITUDE.assert(&Point::new("mixed", "mag(mid)", Coordinate::Frequency(1e3)), 1.0, LastInstantOutput::real(&ac, 0, 1));
    assert_eq!(LastInstantOutput::here(&mut session, LastInstantOutput::noise()).columns, ["freq", "onoise"]);
    assert_eq!(format!("{:?}", session.table()), format!("{transient:?}"));
}

#[test]
fn a_print_of_its_own_is_given_or_refused_by_name() {
    // the entries of the request's own `print` are its columns, printed by the run or not; one the analysis cannot give is
    // refused as the analysis run alone refuses it
    let (mut session, _) = LastInstantBench::finished_printing(LastInstantBench::MIXED, &["armed"]);
    let print = |entries: &[&str]| entries.iter().map(|entry| entry.to_string()).collect::<Vec<_>>();
    let ac = session.analyze_here(LastInstantOutput::ac(), &print(&["mid"]), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ac.columns, ["freq", "mag(Top.mid)", "phase(Top.mid)"]);
    let (code, text) = LastInstantOutput::refusal(session.analyze_here(LastInstantOutput::ac(), &print(&["mid", "armed"]), &mut Ignore));
    assert!(code == "E0801" && text.contains("`Top.armed`"), "{code}: {text}");
    let (code, text) = LastInstantOutput::refusal(session.analyze_here(LastInstantOutput::noise(), &print(&["mid"]), &mut Ignore));
    assert!(code == "P0010" && text.contains("`mid`"), "{code}: {text}");
    let (code, text) = LastInstantOutput::refusal(session.analyze_here(RequestAnalysis::Op, &print(&["nothing"]), &mut Ignore));
    assert!(code == "E0801" && text.contains("`nothing`"), "{code}: {text}");
}

#[test]
fn an_action_due_at_the_instant_is_p0012() {
    // §23.1 W10: an analysis there is taken when no action is still due at the instant, and the refusal says what to do: the
    // action happens once the run goes on
    let actions: [(&str, fn(&mut Session) -> Result<(), Failure>); 2] = [
        ("force", |session| session.force("armed", HostValue::Bool(false), At::Now)),
        ("set", |session| session.set("v1.dc", HostValue::Real(2.0), At::Now)),
    ];
    for (name, act) in actions {
        let mut session = LastInstantBench::open(LastInstantBench::MIXED, "transient", RequestOverrides { stop: Some(1e-6), max_step: Some(1e-8), ..RequestOverrides::default() });
        session.run_until(&[], Some(5e-7), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        LastInstantOutput::here(&mut session, RequestAnalysis::Op);
        act(&mut session).unwrap_or_else(|f| panic!("{f}"));
        let state = session.state();
        for analysis in [RequestAnalysis::Op, LastInstantOutput::ac()] {
            let (code, text) = LastInstantOutput::refusal(session.analyze_here(analysis, &[], &mut Ignore));
            assert_eq!(code, "P0012", "{name}: {text}");
            assert!(text.contains("`analyze_here`") && text.contains("`continue_to`"), "{name}: {text}");
        }
        assert_eq!(session.state(), state);
        session.continue_to(2e-6).and_then(|()| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{f}"));
        LastInstantOutput::here(&mut session, RequestAnalysis::Op);
    }
}

#[test]
fn a_finish_ends_a_sweep_there_and_its_records_carry_the_point() {
    // §19 rules 1 and 5: the sweep asks for 1, 2, 3 and 4 V and the guard ends it at 3 V; each record has the point and no time
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::GUARDED);
    let sweep = RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 1.0, to: 4.0, step: 1.0 };
    let mut kept = Kept::default();
    let table = session.analyze_here(sweep, &[], &mut kept).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 3, "{table:?}");
    let stamps: Vec<_> = kept.0.iter().filter(|record| record.stream == "seen").map(|record| (record.time, record.point.as_ref().map(|point| point.value))).collect();
    assert_eq!(stamps, [(None, Some(1.0)), (None, Some(2.0)), (None, Some(3.0))]);
}

/// The designs whose operators keep a history (§16.4, the consequences of `is_static()` false), each a top over `PARTS`.
impl LastInstantBench {
    /// The integral of 1 V times 1e6 from an `ic` of 0.25: 1.25 V after 1 us, and no loop that feeds it back.
    const INTEGRAL: &'static str = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Source(a, gnd) { dc: 1.0 };\n let y = idt(1000000.0 * v(a), 0.25);\n}\nanalog for Top { v(mid) +> y; }\n";

    /// A `transition` of 1 us and an `inertial` of 10 ns, over a type with a `Default`, whose inputs follow the clock's flag, which rises at 0.5 us, and the param `level`.
    /// `mid` is the input of the `transition`; the input of the `inertial` is false from `level` 2.5 on.
    const EDGES: &'static str = "module Edges(input: Electrical, ramped: Electrical, late: Electrical, in hi: Bit) {\n level: f64 = 1.0;\n let ramp = transition(if hi { level } else { 0.0 }, 0.0, 1u, 1u);\n \
        let held = inertial::<Option<bool>>(Some(hi && level < 2.5), 10n);\n}\nanalog for Edges { v(input) +> if hi { level } else { 0.0 }; v(ramped) +> ramp; v(late) +> if held.unwrap_or(false) { 1.0 } else { 0.0 }; }\n\
        module Top() {\n signal mid: Electrical;\n signal ramped: Electrical;\n signal late: Electrical;\n signal armed: Bit;\n let clock = Arm(armed);\n let e = Edges(mid, ramped, late, armed);\n}\n";

    /// `y[n] = x[n] + y[n-1] / 2` every 300 ns, whose steady gain is 2, over a source that goes from 1 V to 2 V at 0.5 us: the samples are 2, 3 and
    /// 3.5 V at 300, 600 and 900 ns.
    const FILTER: &'static str = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n signal armed: Bit;\n let clock = Arm(armed);\n let s = Scaled(a, gnd, armed);\n \
        let z = zi_nd::<1, 1>(v(a), 300n) { num: [1.0], den: [-0.5] };\n}\nanalog for Top { v(mid) +> z; }\n";

    /// A counter of the changes of `level` that records each one a microstep after it counts.
    const HOPS: &'static str = "module Hops(in armed: Bit) { level: f64 = 1.0; signal x: Bit<f64>; signal count: Bit<u8> = 0; x = level; }\n\
        digital for Hops { on x.changed() && now() > 1n { count <- count + 1; } on count.changed() && now() > 1n { emit(\"hop\", level: x); } }\n\
        module Top() {\n signal mid: Electrical;\n signal armed: Bit;\n let clock = Arm(armed);\n let v1 = Source(mid, gnd) { dc: 1.0 };\n let r1 = Resistor(mid, gnd) { r: 1k };\n let h = Hops(armed);\n}\n";
}

#[test]
fn an_integral_with_an_initial_value_is_not_held_there() {
    // §16.4, the consequences of rule 2: `idt` with an `ic` is held at it only where `is_static()` is true, so its row there is `x = 0` and the
    // solve is singular; an `op` alone holds it at 0.25 V, and the transient is at 1.25 V before and after the refused analysis
    let (mut session, transient) = LastInstantBench::finished(LastInstantBench::INTEGRAL);
    let point = Point::new("idt", "v(mid)", Coordinate::Time(1e-6));
    ToleranceContract::TRAN_VOLTAGE.assert(&point, 1.25, LastInstantOutput::real(&transient, transient.rows.len() - 1, 1));
    match session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore) {
        Err(failure) => assert!(failure.to_string().contains("E0503"), "{failure}"),
        Ok(table) => panic!("a singular solve, found {table:?}"),
    }
    assert_eq!(format!("{:?}", session.table()), format!("{transient:?}"));
    let alone = LastInstantBench::open(LastInstantBench::INTEGRAL, "op", RequestOverrides::default()).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("idt alone", "v(mid)", Coordinate::OperatingPoint), 0.25, LastInstantOutput::real(&alone, 0, 1));
}

#[test]
fn a_transition_and_an_inertial_keep_their_value_there() {
    // §16.4, the consequences of rule 2: half of the 1 us ramp is over at 1 us, so `transition` is at 0.5 V there and `inertial` is true since 510 ns.
    // The sweep changes both inputs, which `mid` shows, and neither output follows: not at once, as in an operating point, nor by its delay
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::EDGES);
    let print = ["mid", "ramped", "late"].map(String::from);
    let sweep = RequestAnalysis::Dc { sweep: "e.level".into(), from: 1.0, to: 4.0, step: 1.0 };
    let table = session.analyze_here(sweep, &print, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 4, "{table:?}");
    for (row, level) in [1.0, 2.0, 3.0, 4.0].into_iter().enumerate() {
        let wanted = [("the input", level), ("transition", 0.5), ("inertial", 1.0)];
        for (column, (quantity, value)) in wanted.into_iter().enumerate() {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new("edges", quantity, Coordinate::Sweep(level)), value, LastInstantOutput::real(&table, row, column + 1));
        }
    }
}

#[test]
fn a_filter_gives_its_steady_gain_there_and_keeps_its_samples() {
    // §16.4, the consequences of rule 2: `zi_nd` gives `H(1) x`, 2 times 2 V, where the transient holds its last sample, 3.5 V. Its samples stay: the
    // next ones, 3.75, 3.875 and 3.9375 V at 1.2, 1.5 and 1.8 us, go on from 3.5 V; from 4 V they would all be 4 V
    let (mut session, transient) = LastInstantBench::finished(LastInstantBench::FILTER);
    let sampled = |time| Point::new("zi_nd", "v(mid)", Coordinate::Time(time));
    ToleranceContract::TRAN_VOLTAGE.assert(&sampled(1e-6), 3.5, LastInstantOutput::real(&transient, transient.rows.len() - 1, 1));
    let op = LastInstantOutput::here(&mut session, RequestAnalysis::Op);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("zi_nd there", "v(mid)", Coordinate::OperatingPoint), 4.0, LastInstantOutput::real(&op, 0, 1));
    session.continue_to(2e-6).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::TRAN_VOLTAGE.assert(&sampled(2e-6), 3.9375, LastInstantOutput::real(&table, table.rows.len() - 1, 1));
}

#[test]
fn the_microsteps_start_again_at_each_point_there() {
    // §16.4 rule 2: each point past the first changes `level`, which takes the same microsteps at each; counted on from the point before, or from
    // the transient's last instant, they would grow
    let (mut session, _) = LastInstantBench::finished(LastInstantBench::HOPS);
    let sweep = RequestAnalysis::Dc { sweep: "h.level".into(), from: 1.0, to: 4.0, step: 1.0 };
    let mut kept = Kept::default();
    session.analyze_here(sweep, &[], &mut kept).unwrap_or_else(|f| panic!("{f}"));
    let hops: Vec<_> = kept.0.iter().filter(|record| record.stream == "hop").map(|record| (record.point.as_ref().map(|point| point.value), record.microstep)).collect();
    let points: Vec<_> = hops.iter().map(|(point, _)| *point).collect();
    assert_eq!(points, [Some(2.0), Some(3.0), Some(4.0)], "{hops:?}");
    assert!(hops.iter().all(|(_, microstep)| *microstep == hops[0].1), "{hops:?}");
}

impl LastInstantBench {
    /// The guard of `GUARDED` over a ramp of 1 V per us, which it ends past 2.5 V.
    const RAMPED: &'static str = "module Guard(a: Electrical) {}\ndigital for Guard { on settle() { if v(a) > 2.5 { finish(); } } }\n\
        module Top() {\n signal mid: Electrical;\n let v1 = Ramp(mid, gnd);\n let r1 = Resistor(mid, gnd) { r: 1k };\n let guard = Guard(mid);\n}\n";

    /// A carrier that changes without end from 0.5 us on, over a source on 1 kOhm.
    const ENDLESS: &'static str = "module Toggle(in armed: Bit) { signal x: Bit = false; }\ndigital for Toggle { on armed.rise() || (x.changed() && armed) { x <- !x; } }\n\
        module Top() {\n signal mid: Electrical;\n signal armed: Bit;\n let clock = Arm(armed);\n let v1 = Source(mid, gnd) { dc: 1.0 };\n let r1 = Resistor(mid, gnd) { r: 1k };\n let toggle = Toggle(armed);\n}\n";
}

#[test]
fn an_analysis_runs_where_a_finish_ended_the_run_and_not_after_a_failure() {
    // §16.4 rule 5: the instant of a `finish` record is a last instant, whose ramp an `op` reads at that time; a run that failed has none
    let transient = || RequestOverrides { stop: Some(1e-5), max_step: Some(1e-7), ..RequestOverrides::default() };
    let mut session = LastInstantBench::open(LastInstantBench::RAMPED, "transient", transient());
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let last = table.rows.len() - 1;
    let (time, reached) = (LastInstantOutput::real(&table, last, 0), LastInstantOutput::real(&table, last, 1));
    assert!(time < 3e-6 && reached > 2.5, "the guard ended the run: {time} s, {reached} V");
    let op = LastInstantOutput::here(&mut session, RequestAnalysis::Op);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("finished", "v(mid)", Coordinate::Time(time)), reached, LastInstantOutput::real(&op, 0, 1));

    let mut failed = LastInstantBench::open(LastInstantBench::ENDLESS, "transient", transient());
    let failure = failed.run(&mut Ignore).expect_err("the instant does not go quiet").to_string();
    assert!(failure.contains("E0501"), "{failure}");
    for analysis in [RequestAnalysis::Op, LastInstantOutput::ac(), LastInstantOutput::noise()] {
        let (code, text) = LastInstantOutput::refusal(failed.analyze_here(analysis, &[], &mut Ignore));
        assert_eq!(code, "P0012", "{text}");
    }
}
