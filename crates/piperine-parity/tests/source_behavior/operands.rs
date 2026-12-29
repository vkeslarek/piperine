//! The operand of `idt` and the carriers of `ddt`, run from source (Part IV §14 rule 5, §14.5.1): the design is in
//! `tests/operators/operands.msl`, each bench reads `v(o)` at the end of a transient, and each expected value is the closed form.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier, TransientAnalysisOptions};

/// The project of `tests/operators/operands.msl`.
struct Operands;

impl Operands {
    /// The project of the model file.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/operands.msl");
        ParityProject::new(&path)
    }

    /// The nodes of the elaborated bench `top`: its unknowns.
    fn unknowns(top: &str) -> usize {
        let ir = Self::project().elaborate(top).unwrap_or_else(|report| panic!("{report}"));
        ir.nodes().count()
    }

    /// `v(o)` of the bench `top` at the end of a transient to `stop`.
    fn output_after(top: &str, stop: f64) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|report| panic!("{report}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.o")).expect("node o").id().index());
        let result = running.circuit.transient(TransientAnalysisOptions::new(stop, stop / 10.0), AnalysisContext::default()).expect("transient").solve().expect("the transient solves");
        result.iter().last().expect("a point of the transient").get_node(&o).expect("v(o)")
    }
}

#[test]
fn call07_ac4_idt_any_f64_expression_ddt_branch_net_derivative() {
    // CALL-07 AC 4: `idt(e)` with `e` a function call under a condition has the unknowns `idt(v(a))` has, one state and the nodes of
    // the bench. At 2 V `e` is `1000 (2 * 2 + 1)` = 5000 per second, so after 1 ms the integral is 5; `ddt(p, n)` between a ramp of
    // 3000 V/s and one of 1000 V/s is 2000 V/s, 2 V per millisecond
    assert_eq!(Operands::unknowns("ExpressionBench"), Operands::unknowns("NodeBench"), "the expression is no unknown");
    for (top, wanted) in [("ExpressionBench", 5.0), ("BranchBench", 2.0)] {
        let at = Point::new(top, "v(o)", Coordinate::Time(1e-3));
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, Operands::output_after(top, 1e-3));
    }
}
