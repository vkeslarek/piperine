//! Each wait of `run_until`, where it fires, and every refusal of one.
#![cfg(unix)]

use piperine_api::{At, CrossDirection, Failure, HostValue, Instant, Project, RecordField, RequestOverrides, Session, SessionState, Stop, StopReason, TableCell, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// A counter of a 100 ns clock that writes a record at each rise, a four-state port, and a filter the host steps: 1 kOhm and
/// 1 uF.
const DESIGN: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 10M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Counter(in clk: Bit, out count: Bit<u8> = 0) {}
digital for Counter { on clk.rise() { count <- count + 1; emit(\"edge\", count: count); } }
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.0; }
analog for Vsource { v(p, n) +> dc; }
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top(in wires: Bit<Logic<4>> = logic(\"0000\"), out count: Bit<u8>) {
    f: f64 = 10M;
    signal clk: Bit;
    signal a: Electrical;
    signal r#out: Electrical;
    let osc = Osc(clk) { f: f };
    let ctr = Counter(clk, count);
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, r#out) { r: 1k };
    let c1 = Capacitor(r#out, gnd) { c: 1u };
}
";

/// A bank whose cell `n` takes `100 + n` one microstep after the `n`-th rise of a 100 ns clock, at 50, 150 and 250 ns.
const BANK: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 10M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Bank(in clk: Bit) { signal n: Bit<u8> = 1; signal cells: [Bit<u8>; 4] = [0; 4]; }
digital for Bank { on clk.rise() { n <- n + 1; if n < 4 { cells[n] <- 100 + n; } } }
module Top() { signal clk: Bit; let osc = Osc(clk); let bank = Bank(clk); }
";

/// A counter and a step that reads its count: one fused domain, the clock left out.
const FUSED: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 100M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Src(in clk: Bit, out q: Bit<u32> = 0) {}
digital for Src { on clk.rise() { q <- q + 1; } }
module Mix(in a: Bit<u32>, out y: Bit<u32>) { y = (a ^ (a >> 3)) + 7; }
module Top() {
    signal clk: Bit;
    signal n: Bit<u32>;
    signal m: Bit<u32>;
    let osc = Osc(clk);
    let src = Src(clk, n);
    let mix = Mix(n, m);
}
";

/// The sessions of this module and what the tests read of them.
struct Waits;

impl Waits {
    /// A transient of `design` to `stop`, its steps at most `max_step`.
    fn session(design: &str, stop: f64, max_step: f64, extra: RequestOverrides) -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), max_step: Some(max_step), ..extra };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// 1 us of `DESIGN`.
    fn counter() -> Session {
        Waits::session(DESIGN, 1e-6, 1e-7, RequestOverrides::default())
    }

    /// The voltage of the node `node` where `session` is suspended.
    fn real(session: &Session, node: &str) -> f64 {
        match session.read(node).unwrap_or_else(|f| panic!("{f}")) {
            TableCell::Real(value) => value,
            other => panic!("a real at `{node}`, found {other:?}"),
        }
    }

    /// Runs `session` until `wait`.
    fn until(session: &mut Session, wait: Wait) -> Stop {
        session.run_until(&[wait], None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// Asserts that `at` is microstep `microstep` of `time`, to one tick of 1 fs.
    fn assert_at(at: Instant, time: f64, microstep: u32) {
        assert!((at.time - time).abs() <= 1e-15 && at.microstep == microstep, "{at:?}, not ({time:e}, {microstep})");
    }

    /// The code and the message of the refusal of `waits`, which leaves the session ready.
    fn refusal(session: &mut Session, waits: &[Wait]) -> (&'static str, String) {
        let refused = session.run_until(waits, None, &mut Ignore);
        assert_eq!(session.state(), SessionState::Ready, "nothing ran");
        match refused {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal with a code, found {other:?}"),
        }
    }
}

#[test]
fn a_change_and_both_edges_fire_at_their_instant() {
    // HIII-06, AC 20: the clock rises at 50 ns and falls at 100 ns, each a commit with a delay, at microstep 0; `count` takes 1 by
    // a commit the rise makes, one microstep later. The initial value of `count` is a change at time 0, and no edge
    let mut session = Waits::counter();
    let first = Waits::until(&mut session, Wait::Change("count".into()));
    assert_eq!(first.at.time, 0.0, "the initial value");
    Waits::assert_at(Waits::until(&mut session, Wait::Rise("clk".into())).at, 5e-8, 0);
    Waits::assert_at(Waits::until(&mut session, Wait::Change("Top.count".into())).at, 5e-8, 1);
    let fell = Waits::until(&mut session, Wait::Fall("clk".into()));
    Waits::assert_at(fell.at, 1e-7, 0);
    assert_eq!(fell.reason, StopReason::Wait { index: 0, record: None });
}

#[test]
fn equals_fires_when_the_carrier_takes_the_value() {
    // HIII-06, AC 21: `count` takes 3 at the third rise, 250 ns; the same wait again does not fire while it holds 3, so the run
    // reaches its stop
    let mut session = Waits::counter();
    let three = || Wait::Equals("count".into(), HostValue::Integer(3));
    Waits::assert_at(Waits::until(&mut session, three()).at, 2.5e-7, 1);
    let end = Waits::until(&mut session, three());
    assert_eq!(end.reason, StopReason::StopTime);
}

#[test]
fn a_wait_on_an_element_fires_for_that_element_alone() {
    // HIII-06, AC 20 and 21: the cells 1, 2 and 3 are written at 50, 150 and 250 ns; the initial value of a cell is a change
    let mut session = Waits::session(BANK, 1e-6, 1e-7, RequestOverrides::default());
    let third = || Wait::Change("bank.cells[3]".into());
    assert_eq!(Waits::until(&mut session, third()).at.time, 0.0, "the initial value");
    Waits::assert_at(Waits::until(&mut session, Wait::Equals("bank.cells[2]".into(), HostValue::Integer(102))).at, 1.5e-7, 1);
    let first = session.run_until(&[Wait::Change("bank.cells[1]".into()), third()], None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    Waits::assert_at(first.at, 2.5e-7, 1);
    assert_eq!(first.reason, StopReason::Wait { index: 1, record: None }, "cell 1 was written before");
    assert_eq!(session.read("bank.cells[3]").unwrap_or_else(|f| panic!("{f}")), TableCell::Integer(103));
    assert_eq!(Waits::until(&mut session, third()).reason, StopReason::StopTime);
}

#[test]
fn equals_reads_a_text_as_the_pattern_of_a_four_state_carrier() {
    // §22.1.4: a text names a value of a `Logic<4>` as its pattern
    let value = HostValue::Text("10xz".into());
    let mut session = Waits::counter();
    session.drive("wires", value.clone(), At::Time(4e-7)).expect("four levels");
    Waits::assert_at(Waits::until(&mut session, Wait::Equals("wires".into(), value)).at, 4e-7, 0);
    let mut session = Waits::counter();
    assert_eq!(Waits::refusal(&mut session, &[Wait::Equals("wires".into(), HostValue::Text("10x".into()))]).0, "E0702");
}

#[test]
fn a_record_wait_gives_the_record() {
    // HIII-06, AC 22: the first `edge` is written at 50 ns by `Top.ctr` and reads the count before its commit lands
    let mut session = Waits::counter();
    let stop = Waits::until(&mut session, Wait::Record("edge".into()));
    assert!((stop.at.time - 5e-8).abs() <= 1e-15, "{stop:?}");
    let StopReason::Wait { index: 0, record: Some(record) } = stop.reason else { panic!("a record, found {:?}", stop.reason) };
    assert_eq!((record.instance.as_str(), record.stream.as_str()), ("Top.ctr", "edge"));
    assert_eq!(record.fields, [("count".to_string(), RecordField::Integer(0))]);
}

#[test]
fn a_time_wait_is_a_time_point() {
    // HIII-06, AC 23: a time no event of the design falls at
    let mut session = Waits::counter();
    let stop = Waits::until(&mut session, Wait::Time(3.217e-7));
    Waits::assert_at(stop.at, 3.217e-7, 0);
    assert_eq!(session.state(), SessionState::Suspended(stop.at));
}

#[test]
fn a_crossing_of_a_signal_with_no_unknown_is_that_of_the_node_it_follows() {
    // `same` is the potential of `out` under another name: the run that waits on it stops where the one that waits on `out` does, at
    // the same solution, bit for bit
    let design = DESIGN.replace("    let c1 =", "    signal same: Electrical;\n    let c1 =") + "analog for Top { v(same) +> v(r#out); }\n";
    let stopped = |probe: &str| {
        let extra = RequestOverrides { print: vec!["out".into(), "same".into()], params: vec![("f".to_string(), HostValue::Real(1.0))], ..RequestOverrides::default() };
        let mut session = Waits::session(&design, 2e-3, 1e-5, extra);
        session.set("v1.dc", HostValue::Real(1.0), At::Time(1e-4)).expect("a step");
        let stop = Waits::until(&mut session, Wait::Cross { probe: probe.into(), level: 0.5, direction: CrossDirection::Rising });
        let second = Waits::until(&mut session, Wait::Cross { probe: format!("v(a, {}", &probe[2..]), level: 0.25, direction: CrossDirection::Falling });
        assert_eq!(second.reason, StopReason::Wait { index: 0, record: None });
        (stop, second, Waits::real(&session, "out").to_bits())
    };
    assert_eq!(stopped("v(same)"), stopped("v(out)"));
}

#[test]
fn a_crossing_is_found_in_a_design_with_no_unknown() {
    // `ramp` follows the time and passes 0.5 V at 0.5 us; `level` follows a carrier alone and jumps past 1.5 V at 0.4 us
    const EXPLICIT: &str = "\
module Top() { signal ramp: Electrical; signal level: Electrical; signal n: Bit<u8> = 1; }
analog for Top { v(ramp) +> 1M * now(); v(level) +> n as f64; }
digital for Top { on at(0.4u) { n <- 2; } }
";
    let printing = |entries: &[&str]| RequestOverrides { print: entries.iter().map(|entry| entry.to_string()).collect(), ..RequestOverrides::default() };
    let crossing = |probe: &str, level: f64| Wait::Cross { probe: probe.into(), level, direction: CrossDirection::Rising };
    // whatever the run prints, the signal waited on, another or none
    for print in [&["ramp"][..], &["level"], &["n"], &[]] {
        let mut session = Waits::session(EXPLICIT, 1e-6, 1e-7, printing(print));
        let stop = Waits::until(&mut session, crossing("v(ramp)", 0.5));
        assert_eq!(stop.reason, StopReason::Wait { index: 0, record: None }, "printing {print:?}");
        assert!(stop.at.time > 5e-7 && stop.at.time <= 5e-7 + 1e-9, "printing {print:?}: {:e} s", stop.at.time);
    }
    // the step after the jump does not locate the crossing (§17.3 rule 7): it is told at the end of that step, as for a node a solve finds
    let solved = EXPLICIT.replace("v(level) +> n as f64;", "i(level) +> v(level) - n as f64;");
    let stopped = |design: &str| {
        let mut session = Waits::session(design, 1e-6, 1e-7, printing(&["level"]));
        Waits::until(&mut session, crossing("v(level)", 1.5))
    };
    let stop = stopped(EXPLICIT);
    assert!(stop.reason == StopReason::Wait { index: 0, record: None } && stop.at.time > 4e-7 && stop.at.time < 5e-7, "{stop:?}");
    assert_eq!(stop, stopped(&solved));
}

#[test]
fn a_crossing_is_located_at_ln_two() {
    // HIII-06, AC 24: the source steps from 0 to 1 V at 100 us, so `out` crosses 0.5 V 1 ms * ln 2 later, where it rises at
    // 500 V/s. The wait is late by at most `ttol` and one tick, and the solution itself is within `TRAN_VOLTAGE`, which that
    // slope turns into a time. The run's own solution at the stop tells `ttol` from that error: it is past the level by no more
    // than its slope times `ttol` and one tick. A crossing within `vntol` of the level is accepted whatever its time, so `vntol`
    // is made far smaller than that. The clock is slowed to leave the steps to the filter
    let (step, ttol, tick) = (1e-4, 1e-9, 1e-15);
    let extra = RequestOverrides { ttol: Some(ttol), vntol: Some(1e-12), params: vec![("f".to_string(), HostValue::Real(1.0))], ..RequestOverrides::default() };
    let mut session = Waits::session(DESIGN, 2e-3, 1e-5, extra);
    session.set("v1.dc", HostValue::Real(1.0), At::Time(step)).expect("a step");
    let wait = Wait::Cross { probe: "v(out)".into(), level: 0.5, direction: CrossDirection::Rising };
    let stop = Waits::until(&mut session, wait);
    assert_eq!(stop.reason, StopReason::Wait { index: 0, record: None });
    let wanted = step + 1e-3 * std::f64::consts::LN_2;
    let solution = (ToleranceContract::TRAN_VOLTAGE.reltol() * 0.5 + ToleranceContract::TRAN_VOLTAGE.abstol()) / 500.0;
    assert!((stop.at.time - wanted).abs() <= ttol + tick + solution, "{:e} s, not {wanted:e} s", stop.at.time);
    let past = Waits::real(&session, "out") - 0.5;
    assert!(past > 0.0 && past <= 500.0 * (ttol + tick), "{past:e} V past the level");
    // between two nodes, the other way: the resistor's own potential falls through 0.25 V, 1 ms * ln 4 after the step
    let across = Wait::Cross { probe: "v(a, out)".into(), level: 0.25, direction: CrossDirection::Falling };
    let stop = Waits::until(&mut session, across);
    let wanted = step + 1e-3 * 4.0_f64.ln();
    let solution = (ToleranceContract::TRAN_VOLTAGE.reltol() * 0.75 + ToleranceContract::TRAN_VOLTAGE.abstol()) / 250.0;
    assert!((stop.at.time - wanted).abs() <= ttol + tick + solution, "{:e} s, not {wanted:e} s", stop.at.time);
    let past = 0.25 - (Waits::real(&session, "a") - Waits::real(&session, "out"));
    assert!(past > 0.0 && past <= 250.0 * (ttol + tick), "{past:e} V past the level");
}

#[test]
fn an_unknown_path_is_e0801() {
    // HIII-06, AC 25: the refusal names the path and the place of the wait among the ones given
    let mut session = Waits::counter();
    let unknown = [
        (Wait::Change("nothing".into()), "`nothing`"),
        (Wait::Equals("ctr.nothing".into(), HostValue::Integer(1)), "`ctr.nothing`"),
        (Wait::Record("nowhere".into()), "`nowhere`"),
        (Wait::Cross { probe: "v(nothing)".into(), level: 0.5, direction: CrossDirection::Either }, "`nothing`"),
        (Wait::Cross { probe: "out".into(), level: 0.5, direction: CrossDirection::Either }, "`out`"),
    ];
    for (wait, named) in unknown {
        let (code, message) = Waits::refusal(&mut session, &[Wait::Time(1e-7), wait.clone()]);
        assert_eq!(code, "E0801", "{wait:?}");
        assert!(message.contains("wait 1") && message.contains(named), "{message}");
    }
}

#[test]
fn a_wait_that_does_not_fit_is_e0802() {
    // HIII-06, AC 26: an edge of a number, a value of another type, a level that is no number
    let mut session = Waits::counter();
    let unfit = [
        (Wait::Rise("count".into()), "`count`"),
        (Wait::Fall("count".into()), "`count`"),
        (Wait::Equals("count".into(), HostValue::Bool(true)), "`count`"),
        (Wait::Equals("count".into(), HostValue::Integer(256)), "`count`"),
        (Wait::Equals("clk".into(), HostValue::Integer(1)), "`clk`"),
        (Wait::Cross { probe: "v(out)".into(), level: f64::NAN, direction: CrossDirection::Rising }, "`v(out)`"),
        (Wait::Cross { probe: "v(gnd)".into(), level: 0.5, direction: CrossDirection::Rising }, "`v(gnd)`"),
    ];
    for (wait, named) in unfit {
        let (code, message) = Waits::refusal(&mut session, std::slice::from_ref(&wait));
        assert_eq!(code, "E0802", "{wait:?}");
        assert!(message.contains("wait 0") && message.contains(named), "{message}");
    }
    // the session is as it was
    Waits::assert_at(Waits::until(&mut session, Wait::Rise("clk".into())).at, 5e-8, 0);
}

#[test]
fn a_carrier_wait_in_a_fused_run_is_p0014() {
    // HIII-20, AC 67: `run` starts fused; continued, it still holds its unit, so a wait on a carrier and a force of one are
    // refused, and a wait on a time is not
    let mut session = Waits::session(FUSED, 1e-7, 1e-8, RequestOverrides::default());
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert!(session.outcome().fusion.decision.is_fused(), "{}", session.outcome().fusion.text());
    session.continue_to(2e-7).unwrap_or_else(|f| panic!("{f}"));
    let refusals = [
        session.run_until(&[Wait::Change("n".into())], None, &mut Ignore).map(|_| ()),
        session.force("n", HostValue::Integer(0), At::Now),
    ];
    for refused in refusals {
        match refused {
            Err(Failure::Host { code: "P0014", message }) => assert!(message.contains("fusion"), "{message}"),
            other => panic!("P0014, found {other:?}"),
        }
    }
    Waits::assert_at(Waits::until(&mut session, Wait::Time(1.5e-7)).at, 1.5e-7, 0);
}

/// 2 V, plus 1 V of stimulus, over 1 kOhm and 3 kOhm.
const DIVIDER: &str = "\
module Vsource(p: Electrical, n: Electrical) {}
analog for Vsource { v(p, n) +> 2.0 + ac_stim(1.0, 0.0); }
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Top() {
    signal high: Electrical;
    signal low: Electrical;
    let v1 = Vsource(high, gnd);
    let r1 = Resistor(high, low) { r: 1k };
    let r2 = Resistor(low, gnd) { r: 3k };
}
";

#[test]
fn a_print_reads_a_potential_and_a_difference_of_two_in_every_analysis() {
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("divider.msl");
    std::fs::write(&file, DIVIDER).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let print = ["v(high)", "low", "v(high, low)", "v(gnd, low)", "gnd", "v(gnd)", "v(gnd, gnd)"].map(str::to_string).to_vec();
    let run = |overrides: RequestOverrides| {
        let overrides = RequestOverrides { top: Some("Top".into()), print: print.clone(), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        session.table().clone()
    };
    let real = |cell: &TableCell| match cell {
        TableCell::Real(value) => *value,
        other => panic!("a real, found {other:?}"),
    };
    // a column of `v(<node>)` is the node's path, a difference the potential written with both
    let labels = ["Top.high", "Top.low", "v(Top.high,Top.low)", "v(gnd,Top.low)", "gnd", "gnd", "v(gnd,gnd)"].map(str::to_string);
    let analyses = [
        RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() },
        RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), max_step: Some(1e-7), ..RequestOverrides::default() },
        RequestOverrides { analysis: Some("dc".into()), sweep: Some("r2.r".into()), from: Some(1e3), to: Some(3e3), step: Some(1e3), ..RequestOverrides::default() },
    ];
    for overrides in analyses {
        let table = run(overrides);
        if table.columns == ["signal", "value"] {
            let rows: Vec<_> = table.rows.iter().collect();
            let value: Vec<f64> = rows.iter().map(|row| real(&row[1])).collect();
            assert_eq!((value[2], value[3]), (value[0] - value[1], 0.0 - value[1]), "{table:?}");
            assert!(value[2] > 0.0, "{table:?}");
            assert_eq!(value[4..], [0.0; 3], "{table:?}");
        } else {
            assert_eq!(table.columns[1..], labels, "{table:?}");
            for row in table.rows.iter() {
                let [high, low, between, against] = [1, 2, 3, 4].map(|at| real(&row[at]));
                assert_eq!((between, against), (high - low, 0.0 - low), "{table:?}");
                assert!(between > 0.0, "{table:?}");
                assert_eq!([5, 6, 7].map(|at| real(&row[at])), [0.0; 3], "{table:?}");
            }
        }
    }
    // in `ac` the difference is the complex one: a quarter of the stimulus over `r1`, and three quarters against ground
    let ac = run(RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e4), per_decade: Some(1), ..RequestOverrides::default() });
    for row in ac.rows.iter() {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("divider", "v(high,low)", Coordinate::Frequency(real(&row[0]))), 0.25, real(&row[5]));
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("divider", "v(gnd,low)", Coordinate::Frequency(real(&row[0]))), 0.75, real(&row[7]));
        assert_eq!([9, 11, 13].map(|at| real(&row[at])), [0.0; 3], "{ac:?}");
    }
    // d v(high,low) / d r2 = d v(high) - d v(low): the source holds `high`
    let sens = run(RequestOverrides { analysis: Some("sens".into()), with_respect_to: vec!["r2.r".into()], ..RequestOverrides::default() });
    let [high, low, between, against] = [1, 2, 3, 4].map(|at| real(&sens.rows.iter().next().expect("a row")[at]));
    assert_eq!((between, against), (high - low, 0.0 - low), "{sens:?}");
    assert!(low > 0.0, "{sens:?}");
    assert_eq!([5, 6, 7].map(|at| real(&sens.rows.iter().next().expect("a row")[at])), [0.0; 3], "{sens:?}");
}
