//! An operand that is a block with a `let` of its own, or that reads a `let` the block assigns (§8.1.13, §8.3.13): each design that
//! runs prints what its twin with the operand written out prints, and the forms not supported are refused.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, Table};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// One design of the tests: the modules it may place, and `M`, whose `analog` block is the text a test writes.
struct OperandDesign;

impl OperandDesign {
    /// `U` differentiates its operand in a reaction and compares the other in an event guard; `G` reads it in the guard of an event and
    /// `R` in a reaction.
    const MODULES: &str = "\
module U(x: f64, r: f64) -> f64 { signal s: Tracked; signal c: Tracked; signal m: Bit = false; let dx = ddt(s); potential(c) }
analog for U { potential(s) +> x; potential(c) +> dx - r; }
digital for U { on above(c) { m <- true; } }
module G(x: f64) -> f64 { signal y: Tracked; signal m: Bit = false; potential(y) }
analog for G { potential(y) +> x; }
digital for G { on above(y) && x > 1.0 { m <- true; } }
module R(x: f64) -> f64 { signal y: Tracked; signal m: Bit<f64> = 0.0; m }
analog for R { potential(y) +> x; }
digital for R { on above(y) { m <- x; } }
module P(x: f64) -> f64 { signal y: Tracked; potential(y) }
analog for P { potential(y) +> x; }
module Vs(p: Electrical) {} analog for Vs { v(p) +> 1.0e5 * now(); }
module Res(p: Electrical, n: Electrical) {} analog for Res { i(p, n) +> v(p, n) / 1.0e3; }
module M(a: Electrical, x: Electrical) {}
module Top() { signal a: Electrical; signal x: Electrical; let s = Vs(a); let rr = Res(a, gnd); let m = M(a, x); let r2 = Res(x, gnd); }
";

    /// The diagnostics of the elaboration of the design whose `M` has the `analog` block `body`, which refuses it.
    fn refusal(body: &str) -> String {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("operand.msl");
        std::fs::write(&file, format!("{}analog for M {{ {body} }}\n", Self::MODULES)).expect("write");
        let design = Design::load(&file);
        assert_eq!(design.diagnostics(), &[], "{body}");
        format!("{:?}", Elaborator::new(&design).run("Top").expect_err("a refusal"))
    }

    /// The table of `Top.x` of a transient of 10 us over the design whose `M` has the `analog` block `body`.
    fn printed(body: &str) -> Table {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("operand.msl");
        std::fs::write(&file, format!("{}analog for M {{ {body} }}\n", Self::MODULES)).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(10e-6), print: vec!["Top.x".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{body}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{body}: {f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{body}: {f}"))
    }

    /// Asserts that the block `read` prints what the block `written_out` prints.
    fn assert_as_written_out(read: &str, written_out: &str) {
        let (found, wanted) = (Self::printed(read), Self::printed(written_out));
        assert!(wanted.rows.len() > 1, "{written_out}: {wanted:?}");
        assert_eq!(found.rows, wanted.rows, "{read}");
    }
}

/// The block's `let` has the number of the local that holds the signal the module differentiates: the derivative is the signal's.
#[test]
fn an_operand_with_a_let_of_its_own_leaves_the_derivative_of_a_signal_as_it_is() {
    for operand in ["{ let t = 1.0e5; t }", "{ let t = 1.0; t = 1.0e5; t }", "{ let t = 1.0; let w = t * 1.0e5; w }"] {
        OperandDesign::assert_as_written_out(&format!("v(x) +> U(3.0*v(a), {operand});"), "v(x) +> U(3.0*v(a), 1.0e5);");
    }
}

/// An operand that reads a `let` the block assigns, where the code that reads the operand runs outside the block, is refused `P0004`
/// (GAPS V39): no run takes the value of another point for it.
#[test]
fn an_operand_read_outside_the_block_refuses_an_assigned_let() {
    for body in [
        "let q = 0.0; q = 2.0*v(a); let r = 0.0; r = 1.0e5 + 0.0*q; v(x) +> q + slew(3.0*v(a), r, r);",
        "let d = 1.0; d = 2.0e-6; v(x) +> transition(2.0, d, d, d);",
        "let w = 1.0; w = w + v(a); w = w * 3.0; v(x) +> idtmod(w, w, 1.0e3, w);",
        "let q = 0.0; q = 2.0*v(a); let t = 1.0; t = 1.0e5; v(x) +> q + U(3.0*v(a), t);",
        "let w = 0.0; for k in 0..3 { w = w + v(a); } v(x) +> G(w); w = 0.0;",
        "let w = 0.0; if v(a) > 0.3 { w = 3.0*v(a); } else { w = v(a); } v(x) +> R(w);",
    ] {
        let refused = OperandDesign::refusal(body);
        assert!(refused.contains("P0004"), "{body}: {refused}");
    }
}

/// A module placed in a loop whose node has no solve reads the value the `let` holds in its own pass of the loop: 1, 2 and 3.
#[test]
fn a_module_placed_in_a_loop_reads_the_value_of_its_own_pass() {
    OperandDesign::assert_as_written_out("let q = 0.0; for k in 0..3 { q = q + 1.0; v(x) +> P(q); }", "v(x) +> 6.0;");
}
