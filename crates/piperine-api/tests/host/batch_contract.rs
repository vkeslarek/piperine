//! What the batches stand on: a session refuses a request that asks a batch, by the key that asks it.

use std::path::Path;

use piperine_api::{Combine, CompiledDesign, Failure, Method, MonteCarlo, Objective, Optimize, Project, RequestOverrides, RunSpec, Sweep};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The requests this module shares.
struct ContractRun;

impl ContractRun {
    /// `spec` with `change` made to it.
    fn with(spec: &RunSpec, change: impl FnOnce(&mut RunSpec)) -> RunSpec {
        let mut changed = spec.clone();
        change(&mut changed);
        changed
    }
}

#[test]
fn smo01_a_session_refuses_a_request_with_a_batch() {
    let project = Project::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc")).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(Some("op"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let monte_carlo = MonteCarlo { draws: 1, seed: 0, vary: Vec::new(), constraints: Vec::new() };
    let optimize = Optimize {
        vary: Vec::new(),
        objectives: Vec::new(),
        constraints: Vec::new(),
        combine: Combine::default(),
        method: Method::default(),
        objective: Objective::default(),
        max_iterations: 1,
    };
    let batches = [
        ("sweeps", ContractRun::with(&spec, |s| s.sweep = Some(Sweep { axes: Vec::new() }))),
        ("mc", ContractRun::with(&spec, |s| s.monte_carlo = Some(monte_carlo))),
        ("optimize", ContractRun::with(&spec, |s| s.optimize = Some(optimize))),
    ];
    for (key, batch) in batches {
        let mut session = design.session(&batch).unwrap_or_else(|f| panic!("{key}: {f}"));
        match session.run(&mut Ignore) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(&format!("`{key}`")) && message.contains("Batch::run"), "{key}: {message}"),
            other => panic!("{key}: P0010, found {other:?}"),
        }
        let mut point = design.session(&batch.point()).unwrap_or_else(|f| panic!("{key}: {f}"));
        point.run(&mut Ignore).unwrap_or_else(|f| panic!("{key}: {f}"));
    }
}
