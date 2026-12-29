//! The rules of Part V that no other test names (U6), each from source: the order of the records of a microstep (§19
//! rule 8), the rounding of scheduled times to ticks (§15), `E0502` (§15), `E0506` (§16), a crossing between
//! two sweep points (§16.1 rule 2) and a rejected step that leaves no record (§15 I8). Every expected value is written
//! from the rule, never read off a run.

use piperine_api::{RequestOverrides, TableCell};

use crate::from_source::SourceOutcome;

/// Two watchers of one edge, declared in the order `b`, `a`, and a third that listens to what `b` drives.
const ORDER: &str = "\
module Watcher(in go: Bit, out echo: Bit = false) {}
digital for Watcher {
    on go.rise() { require(\"first\", true); echo <- true; }
    on go.rise() { require(\"second\", true); }
}
module Late(in go: Bit) {}
digital for Late { on go.rise() { require(\"late\", true); } }
module Clock(out go: Bit = false) {}
digital for Clock { on at(2n) { go <- true; } }
module Top() {
    signal go: Bit;
    signal echo_b: Bit;
    signal echo_a: Bit;
    let clock = Clock(go);
    let b = Watcher(go, echo_b);
    let a = Watcher(go, echo_a);
    let aa = Late(echo_b);
}
";

/// The tick of the rounding tests, 2^-30 s: every multiple and half multiple of it is exact in an `f64`.
const TICK: f64 = 9.313225746154785e-10;

/// A half-tick tie (2.5 ticks), a delay of 0.4 ticks, a ramp of one volt per tick that crosses 2.3 V, and two delays
/// whose due times lie between two ticks. `9.313225746154785e-10` is one tick and `3.7252902984619141e-10` is 0.4 ticks;
/// `2.421438694000244e-9` is 2.6 ticks and `2.2351741790771484e-9` is 2.4.
const ROUNDING: &str = "\
module Ticks(out q: Bit = false) {}
digital for Ticks {
    on at(2.3283064365386963e-9) { emit(\"tie\", t: now()); }
    on at(3.7252902984619141e-9) { q <- true after 3.7252902984619141e-10; }
    on q.rise() { emit(\"held\", t: now()); }
}
module Ramp(a: Electrical) { signal over: Tracked; }
analog for Ramp { v(a) +> now() * 1073741824.0; potential(over) +> v(a) - 2.3; }
digital for Ramp { on cross(over) { emit(\"crossed\", t: now(), level: v(a)); } }
module Due(out up: Bit = false, out down: Bit = false) {}
digital for Due {
    on at(9.313225746154785e-10) {
        up <- true after 2.421438694000244e-9;
        down <- true after 2.2351741790771484e-9;
    }
    on up.rise() { emit(\"up\", t: now()); }
    on down.rise() { emit(\"down\", t: now()); }
}
module Top() {
    signal a: Electrical;
    signal q: Bit;
    signal up: Bit;
    signal down: Bit;
    let ticks = Ticks(q);
    let ramp = Ramp(a);
    let due = Due(up, down);
}
";

/// An `at` 0.4 ticks of 1 ns in the past, which rounds to the tick of time 0, and one 0.6 ticks in the past, which rounds
/// to the tick before it.
const PAST: &str = "\
module Top() {}
digital for Top {
    on at(-0.4n) { emit(\"near\", t: now()); }
    on at(-0.6n) { emit(\"past\", t: now()); }
}
";

/// An `at` 1e5 s away: 1e20 ticks of 1 fs, past the 64-bit tick range.
const OUT_OF_RANGE: &str = "\
module Far() {}
digital for Far { on at(1e5) { emit(\"never\", t: now()); } }
module Top() { let far = Far(); }
";

/// The template of an `at` whose time is `TIME`, over a zero the model holds.
const NO_TIME: &str = "\
module Top() { z: f64 = 0.0; }
digital for Top { on at(TIME) { emit(\"never\", t: now()); } }
";

/// A source that drives 0 V while `d` is false and 1 V while it is true, and two thresholds that invert `d`: every
/// round of the operating point changes what the next one solves.
const CHASE: &str = "\
module Chase(a: Electrical) { signal d: Bit = false; signal over: Tracked; signal under: Tracked; }
analog for Chase {
    v(a) +> if d { 1.0 } else { 0.0 };
    potential(over) +> v(a) - 0.5;
    potential(under) +> 0.5 - v(a);
}
digital for Chase {
    on above(under) { d <- true; }
    on above(over) { d <- false; }
}
module Top() {
    signal a: Electrical;
    let chase = Chase(a);
}
";

/// A swept level and a count of the times it rose through 0.6 V.
const SWEPT: &str = "\
module Level(p: Electrical) { dc: f64 = 0.0; }
analog for Level { v(p) +> dc; }
module Count(a: Electrical, out n: Bit<u8> = 0) { signal over: Tracked; }
analog for Count { potential(over) +> v(a) - 0.6; }
digital for Count { on cross(over) { n <- n + 1; } }
module Top() {
    signal a: Electrical;
    signal n: Bit<u8>;
    let source = Level(a);
    let count = Count(a, n);
}
";

/// A 100 MHz sine whose crossings of 0.5 V make the solver retake steps, and a 3 ns clock whose edges are instants
/// inside those steps.
const RETAKEN: &str = "\
module Wave(a: Electrical) { signal over: Tracked; }
analog for Wave { v(a) +> (now() * 628318530.7179586).sin(); potential(over) +> v(a) - 0.5; bound_step(0.2n); }
digital for Wave { on cross(over) { emit(\"crossed\", t: now()); } }
module Clock(out clk: Bit = false) {}
digital for Clock {
    on at(0.0) || clk.changed() { clk <- !clk after 3n; }
    on clk.changed() && now() > 0.0 { emit(\"edge\", t: now()); }
}
module Top() {
    signal a: Electrical;
    signal clk: Bit;
    let wave = Wave(a);
    let clock = Clock(clk);
}
";

/// The rules, one method each.
struct PartFive;

impl PartFive {
    /// §19 rule 8: within one microstep records are ordered by instance path, then by source order; a later microstep
    /// comes after, whatever its path. `Top.aa` sorts between `Top.a` and `Top.b` and reads what `b` commits.
    fn record_order() {
        let run = SourceOutcome::transient(ORDER, 3e-9).unwrap_or_else(|f| panic!("{f}"));
        let order: Vec<(String, String)> = run.stream("checks").iter().map(|record| (record.instance.clone(), SourceOutcome::text(record, "name"))).collect();
        let expected: Vec<(String, String)> = [("Top.a", "first"), ("Top.a", "second"), ("Top.b", "first"), ("Top.b", "second"), ("Top.aa", "late")]
            .iter()
            .map(|(instance, name)| (instance.to_string(), name.to_string()))
            .collect();
        assert_eq!(order, expected);
    }

    /// Whether `found` is `ticks` ticks.
    fn is_ticks(found: f64, ticks: f64) -> bool {
        (found - ticks * TICK).abs() < TICK * 1e-6
    }

    /// The rounding of scheduled times and of a crossing (§15) with a tick of 2^-30 s.
    fn tick_rounding() {
        let run = PartFive::rounding(8.0);
        // T2: `at` 2.5 ticks is a tie, which goes to the later tick
        let tie = run.times("tie");
        assert!(tie.len() == 1 && PartFive::is_ticks(tie[0], 3.0), "{tie:?}");
        // T3: a delay of 0.4 ticks from tick 4 is due no later than tick 4, so it is the next microstep
        let held = run.times("held");
        assert!(held.len() == 1 && PartFive::is_ticks(held[0], 4.0), "{held:?}");
        // T4: the ramp passes 2.3 V at 2.3 ticks; the crossing is rounded up to tick 3, where the ramp is at 3 V
        let crossed = run.stream("crossed");
        assert_eq!(crossed.len(), 1, "{crossed:?}");
        assert!(PartFive::is_ticks(crossed[0].time.expect("a time"), 3.0), "{crossed:?}");
        assert!((SourceOutcome::real(crossed[0], "level") - 3.0).abs() < 1e-6, "{crossed:?}");
        // T2: a commit due between two ticks is due at the nearest one: 1 + 2.6 = 3.6 is tick 4, 1 + 2.4 = 3.4 tick 3
        let (up, down) = (run.times("up"), run.times("down"));
        assert!(up.len() == 1 && PartFive::is_ticks(up[0], 4.0), "{up:?}");
        assert!(down.len() == 1 && PartFive::is_ticks(down[0], 3.0), "{down:?}");
    }

    /// A transient of [`ROUNDING`] to `stop` ticks with a tick of [`TICK`] and steps of one tick.
    fn rounding(stop: f64) -> SourceOutcome {
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(stop * TICK),
            max_step: Some(TICK),
            resolution: Some(TICK),
            ..RequestOverrides::default()
        };
        SourceOutcome::of(ROUNDING, overrides).unwrap_or_else(|f| panic!("{f}"))
    }

    /// §15 T2 and its Resolution: a stop time of 3.4 ticks is tick 3.
    fn stop_between_ticks() {
        let run = PartFive::rounding(3.4);
        let last = run.table.rows.last().expect("a table with rows");
        let TableCell::Real(ended) = last[0] else { panic!("a time: {last:?}") };
        assert!(PartFive::is_ticks(ended, 3.0), "{ended:e}");
    }

    /// §15 T2: a scheduled time outside the tick range is `E0502`, at an `at` and at the stop time.
    fn time_out_of_range() {
        for stop in [1e-9, 1e5] {
            let refused = SourceOutcome::transient(OUT_OF_RANGE, stop).err().expect("a time out of range").to_string();
            assert!(refused.contains("E0502"), "{refused}");
        }
    }

    /// §13 rule 4 and §15 T2: an `at` of `+inf` or of a NaN is outside the tick range, `E0502`, never a silent wait.
    fn times_of_no_run() {
        for time in ["1.0 / z", "0.0 / z"] {
            let refused = SourceOutcome::transient(&NO_TIME.replace("TIME", time), 1e-9).err().expect("no time of any run").to_string();
            assert!(refused.contains("E0502") && refused.contains("Top"), "{time}: {refused}");
        }
    }

    /// §13 rule 4: the argument of an `at` is rounded to the tick before it is told from the time of the instant, so a
    /// time of the current tick fires at the next microstep and one of an earlier tick never does.
    fn past_times_round_first() {
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(3e-9), resolution: Some(1e-9), ..RequestOverrides::default() };
        let run = SourceOutcome::of(PAST, overrides).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((run.times("near"), run.times("past")), (vec![0.0], vec![]));
    }

    /// §16: more rounds of an operating point than the session's bound is `E0506`.
    fn rounds_out_of_bound() {
        let overrides = RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() };
        let refused = SourceOutcome::of(CHASE, overrides).err().expect("the rounds never settle").to_string();
        assert!(refused.contains("E0506"), "{refused}");
    }

    /// §16.1 rule 2: the level passes 0.6 V between the sweep points 0.5 and 0.75, so the count is 0 up to the first
    /// and 1 from the second on.
    fn crossing_between_sweep_points() {
        let overrides = RequestOverrides {
            analysis: Some("dc".into()),
            sweep: Some("Top.source.dc".into()),
            from: Some(0.0),
            to: Some(1.0),
            step: Some(0.25),
            print: vec!["n".into()],
            ..RequestOverrides::default()
        };
        let run = SourceOutcome::of(SWEPT, overrides).unwrap_or_else(|f| panic!("{f}"));
        let counts: Vec<TableCell> = run.table.rows.iter().map(|row| row[1].clone()).collect();
        assert_eq!(counts, [0, 0, 0, 1, 1].map(TableCell::Integer));
    }

    /// §15 I8 and §19 rule 7: with steps retaken, a reaction's record is written once. The sine passes 0.5 V upward at
    /// (1/12 + k) 10 ns, four times before 35 ns, and the clock changes at 3 k ns, eleven times.
    fn rejected_steps_leave_no_record() {
        let run = SourceOutcome::transient(RETAKEN, 35e-9).unwrap_or_else(|f| panic!("{f}"));
        let statistics = run.statistics.as_ref().expect("a transient leaves its statistics");
        let redone = statistics.steps().retaken() + statistics.analog().steps_rejected as u64;
        assert!(redone > 0, "the run retakes no step, so it shows nothing");
        let crossed = run.times("crossed");
        assert_eq!(crossed.len(), 4, "{crossed:?}");
        for (k, time) in crossed.iter().enumerate() {
            let expected = (1.0 / 12.0 + k as f64) * 10e-9;
            assert!((time - expected).abs() < 5e-12, "crossing {k} at {time:e}, expected {expected:e}");
        }
        let edges = run.times("edge");
        assert_eq!(edges.len(), 11, "{edges:?}");
        for (k, time) in edges.iter().enumerate() {
            assert!((time - 3e-9 * (k as f64 + 1.0)).abs() < 1e-15, "edge {k} at {time:e}");
        }
    }
}

#[test]
fn proof02_ac3_hold_test_source_naming_part_v_rule() {
    PartFive::record_order();
    PartFive::tick_rounding();
    PartFive::stop_between_ticks();
    PartFive::time_out_of_range();
    PartFive::past_times_round_first();
    PartFive::times_of_no_run();
    PartFive::rounds_out_of_bound();
    PartFive::crossing_between_sweep_points();
    PartFive::rejected_steps_leave_no_record();
}
