//! A fused domain under a rejected analog step: the analog side takes a step, the digital side runs the instants inside it, and the step is rejected and retaken, so the unit's state, its held observations and its passes are taken back with the engine's.

use crate::differential::Scenario;

/// The designs of this module.
struct MixedScenarios;

impl MixedScenarios {
    /// The RC of `rejected_step.msl`, whose resistance a fused domain sets, for 20 us at steps of at most 1 us.
    fn rc() -> Scenario {
        Scenario::of("rejected_step", 20e-6).with_step(1e-6)
    }
}

#[test]
fn a_rejected_step_rewinds_the_fused_state() {
    let scenario = MixedScenarios::rc();
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.count", "Top.switch"]), "the counter and the switch are one domain: {}", report.text());
    let comparison = scenario.identical();
    assert!(comparison.fused.rejected > 0, "the run rejects at least one step: {}", comparison.fused.rejected);
    assert_eq!(comparison.fused.rejected, comparison.unfused.rejected);
    assert!(comparison.fused.changes("Top.n").len() > 10, "the counter ran");
}

#[test]
fn a_landing_on_a_fused_output_lands_where_the_unfused_run_lands() {
    let comparison = MixedScenarios::rc().identical();
    // every instant the resistance changes in the transient is a step the analog side took: it landed on the change
    let changes: Vec<i64> = comparison.fused.changes("Top.r").into_iter().map(|(at, _)| at).filter(|at| *at > 0).collect();
    assert!(changes.len() > 10, "the resistance changed {} times", changes.len());
    for at in &changes {
        assert!(comparison.fused.steps.contains(at), "no step lands on the change at {at}");
    }
    assert_eq!(comparison.fused.steps, comparison.unfused.steps, "the same steps");
}
