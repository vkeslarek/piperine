//! What a reaction reads of the past of a carrier, run from source (Part IV §12.1.12, §14.5.4): the design is in
//! `tests/operators/reactions.msl`, each bench reads `v(o)` at the end of a transient, and each expected value is the closed form.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier, TransientAnalysisOptions};

/// The project of `tests/operators/reactions.msl`.
struct Reactions;

impl Reactions {
    /// `v(o)` of the bench `top` 0.8 ms into a transient whose steps are 0.2 ms at most.
    fn output_after_the_crossing(top: &str) -> f64 {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/reactions.msl");
        let mut running = ParityProject::new(&path).compile(top).unwrap_or_else(|report| panic!("{report}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.o")).expect("node o").id().index());
        let mut options = TransientAnalysisOptions::new(0.8e-3, 0.2e-3);
        options.max_time_step = 0.2e-3;
        let result = running.circuit.transient(options, AnalysisContext::default()).expect("transient").solve().expect("the transient solves");
        result.iter().last().expect("a point of the transient").get_node(&o).expect("v(o)")
    }
}

#[test]
fn hist02_ac5_reaction_reads_ddt_q_instant_event() {
    // HIST-02 AC 5: `v(a) = 1e6 t^2` rises through 0.3025 V at 0.55 ms, where `d/dt (1m v(a))` = 1m * 2e6 * 0.55m = 1.1 C/s. The
    // instant lies inside a step, so the step that passed it was rejected first: a rate left by that step, longer, would be
    // another one (1.2 at 0.6 ms), and the slope moves by 2e3 C/s per second. The second-order formula of the integrator is exact
    // on a parabola. `Shared` reads the rate twice, 2.2 from a node and 1.1 in the reaction; `Guarded` commits 1 (1.1 > 1.0) and not
    // 2 (1.1 < 1.2).
    for (top, wanted) in [("SampledBench", 1.1), ("SharedBench", 1.1), ("GuardedBench", 1.0)] {
        let at = Point::new(top, "v(o)", Coordinate::Time(0.8e-3));
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, Reactions::output_after_the_crossing(top));
    }
}
