//! Scope: traces as records of the host library (D15, Q5): an `emit` in
//! `analog` is delivered as a `Record` of its stream with the Newton iteration and the analysis,
//! and only when the run names the stream in `streams`. Each fixture is MSL written by the test
//! and run.

use piperine_api::{Failure, RecordField, RequestOverrides, Project, Record, Session, TableCell};
use piperine_solver::protocol::SideAnalysisKind;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A node held at 0.3 V by a source and traced at every evaluation, to the streams `conv` and `aux`.
const BENCH: &str = "module Top() { signal a: Electrical; }\nanalog for Top { v(a, gnd) +> 0.3; emit(\"conv\", v: v(a, gnd), who: \"top\"); emit(\"aux\", v: v(a, gnd)); }\n";

/// Two nodes over 1 ohm to ground. In `Top` the flow of `(a, gnd)` is the 1 of the `if` and the 3 * 2 of `noisy`, both contributed after
/// the first trace that reads it, by statements that write traces of their own. `x` changes between the traces.
const FLOW_BENCH: &str = "pub module Load(p: Electrical) {}\nanalog for Load { i(p, gnd) +> v(p, gnd); }\n\
fn noisy(x: f64) -> f64 { emit(\"t\", v: x); 3.0 * x }\n\
module Top() { k: f64 = 2.0; signal a: Electrical; let load = Load(a); }\n\
analog for Top {\n    let x = 1.0;\n    emit(\"t\", v: i(a, gnd) + 10.0 * x);\n    if k > 0.5 { x = 4.0; emit(\"t\", v: x); i(a, gnd) +> 1.0; }\n\
    i(a, gnd) +> noisy(2.0);\n    emit(\"t\", v: 100.0 * x + i(a, gnd));\n}\n";

/// Traces before, inside and after loops, to two streams: a `for`, a `for` in a `while`, and a function with a loop called twice.
const LOOP_BENCH: &str = "fn burst(x: f64) { for n in 0..2 { emit(\"t\", v: x + n as f64); } }\n\
module Top() { signal a: Electrical; }\n\
analog for Top {\n    v(a, gnd) +> 0.3;\n    emit(\"t\", v: 1.0);\n\
    for n in 0..3 { emit(\"t\", v: 10.0 + n as f64); emit(\"u\", v: 20.0 + n as f64); }\n    let k = 0;\n\
    while k < 2 { for j in 0..2 { emit(\"t\", v: (100 + 10 * k + j) as f64); } k = k + 1; }\n\
    burst(200.0);\n    burst(300.0);\n    emit(\"t\", v: 2.0);\n}\n";

/// The bench `BENCH` and its runs.
struct Bench;

impl Bench {
    /// The records of an operating point of `BENCH` that names `streams`.
    fn records(streams: &[&str]) -> Vec<Record> {
        Self::records_of(BENCH, streams)
    }

    /// The records of an operating point of the bench `source` that names `streams`.
    fn records_of(source: &str, streams: &[&str]) -> Vec<Record> {
        Self::run(source, streams).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The real `v` of each of those records, with its stream.
    fn values_of(source: &str, streams: &[&str]) -> Vec<(String, f64)> {
        let value = |record: Record| match record.fields.as_slice() {
            [(name, RecordField::Real(value))] if name == "v" => (record.stream.clone(), *value),
            other => panic!("one real `v`: {other:?}"),
        };
        Self::records_of(source, streams).into_iter().map(value).collect()
    }

    /// The records of that run, or why it failed.
    fn run(source: &str, streams: &[&str]) -> Result<Vec<Record>, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into()], streams: streams.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept)?;
        Ok(kept.0)
    }
}

#[test]
fn traces_are_recorded_only_for_a_named_stream() {
    // AO-09 AC 6 (Q5): the stream `conv` named, its records arrive; none named, none arrive; only `aux`
    // named, `aux`'s records arrive and no `conv` record does.
    let named = Bench::records(&["conv"]);
    assert!(!named.is_empty());
    for record in &named {
        assert_eq!((record.instance.as_str(), record.stream.as_str()), ("Top", "conv"));
        assert_eq!(record.analysis, Some(SideAnalysisKind::OperatingPoint));
        assert!(record.iteration.is_some(), "a trace carries its Newton iteration");
        // the value field, then the site's text field
        assert!(matches!(record.fields.as_slice(), [(v, RecordField::Real(_)), (who, RecordField::Text(text))] if v == "v" && who == "who" && text == "top"), "{:?}", record.fields);
    }
    // the last evaluation is at the operating point, 0.3 V
    let last = named.last().expect("a record");
    assert!(matches!(last.fields[0].1, RecordField::Real(x) if (x - 0.3).abs() <= 1e-12), "{:?}", last.fields);
    assert!(Bench::records(&[]).is_empty(), "no stream named, no trace");
    let other = Bench::records(&["aux"]);
    assert!(!other.is_empty() && other.iter().all(|record| record.stream == "aux"), "only `aux` named: no `conv` record arrives, {other:?}");
}

#[test]
fn a_trace_reads_the_whole_flow_and_the_records_keep_the_order_written() {
    // §11 rule 1: the flow is 1 + 3 * 2 = 7 wherever it is read, and §19 rule 3 writes each record at every evaluation, in the order of
    // the block: 7 + 10 * 1 with the `x` of that place, the 4 of the `if`, the 2 of `noisy`, 100 * 4 + 7
    let records = Bench::records_of(FLOW_BENCH, &["t"]);
    let values: Vec<f64> = records.iter().map(|record| match record.fields.as_slice() {
        [(name, RecordField::Real(value))] if name == "v" => *value,
        other => panic!("one real `v`: {other:?}"),
    }).collect();
    assert!(!values.is_empty(), "no record");
    for evaluation in values.chunks(4) {
        assert_eq!(evaluation, [17.0, 4.0, 2.0, 407.0], "{values:?}");
    }
}

#[test]
fn a_trace_in_a_loop_writes_every_record_in_the_order_of_the_block() {
    // §19 rule 3: an output runs when the code around it runs, in a loop once per iteration, at every evaluation
    let expected = [
        ("t", 1.0), ("t", 10.0), ("u", 20.0), ("t", 11.0), ("u", 21.0), ("t", 12.0), ("u", 22.0), ("t", 100.0), ("t", 101.0), ("t", 110.0), ("t", 111.0),
        ("t", 200.0), ("t", 201.0), ("t", 300.0), ("t", 301.0), ("t", 2.0),
    ];
    let expected = expected.map(|(stream, value)| (stream.to_string(), value));
    let values = Bench::values_of(LOOP_BENCH, &["t", "u"]);
    assert!(!values.is_empty(), "no record");
    for evaluation in values.chunks(expected.len()) {
        assert_eq!(evaluation, expected, "{values:?}");
    }
    // a run that names one stream has its records alone
    let of_u: Vec<f64> = Bench::values_of(LOOP_BENCH, &["u"]).into_iter().map(|(_, value)| value).collect();
    assert!(!of_u.is_empty() && of_u.chunks(3).all(|evaluation| evaluation == [20.0, 21.0, 22.0]), "{of_u:?}");
}

#[test]
fn a_recursion_in_analog_writes_every_record() {
    // §19 rule 3: `down(3)` writes 3, 2, 1, 0 and `down(1)` 1, 0, after the 9 that stands before them
    let source = "fn down(n: i32) { emit(\"t\", v: n as f64); if n > 0 { down(n - 1); } }\nmodule Top() { signal a: Electrical; }\n\
        analog for Top { v(a, gnd) +> 0.3; emit(\"t\", v: 9.0); down(3); down(1); }\n";
    let values: Vec<f64> = Bench::values_of(source, &["t"]).into_iter().map(|(_, value)| value).collect();
    assert!(!values.is_empty(), "no record");
    for evaluation in values.chunks(7) {
        assert_eq!(evaluation, [9.0, 3.0, 2.0, 1.0, 0.0, 1.0, 0.0], "{values:?}");
    }
}

#[test]
fn an_evaluation_past_its_records_is_refused_by_name() {
    // Appendix C.2.1: 4096 records in one evaluation of one instance; the last of them arrives, and one more is a panic
    let source = |count: u32| format!("module Top() {{ signal a: Electrical; }}\nanalog for Top {{ v(a, gnd) +> 0.3; let k = 0; while k < {count} {{ emit(\"t\", v: k as f64); k = k + 1; }} }}\n");
    let values = Bench::values_of(&source(4096), &["t"]);
    assert!(!values.is_empty() && values.len().is_multiple_of(4096), "{}", values.len());
    assert_eq!(values.last().map(|(_, value)| *value), Some(4095.0));
    let refused = Bench::run(&source(4097), &["t"]).expect_err("one record too many").to_string();
    assert!(refused.contains("writes more than 4096 records in one evaluation"), "{refused}");
}

/// The potentials of `a` and `o` at the operating point of the block `body`, each node over 1 ohm to ground, `k` being 2.
struct Flows;

impl Flows {
    /// Asserts that the flows `body` contributes from `a` and from `o` to ground are `a` and `o`: over 1 ohm each node is at minus its flow.
    fn are(body: &str, a: f64, o: f64) {
        let source = format!(
            "pub module Load(p: Electrical) {{}}\nanalog for Load {{ i(p, gnd) +> v(p, gnd); }}\n\
             module Top() {{ k: f64 = 2.0; signal a: Electrical; signal o: Electrical; let la = Load(a); let lo = Load(o); }}\n\
             analog for Top {{ {body} emit(\"a\", v: v(a, gnd)); emit(\"o\", v: v(o, gnd)); }}\n"
        );
        let values = Bench::values_of(&source, &["a", "o"]);
        for (stream, flow) in [("a", a), ("o", o)] {
            let (_, last) = values.iter().rev().find(|(name, _)| name == stream).expect("a record");
            assert!((last + flow).abs() <= 1e-9, "`{body}`: {stream} is at {last}, its flow is {flow}");
        }
    }
}

#[test]
fn a_flow_read_beside_a_value_its_local_held_before_is_no_cycle() {
    // §11 rule 1: the flow of `(a, gnd)` is the 3 `x` holds last, and the flow of `(o, gnd)` is that times the 5 it held first
    Flows::are("let x = 5.0; i(o, gnd) +> i(a, gnd) * x; x = 3.0; i(a, gnd) +> x;", 3.0, 15.0);
}

#[test]
fn a_statement_that_reads_a_flow_and_writes_what_it_depends_on_is_no_cycle() {
    // the condition reads the 5 that `x` holds before the arm gives it 3: the arm runs whole, 3 and 3 * 5
    Flows::are("let x = 5.0; if x > 4.0 { i(o, gnd) +> i(a, gnd) * x; x = 3.0; } i(a, gnd) +> x;", 3.0, 15.0);
    // the arm not taken gives `x` its value: 7 and nothing
    Flows::are("let x = 5.0; if x < 4.0 { i(o, gnd) +> i(a, gnd) * x; x = 3.0; } else { x = x + 2.0; } i(a, gnd) +> x;", 7.0, 0.0);
    // a `match`, k > 1: 5 + 1 = 6 and 6 * 5
    Flows::are("let x = 5.0; match k > 1.0 { true => { i(o, gnd) +> i(a, gnd) * x; x = x + 1.0; }, false => { x = 0.0; } } i(a, gnd) +> x;", 6.0, 30.0);
    // an arm in an arm, and a local of the arm both parts read: y = 4, x = 4, 4 and 4 * 4
    Flows::are("let x = 5.0; if k > 1.0 { let y = 2.0 * k; if x > y { i(o, gnd) +> i(a, gnd) * y; x = y; } } i(a, gnd) +> x;", 4.0, 16.0);
}

#[test]
fn a_loop_that_reads_a_flow_reads_all_of_it_in_every_turn() {
    // `x` is 1, 2, 4 in the three turns and 8 after them: 8 and 8 * (1 + 2 + 4) = 56
    Flows::are("let x = 1.0; for n in 0..3 { i(o, gnd) +> i(a, gnd) * x; x = 2.0 * x; } i(a, gnd) +> x;", 8.0, 56.0);
    // the same sum in a local, in a loop whose count the run finds
    Flows::are("let x = 1.0; let y = 0.0; let n = 0; while n < 3 { y = y + i(a, gnd) * x; x = 2.0 * x; n = n + 1; } i(a, gnd) +> x; i(o, gnd) +> y;", 8.0, 56.0);
    // the loop adds 1 to the flow in each of three turns, and each turn reads the 3 of them all: 3 and 3 * 3 = 9
    Flows::are("for n in 0..3 { i(a, gnd) +> 1.0; i(o, gnd) +> i(a, gnd); }", 3.0, 9.0);
}

#[test]
fn a_trace_holds_a_tuple_an_array_and_a_struct_of_reals() {
    // §19: a record field is of any type a pin holds, and a real inside one is the value the block computed, 0.3 V here
    let source = "#[derive(Repr, PartialEq)]\nstruct Pair { x: f64, n: u8 }\nmodule Top() { signal a: Electrical; }\n\
        analog for Top { v(a, gnd) +> 0.3; emit(\"t\", v: (v(a, gnd), 1.0)); emit(\"u\", v: [v(a, gnd), 2.0]); emit(\"w\", v: Pair { x: v(a, gnd), n: 3 }); }\n";
    for (stream, second) in [("t", TableCell::Real(1.0)), ("u", TableCell::Real(2.0)), ("w", TableCell::Integer(3))] {
        let records = Bench::records_of(source, &[stream]);
        let last = records.last().unwrap_or_else(|| panic!("no record of `{stream}`"));
        let [(name, RecordField::Composite(value))] = last.fields.as_slice() else { panic!("one composite field: {:?}", last.fields) };
        assert_eq!(name, "v");
        let leaves: Vec<TableCell> = value.leaves().into_iter().map(|(_, leaf)| leaf).collect();
        assert!(matches!(leaves.as_slice(), [TableCell::Real(first), _] if (first - 0.3).abs() <= 1e-12) && leaves[1] == second, "{stream}: {leaves:?}");
    }
}

#[test]
fn a_field_that_assigns_a_local_reads_the_whole_flow() {
    // §11 rule 1: the field gives `n` its 2, which the flow is, and reads both: 2 + 2
    let source = "pub module Load(p: Electrical) {}\nanalog for Load { i(p, gnd) +> v(p, gnd); }\n\
        module Top() { signal a: Electrical; let load = Load(a); }\n\
        analog for Top { let n = 1.0; emit(\"t\", v: { n += 1.0; n + i(a, gnd) }); i(a, gnd) +> n; }\n";
    let values = Bench::values_of(source, &["t"]);
    assert!(!values.is_empty() && values.iter().all(|(_, value)| *value == 4.0), "{values:?}");
}

#[test]
fn a_trace_of_no_value_is_written_when_the_condition_it_stands_under_holds() {
    // §19 rule 3: a record with no field, or with a text alone, runs when the code around it runs. Each condition has a module of its own,
    // so no other statement of its block reads what the condition reads.
    let cases = [
        ("now() < 1.0", true), ("now() > 1n", false), ("gmin() < 1.0", true), ("gmin() > 1.0", false), ("source_scale() > 2.0", false),
        ("is_static()", true), ("!is_static()", false), ("analysis(Analysis::Dc)", true), ("analysis(Analysis::Ac)", false),
        ("temperature().unwrap_or(300.0) > 1.0", true), ("temperature().unwrap_or(300.0) < 1.0", false), ("multiplicity().unwrap_or(1.0) == 1.0", true),
        ("simparam(\"tuning\").unwrap_or(4.0) == 4.0", true), ("k == 2.0", true), ("k == 3.0", false), ("held == 0.5", true), ("held == 1.5", false),
        ("list[1] == 7.0", true), ("list[0] == 7.0", false), ("v(p) < 5.0", true), ("v(p) > 5.0", false),
    ];
    let mut source = String::new();
    let (mut placements, mut streams) = (String::new(), Vec::new());
    for (index, (condition, _)) in cases.iter().enumerate() {
        source += &format!(
            "module M{index}(p: Electrical) {{ k: f64 = 2.0; signal held: Bit<f64> = 0.5; signal list: [Bit<f64>; 2] = [6.0, 7.0]; }}\n\
             analog for M{index} {{ if {condition} {{ emit(\"bare{index}\"); }} }}\n\
             module W{index}(p: Electrical) {{ k: f64 = 2.0; signal held: Bit<f64> = 0.5; signal list: [Bit<f64>; 2] = [6.0, 7.0]; }}\n\
             analog for W{index} {{ if {condition} {{ emit(\"text{index}\", who: \"m\"); }} }}\n"
        );
        placements += &format!(" let m{index} = M{index}(a); let w{index} = W{index}(a);");
        streams.extend([format!("bare{index}"), format!("text{index}")]);
    }
    source += &format!("module Top() {{ signal a: Electrical;{placements} }}\nanalog for Top {{ v(a) +> 1.0; }}\n");
    let records = Bench::records_of(&source, &streams.iter().map(String::as_str).collect::<Vec<_>>());
    for (index, (condition, holds)) in cases.iter().enumerate() {
        let of = |stream: String| records.iter().filter(|record| record.stream == stream).collect::<Vec<_>>();
        let (bare, text) = (of(format!("bare{index}")), of(format!("text{index}")));
        assert_eq!((!bare.is_empty(), !text.is_empty()), (*holds, *holds), "`{condition}`: {bare:?} {text:?}");
        assert!(bare.iter().all(|record| record.fields.is_empty()), "{bare:?}");
        assert!(text.iter().all(|record| matches!(record.fields.as_slice(), [(who, RecordField::Text(value))] if who == "who" && value == "m")), "{text:?}");
    }
}

#[test]
fn a_design_with_no_unknown_writes_its_traces() {
    // §19 rule 3 and Part II §6 rule 19: `a` is explicit and the solver holds nothing for it; the block is evaluated all the same
    let values = Bench::values_of("module Top() { signal a: VSignal; }\nanalog for Top { v(a) +> 3.0; emit(\"t\", v: 2.0 * v(a)); }\n", &["t"]);
    assert!(!values.is_empty() && values.iter().all(|(_, value)| *value == 6.0), "{values:?}");
}

#[test]
fn no_record_is_of_an_evaluation_before_the_params_are_known() {
    // §19 rule 3: a record is written at each evaluation of the block, and none has another value of `(k + 1.0).sqrt()`: it is the root of 3
    // in every record, one for each iteration, and the message of the arm not taken is never written
    let source = |k: &str| {
        format!(
            "module M(a: Electrical) {{ k: f64 = {k}; }}\nanalog for M {{\n    let n = (k + 1.0).sqrt();\n    if n > 1.0 {{ }} else {{ log(Severity::Warning, \"n is small\"); }}\n\
             emit(\"t\", v: (k + 1.0).sqrt());\n    i(a, gnd) +> v(a) - 1.0;\n}}\nmodule Top() {{ signal a: Electrical; let m = M(a); }}\n"
        )
    };
    let records = Bench::records_of(&source("2.0"), &["t", "log"]);
    assert!(!records.is_empty(), "no record");
    for record in &records {
        assert_eq!(record.stream, "t", "{records:?}");
        assert!(matches!(record.fields.as_slice(), [(_, RecordField::Real(value))] if *value == 3.0_f64.sqrt()), "{records:?}");
    }
    assert!(records.windows(2).all(|pair| pair[0].iteration < pair[1].iteration), "one record for each iteration: {records:?}");
    // the root of 0.5 is under 1: the message is written, so its stream is one the run delivers
    assert!(Bench::records_of(&source("-0.5"), &["t", "log"]).iter().any(|record| record.stream == "log"));
}

/// 1 mA into `a` and 1 kohm to `gnd`, so `a` rests at 1 V. At rest the contribution is not finite while `a` is below 0.5 V,
/// which it is at the zero start of the first Newton solve: that solve fails and a continuation method runs. Every
/// evaluation writes the two continuation variables. `@STEP@` is a further condition that makes the contribution not finite.
const CONTINUATION_BENCH: &str = "module Top() { signal a: Electrical; }\n\
analog for Top {\n    let at_rest = gmin() < 1.0e-9 && source_scale() > 0.999;\n\
    emit(\"newton\", g: gmin(), s: source_scale());\n\
    i(gnd, a) +> 1.0e-3 * source_scale();\n    i(a, gnd) +> v(a, gnd) / 1000.0;\n\
    i(a, gnd) +> if (at_rest && v(a, gnd) < 0.5) || (@STEP@) { 1.0 / 0.0 } else { 0.0 };\n}\n";

/// The operating points of `CONTINUATION_BENCH`.
struct ContinuationTrace;

impl ContinuationTrace {
    /// The `gmin()` and `source_scale()` of each evaluation of the operating point, with `step` in place of `@STEP@`.
    fn readings(step: &str) -> Vec<(f64, f64)> {
        let reading = |record: Record| match record.fields.as_slice() {
            [(_, RecordField::Real(gmin)), (_, RecordField::Real(scale))] => (*gmin, *scale),
            other => panic!("`g` and `s`: {other:?}"),
        };
        Bench::records_of(&CONTINUATION_BENCH.replace("@STEP@", step), &["newton"]).into_iter().map(reading).collect()
    }
}

#[test]
fn gmin_in_msl_is_the_shunt_of_each_step_of_gmin_stepping() {
    // §14.4.7: the first solve is at rest, the steps read their shunt (from 0.1 S down), and the last solve is at rest
    let readings = ContinuationTrace::readings("source_scale() < 0.0");
    let rest = readings[0].0;
    assert!(rest < 1.0e-9, "the first solve reads the session's gmin: {rest}");
    let largest = readings.iter().map(|(gmin, _)| *gmin).fold(0.0, f64::max);
    assert!(largest > 0.09 && largest < 0.11, "a step reads its shunt of 0.1 S: {largest}");
    assert!(readings.iter().all(|(_, scale)| *scale == 1.0), "gmin stepping leaves the sources whole: {readings:?}");
    assert_eq!(*readings.last().expect("a reading"), (rest, 1.0), "the last solve is at rest");
}

#[test]
fn source_scale_in_msl_is_the_scale_of_each_step_of_source_stepping() {
    // §14.4.7: the contribution is not finite on a shunt above 1 mS, so gmin stepping fails at its first step and source
    // stepping runs: its steps read their scale, from 0, and the last solve is at rest
    let readings = ContinuationTrace::readings("gmin() > 1.0e-3");
    let rest = readings[0].0;
    assert!(readings.iter().any(|(_, scale)| *scale == 0.0), "a step reads the scale 0: {readings:?}");
    assert!(readings.iter().any(|(_, scale)| *scale > 0.0 && *scale < 1.0), "a step reads a scale between: {readings:?}");
    assert_eq!(*readings.last().expect("a reading"), (rest, 1.0), "the last solve is at rest");
}

/// A `fn` that writes a record, read under a `ddx`; the stream `block` has one record for each evaluation of the block.
const DIFFERENTIATED_BENCH: &str = "fn squared(x: f64) -> f64 { emit(\"t\", v: x); x * x }\n\
    module Top() { signal a: Electrical; signal o: Electrical; }\n\
    analog for Top { emit(\"block\", v: v(a)); v(a) +> 2.0; v(o) +> ddx(squared(v(a)), v(a)); }\n";

#[test]
fn a_function_that_emits_under_a_ddx_emits_once() {
    // §14.2.3, "The tangent of a function": `f(a)` under a `ddx` becomes `f'(a, da)` and the body runs once, so each
    // evaluation of the block writes one record of it, of the value the block reads there
    let records = Bench::values_of(DIFFERENTIATED_BENCH, &["block", "t"]);
    let of = |stream: &str| records.iter().filter(|(name, _)| name == stream).map(|(_, value)| *value).collect::<Vec<_>>();
    assert!(!of("block").is_empty(), "the block records: {records:?}");
    assert_eq!(of("t"), of("block"));
}
