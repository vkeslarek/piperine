//! What the fusion report says of the designs: each exclusion a source can state has a design that is left out for it, and the
//! monitors of the bench and of the buck are fused.

use piperine_parity::buck_fixture::BuckProject;
use piperine_parity::fused_run::FusedRun;
use piperine_parity::mixed_design::BuiltDesign;
use piperine_plan::FusionExclusion;

use crate::cases::{Elaboration, FusionCases};
use crate::differential::Scenario;

/// A design of this directory, the instance it leaves out and what the reason must be.
struct LeftOut {
    file: &'static str,
    instance: &'static str,
    reason: fn(&FusionExclusion) -> bool,
}

impl LeftOut {
    /// Whether the report of the design lists the instance with a reason that fits.
    fn holds(&self) -> Result<(), String> {
        let report = Scenario::of(self.file, 2e-7).report();
        match report.left.iter().find(|(path, _)| path == self.instance) {
            Some((_, exclusion)) if (self.reason)(exclusion) => Ok(()),
            _ => Err(format!("{}: `{}` is not left out for the reason expected:\n{}", self.file, self.instance, report.text())),
        }
    }
}

#[test]
fn each_exclusion_a_source_can_state_has_a_design_that_is_left_out_for_it() {
    let rows = [
        LeftOut { file: "exclusion_analog_part", instance: "Top.sampler", reason: |e| *e == FusionExclusion::AnalogPart },
        LeftOut { file: "no_fusable_logic", instance: "Top.osc", reason: |e| *e == FusionExclusion::DelayedCommit },
        LeftOut { file: "exclusion_resolved_net", instance: "Top.one", reason: |e| *e == FusionExclusion::ResolvedNet },
        LeftOut { file: "exclusion_timer", instance: "Top.timer", reason: |e| *e == FusionExclusion::TimerOrSettle },
        LeftOut { file: "exclusion_array_carrier", instance: "Top.spread", reason: |e| *e == FusionExclusion::ArrayCarrier },
        LeftOut { file: "exclusion_session_parameter", instance: "Top.scale", reason: |e| *e == FusionExclusion::SessionParameter },
        LeftOut { file: "exclusion_param_condition", instance: "Top.limited", reason: |e| *e == FusionExclusion::ParamCondition },
        LeftOut { file: "exclusion_joins_two_domains", instance: "Top.derive", reason: |e| *e == FusionExclusion::JoinsTwoDomains },
        LeftOut { file: "exclusion_unprinted_form", instance: "Top.sample", reason: |e| matches!(e, FusionExclusion::UnprintedForm(_)) },
        LeftOut { file: "exclusion_unwritten_carrier", instance: "Top.quiet", reason: |e| matches!(e, FusionExclusion::UnwrittenCarrier(_)) },
    ];
    let failures: Vec<String> = rows.iter().filter_map(|row| row.holds().err()).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // the four the MSL source cannot state: no body is foreign in the IR, none reads `HORIZON`, a carrier has one writer
    // (E0220), and the fused groups are never a false loop of a delayed copy (a delayed net is an input), so `Foreign`,
    // `ReadsHorizon`, `SharedWriter` and `FalseLoop` are held by the plan's own tests over hand-built IR
}

#[test]
fn every_exclusion_design_runs_the_same_fused_and_unfused() {
    for file in ["exclusion_analog_part", "exclusion_resolved_net", "exclusion_timer", "exclusion_array_carrier", "exclusion_session_parameter", "exclusion_param_condition", "exclusion_false_loop", "exclusion_joins_two_domains", "exclusion_unprinted_form", "exclusion_unwritten_carrier"] {
        Scenario::of(file, 2e-7).identical();
    }
}

#[test]
fn the_buck_fuses_its_dpwm_and_its_monitor() {
    let built = BuiltDesign::of(&BuckProject::with_buck("bench.msl"), "DpwmBench");
    let report = FusedRun::of(&built).report();
    let domain = report.domains.iter().find(|domain| domain.members.iter().any(|member| member == "DpwmBench.dpwm")).unwrap_or_else(|| panic!("the DPWM is fused:\n{}", report.text()));
    assert!(domain.members.iter().any(|member| member == "DpwmBench.dpwm.no_shoot_through"), "its `Never` monitor is in its domain: {:?}", domain.members);
}

#[test]
fn the_bench_fuses_its_dpwm_and_every_stage_of_the_monitor_case_is_fused() {
    let scratch = tempfile::tempdir().expect("scratch");
    let dpwm = FusionCases::bench().into_iter().find(|case| case.name == "bench/dpwm").expect("the dpwm case");
    let Elaboration::Built(built) = dpwm.elaborate(scratch.path()) else { panic!("the dpwm case elaborates") };
    let report = FusedRun::of(&built).report();
    let fused: Vec<&String> = report.domains.iter().flat_map(|domain| domain.members.iter()).collect();
    assert!(fused.iter().any(|member| *member == "Top.pwm"), "{}", report.text());
    assert!(fused.iter().any(|member| member.ends_with(".no_shoot_through")), "{}", report.text());
}

#[test]
fn every_stage_of_the_monitor_case_is_fused() {
    let scratch = tempfile::tempdir().expect("scratch");
    let case = piperine_parity::digital_cases::BenchCases::named("pipeline100_require").expect("the monitor case");
    let case = crate::cases::Case { name: "bench/pipeline100_require".into(), source: crate::cases::CaseSource::Text(case.source), top: "Top".into(), stop: 1e-7, step: 1e-8 };
    let Elaboration::Built(built) = case.elaborate(scratch.path()) else { panic!("the monitor case elaborates") };
    let report = FusedRun::of(&built).report();
    let stages = report.domains.iter().flat_map(|domain| domain.members.iter()).filter(|member| member.starts_with("Top.st") && member[6..].chars().all(|c| c.is_ascii_digit())).count();
    assert_eq!(stages, 100, "{}", report.text());
}

#[test]
fn a_sink_that_reads_everything_is_refused_on_a_fused_circuit_by_name() {
    let scenario = Scenario::of("closed_domain", 2e-7);
    let fused = scenario.run_reading_everything(piperine_plan::FusionChoice::Units(piperine_plan::FusionModeRequest::Chosen));
    let error = fused.error.expect("the run is refused");
    assert!(error.contains("fusion set to Members"), "{error}");
    let unfused = scenario.run_reading_everything(piperine_plan::FusionChoice::Members);
    assert_eq!(unfused.error, None, "the unfused run serves it");
    assert!(!unfused.observations.is_empty());
}
