//! Closures that emit run in a reaction: an explicit closure and the right operand of a user `||` (a closure the operator's impl
//! calls) that each `emit` compile (they are `FnMut`, rustc `E0525` otherwise) and each write the record the source gives, one
//! per call at the first rising edge of the clock. Expected values are written from the source in `closures.msl`.
#![cfg(unix)]

use std::path::Path;

use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::protocol::{ObservationKind, SideAnalysisKind};

/// The model of `closures.msl`, run in a transient.
struct EmittingClosures;

impl EmittingClosures {
    /// The records of the transient of `Bench` that the stream `stream` of the probe wrote, as bytes.
    fn records(stream: &str) -> Vec<Vec<u8>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/digital/closures.msl");
        let seen = BuiltDesign::of(&ParityProject::new(&path), "Bench").run(4e-9, 1e-9);
        let wanted = format!("Bench.p.{stream}");
        seen.all()
            .into_iter()
            .filter(|observation| observation.analysis == SideAnalysisKind::Transient)
            .filter_map(|observation| match observation.kind {
                ObservationKind::Record { bytes, .. } if observation.path == wanted => Some(bytes),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_closure_that_emits_compiles_and_records() {
    // the explicit closure called with 4 writes `x = 4`; the right operand of `||` is called once (the left is not lit) and writes `x = 9`
    assert_eq!(EmittingClosures::records("explicit"), [vec![4]]);
    assert_eq!(EmittingClosures::records("operand"), [vec![9]]);
}
