//! The values of a param of closure type called in the `analog` block, each computed by hand, of a
//! commit to an element a run-time index chooses, and of a drive whose definition loops at run time.

use piperine_api::{At, HostValue, Project, RecordField, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A design written to a directory of its own and run.
struct WrittenDesign;

impl WrittenDesign {
    /// The outcome of running `source` under `overrides`, and the records it emitted.
    fn run(source: &str, overrides: RequestOverrides) -> (Result<Table, Failure>, Vec<f64>) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("design.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept(Vec::new());
        let transient = overrides.analysis.as_deref() == Some("transient");
        let outcome = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| match transient {
            true => session.run(&mut kept),
            false => session.run(&mut Ignore),
        });
        let values = kept.0.iter().flat_map(|record| record.fields.iter().map(|(_, field)| match field {
            RecordField::Real(value) => *value,
            other => panic!("a real field, found {other:?}"),
        })).collect();
        (outcome, values)
    }
}

/// `v(o)` of the device whose `analog` block contributes `of` into a 1 ohm load, `c` held at 3 V and `k` at 2.
struct ClosureDevice;

impl ClosureDevice {
    /// The modules the device stands among, and the functions its contributions call.
    const AROUND: &str = "module Load(p: Electrical) {}\nanalog for Load { i(p) +> v(p); }\n\
        module Vsource(p: Electrical) { dc: f64 = 3.0; }\nanalog for Vsource { v(p) +> dc; }\n\
        fn apply<G: Fn(f64) -> f64>(g: G, x: f64) -> f64 { g(x) }\nfn pointed(g: fn(f64) -> f64, x: f64) -> f64 { g(x) }\nfn cubed(x: f64) -> f64 { x * x * x }\n";

    /// `v(o)` of the device whose param has a type parameter bounded by `Fn(..)` and holds a closure over `k`.
    fn output(of: &str) -> f64 {
        Self::measured(&format!("module Dev<F: Fn(f64) -> f64>(o: Electrical, c: Electrical) {{ f: F; }}\nanalog<F> for Dev<F> {{ i(o) +> {of}; }}\n{}", Self::top("{ f: |x: f64| k * x * x }")))
    }

    /// `v(o)` of the device whose param has the type `fn(f64) -> f64` and the default `cubed`, placed with the params `given`.
    fn pointed_output(of: &str, given: &str) -> f64 {
        Self::measured(&Self::pointed(of, given))
    }

    /// The modules of [`Self::pointed_output`].
    fn pointed(of: &str, given: &str) -> String {
        format!("module Dev(o: Electrical, c: Electrical) {{ f: fn(f64) -> f64 = cubed; }}\nanalog for Dev {{ i(o) +> {of}; }}\n{}", Self::top(given))
    }

    /// The module that places the device with the params `given`.
    fn top(given: &str) -> String {
        format!("module Top() {{ k: f64 = 2.0; signal c: Electrical; signal o: Electrical; let s = Vsource(c); let d = Dev(o, c) {given}; let r = Load(o); }}\n")
    }

    /// `v(o)` at the operating point of the design of `modules`.
    fn measured(modules: &str) -> f64 {
        let source = format!("{}{modules}", Self::AROUND);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["o".into()], ..RequestOverrides::default() };
        let table = WrittenDesign::run(&source, overrides).0.unwrap_or_else(|f| panic!("{f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

/// `i(o)` of the device and of the load sum to 0, so `v(o)` is the negated contribution: `-k x^2` = -18, and with the partial
/// `ddx(f(v(c)), v(c))` = `2 k x` = 12 contributed, -12.
#[test]
fn a_closure_param_called_with_a_probe_gives_its_value_and_its_partial() {
    for (of, wanted) in [("f(v(c))", -18.0), ("ddx(f(v(c)), v(c))", -12.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure param", of, Coordinate::OperatingPoint), wanted, ClosureDevice::output(of));
    }
}

/// A param that holds a closure is a value where it is given to a generic function (§8.1.19, §1.5.14), where a `let` names it and where a
/// closure calls it: `-k x^2` = -18.
#[test]
fn a_closure_param_passed_on_runs_the_closure_it_holds() {
    for of in ["apply(f, v(c))", "({ let g = f; g(v(c)) })", "({ let g = f; apply(g, v(c)) })", "apply(|x: f64| f(x), v(c))"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure param passed on", of, Coordinate::OperatingPoint), -18.0, ClosureDevice::output(of));
    }
}

/// A param of the type `fn(f64) -> f64` holds a function or a closure that captures nothing (§1.2.10): at x = 3, `cubed` gives 27, by
/// name or as the default, and `2 x^2` 18, with the partial `4 x` = 12.
#[test]
fn a_param_of_a_function_type_is_called_and_passed_on() {
    let square = "{ f: |x: f64| 2.0 * x * x }";
    for (of, given, wanted) in [
        ("f(v(c))", square, -18.0),
        ("f(v(c))", "{ f: cubed }", -27.0),
        ("f(v(c))", "", -27.0),
        ("ddx(f(v(c)), v(c))", square, -12.0),
        ("apply(f, v(c))", square, -18.0),
        ("pointed(f, v(c))", square, -18.0),
        ("pointed(f, v(c))", "{ f: cubed }", -27.0),
    ] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("function param", of, Coordinate::OperatingPoint), wanted, ClosureDevice::pointed_output(of, given));
    }
}

/// A closure that captures is no function pointer, so it is no value of such a param (`E0180`, §1.2.11); one the top module leaves
/// unbound is `E0319` (§8.1.17).
#[test]
fn a_param_of_a_function_type_takes_no_closure_that_captures() {
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), ..RequestOverrides::default() };
    let capturing = format!("{}{}", ClosureDevice::AROUND, ClosureDevice::pointed("f(v(c))", "{ f: |x: f64| k * x }"));
    for (source, code) in [(capturing.as_str(), "E0180"), ("module Top() { f: fn(f64) -> f64; }\n", "E0319")] {
        match WrittenDesign::run(source, overrides.clone()).0 {
            Err(Failure::Diagnostics { found, .. }) => assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), [code], "{found:?}"),
            Err(other) => panic!("{code} wanted, found {other}"),
            Ok(_) => panic!("{code} wanted"),
        }
    }
}

/// `mem[addr as usize] <- 7` at `addr = 2` commits to element 2 alone (7), and an index past the array fails the run with
/// `E0105`, a literal one included.
#[test]
fn a_commit_through_a_run_time_index_writes_the_chosen_element() {
    let memory = |commit: &str| format!(
        "module Top() {{ signal addr: Bit<u8> = 2; signal mem: [Bit<u8>; 4] = [0; 4]; }}\n\
         digital for Top {{ on at(1u) {{ {commit} }} on at(2u) {{ emit(\"r\", g: mem[2] as f64 + 10.0 * mem[1] as f64); }} }}\n"
    );
    let overrides = || RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(3e-6), ..RequestOverrides::default() };
    let (outcome, records) = WrittenDesign::run(&memory("mem[addr as usize] <- 7;"), overrides());
    outcome.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(records, [7.0]);
    for commit in ["mem[7] <- 7;", "mem[addr as usize + 2] <- 7;"] {
        let failure = WrittenDesign::run(&memory(commit), overrides()).0.err().unwrap_or_else(|| panic!("`{commit}` must fail"));
        assert!(matches!(&failure, Failure::Host { code, .. } if code.to_string() == "E0105"), "{failure}");
    }
}

/// A drive whose definition is a loop, run again when the signal it reads changes: at `a = 5` the `for` gives `0 + 1 + 2 + 5`
/// = 8 and the `loop` gives `a + 1` = 6; after `a <- 9`, 12 and 10.
#[test]
fn a_loop_inside_a_drive_runs_at_each_change_of_what_it_reads() {
    let source = "module Top() { signal a: Bit<u8> = 5; signal d: Bit<u8>; signal e: Bit<u8>;\n\
         d = { let s = 0u8; for k in 0u8..3u8 { s += k; } s + a };\n\
         e = { let i = 0u8; loop { i += 1u8; if i > a { break i; } } };\n}\n\
         digital for Top { on at(1u) { emit(\"r\", d: d as f64, e: e as f64); a <- 9; } on at(2u) { emit(\"r\", d: d as f64, e: e as f64); } }\n";
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(3e-6), ..RequestOverrides::default() };
    let (outcome, records) = WrittenDesign::run(source, overrides);
    outcome.unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(records, [8.0, 6.0, 12.0, 10.0]);
}

/// A value a closure captured is made by the compiler, so a host neither lists it nor writes it; the params the author wrote are
/// listed, the closures' own `f` and `g` included (§8.1.19).
#[test]
fn a_captured_value_is_no_param_of_the_host() {
    let source = "module Law<F: Fn(f64) -> f64, G: Fn(f64) -> f64>(a: Electrical) { f: F; g: G; }\n\
        analog<F, G> for Law<F, G> { i(a, gnd) +> f(v(a, gnd)) + g(v(a, gnd)); }\n\
        module Mid(a: Electrical) { k: f64 = 2.0; let l = Law { f: |u: f64| u * k, g: |u: f64| u * k }(a); }\n\
        module Top() { signal x: Electrical; let m = Mid(x); }\n";
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("captured.msl");
    std::fs::write(&file, source).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let listed: Vec<String> = session.metadata().params.iter().map(|param| param.path.clone()).collect();
    assert_eq!(listed, ["Top.m.k", "Top.m.l.f", "Top.m.l.g"]);
    match session.set("Top.m.l.f.k", HostValue::Real(3.0), At::Start) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("`Top.m.l.f.k` names no param of the design"), "{message}"),
        other => panic!("E0801 wanted, found {other:?}"),
    }
}
