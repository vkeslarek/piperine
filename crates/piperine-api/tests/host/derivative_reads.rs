//! Which `ddt` a transient refuses as part of a chain (Part V §17.2 Resolution "a derivative of a derivative"): one whose value
//! enters no equation is no part of a chain, unless the run prints or reads it.

use piperine_api::{Code, Failure, Project, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A differentiator of the drive into `x`, and a `ddt` of `x` from `b` to `s`: with `b` and `s` on ground its current enters no
/// equation, with `b` on a resistor it does.
struct Circuit;

impl Circuit {
    /// The source whose `ddt` reader has its ends on `b` and ground.
    fn source(b: &str, current: &str) -> String {
        format!(
            "use std::spice::passive::Resistor;\n\
             use std::spice::source::VoltageSource;\n\
             module Differentiator(drive: Electrical, x: Electrical) {{ signal q: Charge; }}\n\
             analog for Differentiator {{ charge(q) +> 1n * v(drive, gnd); i(x, gnd) +> ddt(q); }}\n\
             module Reader(x: Electrical, b: Electrical, s: Electrical) {{ signal q: Charge; }}\n\
             analog for Reader {{ charge(q) +> 1n * v(x, gnd); i(b, s) +> {current}; }}\n\
             module Top() {{\n\
                 signal drive: Electrical;\n\
                 signal x: Electrical;\n\
                 signal y: Electrical;\n\
                 let v1 = VoltageSource {{ dc: Some(1.0) }}(drive, gnd);\n\
                 let d = Differentiator(drive, x);\n\
                 let rx = Resistor {{ r: 1000.0 }}(x, gnd);\n\
                 let ry = Resistor {{ r: 1000.0 }}(y, gnd);\n\
                 let reader = Reader(x, {b}, gnd);\n\
             }}\n"
        )
    }

    /// A session of a transient of the circuit with `b` there, printing `print`.
    fn open(b: &str, current: &str, print: &str) -> Session {
        Circuit::open_source(&Circuit::source(b, current), print)
    }

    /// A session of a transient of `source`, printing `print`.
    fn open_source(source: &str, print: &str) -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("reads.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(4e-9), max_step: Some(1e-9), print: vec![print.into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }

    /// The failure of `result`, which is `E0512`.
    fn refused<T>(result: Result<T, Failure>) {
        let failure = result.err().expect("the chain is refused");
        assert_eq!(failure.code().map(Code::as_str), Some("E0512"), "{failure}");
    }
}

/// The current of the reader as a term of its own and as a sum that reads the rate of the `ddt`.
const CURRENTS: [&str; 2] = ["ddt(q)", "2.0 * ddt(q)"];

/// `i(<instance>)` of two terminals adds the unknown of a potential branch to the flow of another: the unknown is read through
/// the sum as through its own probe (Part III §8.3).
#[test]
fn a_sum_of_currents_that_holds_such_a_ddt_is_refused_when_the_run_prints_it() {
    let clamped = |print: &str| {
        let source = format!(
            "{}module Clamp(p: Electrical, n: Electrical) {{}}\n\
             analog for Clamp {{ v(p, n) +> 0.5; i(p, gnd) +> 1e-3 * v(p, gnd); }}\n",
            Circuit::source("y", "ddt(q)").replace("let reader = Reader(x, y, gnd);", "let reader = Reader(x, y, gnd);\n let clamp = Clamp(y, gnd);")
        );
        Circuit::open_source(&source, print)
    };
    clamped("x").run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    Circuit::refused(clamped("i(clamp)").run(&mut Ignore));
}

#[test]
fn a_ddt_that_enters_no_equation_is_no_part_of_a_chain() {
    for current in CURRENTS {
        Circuit::open("gnd", current, "x").run(&mut Ignore).unwrap_or_else(|f| panic!("{current}: {f}"));
    }
}

#[test]
fn a_current_that_holds_such_a_ddt_is_refused_when_the_run_prints_it() {
    for current in CURRENTS {
        Circuit::refused(Circuit::open("gnd", current, "i(reader.b, reader.s)").run(&mut Ignore));
    }
}

#[test]
fn a_current_that_holds_such_a_ddt_is_refused_when_the_host_reads_it() {
    for current in CURRENTS {
        let mut session = Circuit::open("gnd", current, "x");
        session.run_until(&[], Some(2e-9), &mut Ignore).unwrap_or_else(|f| panic!("{current}: {f}"));
        Circuit::refused(session.read("i(reader.b, reader.s)"));
    }
}

#[test]
fn a_chain_whose_derivative_enters_an_equation_is_refused() {
    for current in CURRENTS {
        Circuit::refused(Circuit::open("y", current, "x").run(&mut Ignore));
    }
}
