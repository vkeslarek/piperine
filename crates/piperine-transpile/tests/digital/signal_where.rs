//! The `where` of a signal in generated code (docs/spec part II §5.1.11): a commit that holds is made, and a commit or a
//! definition that makes it false fails the analysis with `E0231` naming the carrier, the value and the drive. Expected
//! values are written from the source in `signal_where.msl`.
#![cfg(unix)]

use std::path::Path;

use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::protocol::{ObservationKind, SideAnalysisKind};
use piperine_solver::prelude::{Solver, TransientAnalysisOptions};

/// The models of `signal_where.msl`, run in a transient of 4 ns.
struct WhereSignals;

impl WhereSignals {
    /// `top` compiled.
    fn built(top: &str) -> BuiltDesign {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/digital/signal_where.msl");
        BuiltDesign::of(&ParityProject::new(&path), top)
    }

    /// The text of the fault that ends the transient of `top`.
    fn fault(top: &str) -> String {
        let built = Self::built(top);
        let circuit = built.compiled.circuit().expect("the circuit binds");
        let mut options = TransientAnalysisOptions::new(4e-9, 1e-9);
        options.max_time_step = 1e-9;
        let mut solver = Solver::new(circuit).with_tran_opts(options).build();
        let mut transient = match solver.tran() {
            Ok(transient) => transient,
            Err(error) => return error.to_string(),
        };
        match transient.solve() {
            Ok(_) => panic!("{top}: the transient ran to its end"),
            Err(error) => error.to_string(),
        }
    }
}

#[test]
fn chk01_ac1_signal_declared_signal_code_bit_u8_0() {
    let seen = WhereSignals::built("Bench").run(4e-9, 1e-9);
    let held: Vec<Vec<u8>> = seen
        .all()
        .into_iter()
        .filter(|observation| observation.analysis == SideAnalysisKind::Transient)
        .filter_map(|observation| match observation.kind {
            ObservationKind::Record { bytes, .. } if observation.path == "Bench.p.held" => Some(bytes),
            _ => None,
        })
        .collect();
    assert_eq!(held, [vec![100]]);
}

#[test]
fn chk01_ac2_commit_gives_signal_value_where_false_analysis() {
    let committed = WhereSignals::fault("Refused");
    for part in ["E0231: the `where` of the signal `", "code` is false at the commit of the reaction", "signal_where.msl:", "for the value 200"] {
        assert!(committed.contains(part), "{part}: {committed}");
    }
    let defined = WhereSignals::fault("RefusedDefinition");
    for part in ["E0231: the `where` of the signal `", "code` is false at the definition", "for the value 201"] {
        assert!(defined.contains(part), "{part}: {defined}");
    }
}
