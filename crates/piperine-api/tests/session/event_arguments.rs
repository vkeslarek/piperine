//! The argument of `at` from source, run (Part IV §13 rule 4): a `let` of a name or of a tuple, an `if`, a `match` over
//! discrete values and a `match` that binds the payload of an `Option` or of an enum variant arm `at` at the value of the whole expression, and a
//! change of a carrier the argument reads re-arms it.
#![cfg(unix)]

use piperine_api::{Project, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// One design of the tests: `argument` is the argument of the `at` that emits `fired`, and `sel` is a carrier that `at(10n)` raises.
struct ArmedDesign;

impl ArmedDesign {
    /// The instants, in seconds, at which `fired` was emitted by a transient of 60 ns over the design with `argument`, the items
    /// `declared` written before `Top` (an `enum` the argument matches on; `Top` holds the param `m: Mode = Mode::After(2n)` when
    /// `declared` names `Mode`).
    fn fired_after(declared: &str, argument: &str) -> Vec<f64> {
        let params = if declared.contains("enum Mode") { "    m: Mode = Mode::After(2n);\n" } else { "" };
        let source = format!(
            "{declared}module Top() {{\n{params}    signal sel: Bit<u8> = 0;\n}}\ndigital for Top {{\n    on at(10n) {{ sel <- 1; }}\n    on at({argument}) {{ emit(\"fired\", t: now()); }}\n}}\n"
        );
        Self::fired_in(&source, argument)
    }

    /// The instants, in seconds, at which `fired` was emitted by a transient of 60 ns over the module `Top` of `source`, whose signal
    /// `sel` is printed; `argument` names the case in a failure.
    fn fired_in(source: &str, argument: &str) -> Vec<f64> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("armed.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(60e-9), print: vec!["sel".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{argument}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{argument}: {f}"));
        let mut kept = Kept(Vec::new());
        session.run(&mut kept).unwrap_or_else(|f| panic!("{argument}: {f}"));
        let records = kept.0;
        records.iter().filter(|record| record.stream == "fired").map(|record| match record.fields.iter().find(|(name, _)| name == "t") {
            Some((_, RecordField::Real(t))) => *t,
            other => panic!("{argument}: a real `t`, found {other:?}"),
        }).collect()
    }

    /// Asserts that `fired` holds `wanted` (seconds) to the nanosecond.
    fn assert_fires(argument: &str, wanted: &[f64]) {
        Self::assert_fires_after("", argument, wanted);
    }

    /// [`ArmedDesign::assert_fires`] over the design with the items `declared`.
    fn assert_fires_after(declared: &str, argument: &str, wanted: &[f64]) {
        let found = Self::fired_after(declared, argument);
        assert_eq!(found.len(), wanted.len(), "{argument}: {found:?}");
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1e-12, "{argument}: fired at {found}, wanted {wanted}");
        }
    }
}

/// A `let` of a name, an `if` over a carrier: armed at 5 ns, then re-armed at 25 ns when `sel` becomes 1 at 10 ns.
#[test]
fn sm15_ac1_an_at_whose_argument_is_a_let_and_an_if_runs_again_when_the_carrier_changes() {
    ArmedDesign::assert_fires("{ let late = 25n; if sel > 0 { late } else { 5n } }", &[5e-9, 25e-9]);
}

/// A `let` of a tuple of names: the same two instants.
#[test]
fn sm15_ac1_an_at_whose_argument_is_a_pattern_let_runs_again_when_the_carrier_changes() {
    ArmedDesign::assert_fires("{ let (early, late) = (5n, 25n); if sel > 0 { late } else { early } }", &[5e-9, 25e-9]);
}

/// A `match` over a carrier: the same two instants.
#[test]
fn sm15_ac1_an_at_whose_argument_is_a_match_runs_again_when_the_carrier_changes() {
    ArmedDesign::assert_fires("match sel { 0 => 5n, _ => 25n }", &[5e-9, 25e-9]);
}

/// A `match` that binds the payload of an `Option` the carrier decides: `t` names the payload read again at each test, so the same
/// two instants.
#[test]
fn sm15_ac1_an_at_whose_argument_is_a_match_that_binds_a_payload_runs_again_when_the_carrier_changes() {
    ArmedDesign::assert_fires("match (if sel > 0 { Some(20n) } else { None }) { Some(t) => t + 5n, None => 5n }", &[5e-9, 25e-9]);
}

/// A `match` that binds the payload of an enum variant and adds to it: the arm `t + 1n` is printed as an operand (R4-1), so `at`
/// fires at 3 ns; a `match` over a variant the carrier chooses re-arms at 25 ns.
#[test]
fn sm15_ac1_an_at_whose_argument_matches_an_enum_payload_and_adds_to_it_fires_at_the_sum() {
    let declared = "enum Mode { After(f64), Never }\n";
    ArmedDesign::assert_fires_after(declared, "match m { Mode::After(t) => t + 1n, Mode::Never => 1n }", &[3e-9]);
    ArmedDesign::assert_fires_after(declared, "match (if sel > 0 { Mode::After(20n) } else { Mode::Never }) { Mode::After(t) => t + 5n, Mode::Never => 5n }", &[5e-9, 25e-9]);
}

/// A closure and a loop in the argument, over the carrier: each binds names of its own, and `at` is re-armed all the same.
#[test]
fn an_at_whose_argument_runs_a_closure_or_a_loop_runs_again_when_the_carrier_changes() {
    ArmedDesign::assert_fires("[1n, 4n].iter().map(|k| k * (if sel > 0 { 5.0 } else { 1.0 })).sum()", &[5e-9, 25e-9]);
    ArmedDesign::assert_fires("{ let late = { let t = 5n; for k in 0..4 { t += (sel as f64) * 5n; } t }; late }", &[5e-9, 25e-9]);
}

/// An event watches the definition of an explicit node (§13 rule 12): one that runs a closure or a loop, whose names are the event's own,
/// crosses zero once as the ramp `v(a)` passes 0.5 V, at 5 ns.
#[test]
fn an_event_that_watches_a_definition_with_a_closure_or_a_loop_fires_at_its_crossing() {
    for definition in ["[1.0, 2.0].iter().map(|k| k * v(a)).sum() - 1.5", "{ let s = -1.5; for k in 0..3 { s += v(a); } s }", "Some(0.5).map(|h| v(a) - h).unwrap_or(-1.0)"] {
        for event in ["above", "cross"] {
            let source = format!(
                "module Top() {{ signal a: Electrical; signal t: Tracked; signal sel: Bit<u8> = 0; }}\nanalog for Top {{ v(a) +> now() * 1e8; potential(t) +> {definition}; }}\n\
                 digital for Top {{ on {event}(t) {{ emit(\"fired\", t: now()); }} }}\n"
            );
            let found = ArmedDesign::fired_in(&source, definition);
            assert!(matches!(found.as_slice(), [at] if (4e-9..6e-9).contains(at)), "{event} of {definition}: {found:?}");
        }
    }
}
