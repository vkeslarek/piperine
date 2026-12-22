//! `unwrap` of an `Option` from source through `Session`, in a design with no digital form: a `Some`
//! gives its payload, a `None` fails the run `E0105` naming the instance and the time, for a param and for a local; and an
//! `Option<Option<f64>>` param, the arena enum `Option` is (C148), set at run time.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The designs of the tests: a 1 A source into `a`, a 1 kOhm resistor and `Broken`, whose conductance is `GAIN` times an
/// unwrapped `Option`. The text between `analog for Broken {` and the end is the part each test changes.
struct UnwrapDesign;

impl UnwrapDesign {
    /// The design whose `Broken` module is written as `broken` (its module and analog block).
    fn with(broken: &str) -> String {
        format!(
            "pub module Resistor(p: Electrical, n: Electrical) {{ r: f64 where r > 0.0; }}\nanalog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             pub module Pull(p: Electrical, n: Electrical) {{}}\nanalog for Pull {{ i(p, n) +> -1.0; }}\n{broken}\n\
             module Top() {{\n    signal a: Electrical;\n    let s1 = Pull(a, gnd);\n    let r1 = Resistor {{ r: 1k }}(a, gnd);\n    let x1 = Broken(a, gnd);\n}}\n"
        )
    }

    /// The operating point of `design`, printing `a`.
    fn run(design: &str) -> Result<Table, Failure> {
        Self::run_with(design, &[])
    }

    /// The operating point of `design`, printing `a`, with each `(param, text)` of `texts` set on the session first, as
    /// `--param` sets it.
    fn run_with(design: &str, texts: &[(&str, &str)]) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("unwrap.msl");
        std::fs::write(&file, design).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        for (param, text) in texts {
            session.set_text(param, text)?;
        }
        session.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The text of the `E0105` failure of `design`, with the instance and the time checked.
    fn failure_text(design: &str) -> String {
        let failure = Self::run(design).expect_err("the run must fail");
        let text = failure.to_string();
        assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "{text}");
        assert!(text.contains("Option::unwrap()"), "the operation: {text}");
        assert!(text.contains("Top.x1"), "the instance: {text}");
        assert!(text.contains("t = 0e0 s"), "the time: {text}");
        text
    }
}

/// An unbound `Option` param, unwrapped, fails the run `E0105`.
#[test]
fn sm14_ac2_an_unwrap_of_a_param_that_holds_none_fails_the_run_with_e0105() {
    UnwrapDesign::failure_text(&UnwrapDesign::with("pub module Broken(p: Electrical, n: Electrical) { g: Option<f64>; }\nanalog for Broken { i(p, n) +> v(p, n) * g.unwrap(); }"));
}

/// A param bound `Some(2.0)` is unwrapped to 2: `1 / (1/1k + 2)` volts.
#[test]
fn sm14_ac1_an_unwrap_of_a_param_that_holds_some_gives_its_payload() {
    let table = UnwrapDesign::run(&UnwrapDesign::with("pub module Broken(p: Electrical, n: Electrical) { g: Option<f64> = Some(2.0); }\nanalog for Broken { i(p, n) +> v(p, n) * g.unwrap(); }")).expect("run");
    UnwrapDesign::assert_payload_of_two(&table);
}

/// A local that holds `None`, unwrapped, fails the run `E0105`.
#[test]
fn sm14_ac2_an_unwrap_of_a_local_that_holds_none_fails_the_run_with_e0105() {
    UnwrapDesign::failure_text(&UnwrapDesign::with(
        "pub module Broken(p: Electrical, n: Electrical) {}\nanalog for Broken { let missing: Option<f64> = None; i(p, n) +> v(p, n) * missing.unwrap(); }",
    ));
}

/// A local that holds `Some(2.0)` is unwrapped to 2.
#[test]
fn sm14_ac1_an_unwrap_of_a_local_that_holds_some_gives_its_payload() {
    let table = UnwrapDesign::run(&UnwrapDesign::with(
        "pub module Broken(p: Electrical, n: Electrical) {}\nanalog for Broken { let given: Option<f64> = Some(2.0); i(p, n) +> v(p, n) * given.unwrap(); }",
    ))
    .expect("run");
    UnwrapDesign::assert_payload_of_two(&table);
}

impl UnwrapDesign {
    /// Asserts that `a` is `1 / 2.001` volts, a payload of 2 siemens in parallel with 1 mS under a 1 A pull.
    fn assert_payload_of_two(table: &Table) {
        let point = Point::new("unwrap", "v(a)", Coordinate::OperatingPoint);
        ToleranceContract::DC_VOLTAGE.assert(&point, 1.0 / 2.001, Self::value(table));
    }

    /// The value of the one cell of the printed `a`, within the solver's own tolerance of the exact answer.
    fn value(table: &Table) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text("Top.a".into())).unwrap_or_else(|| panic!("no row in {table:?}"));
        match &row[1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

/// EVAL-01 AC 6 (C148), end to end: an `Option<Option<f64>>` param, read by a `match` over both levels, runs, with its
/// default and with each value the session sets at run time as `--param` does: `Some(Some(x))` gives `x`, `Some(None)` 3 and
/// `None` 4, and a bare `5.0` is `Some(Some(5.0))` (§3.2.3). The conductance is the arm's value `g`, so `a` is `1 / (1/1k + g)`.
#[test]
fn eval01_ac6_an_option_of_an_option_param_runs_with_the_values_set_at_run_time() {
    let design = UnwrapDesign::with(
        "pub module Broken(p: Electrical, n: Electrical) { g: Option<Option<f64>> = Some(Some(2.0)); }\n\
         analog for Broken { let conductance = match g { Some(Some(x)) => x, Some(None) => 3.0, None => 4.0 }; i(p, n) +> v(p, n) * conductance; }",
    );
    let point = Point::new("nested", "v(a)", Coordinate::OperatingPoint);
    ToleranceContract::DC_VOLTAGE.assert(&point, 1.0 / 2.001, UnwrapDesign::value(&UnwrapDesign::run(&design).expect("run")));
    for (text, conductance) in [("Some(None)", 3.0), ("None", 4.0), ("Some(Some(6.0))", 6.0), ("5.0", 5.0)] {
        let table = UnwrapDesign::run_with(&design, &[("Top.x1.g", text)]).unwrap_or_else(|f| panic!("{text}: {f}"));
        ToleranceContract::DC_VOLTAGE.assert(&point, 1.0 / (0.001 + conductance), UnwrapDesign::value(&table));
    }
}
