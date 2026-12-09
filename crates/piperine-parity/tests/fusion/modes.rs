//! The modes of a fused domain held to each other (design.md §9, spec DP-P6 AC 3): every design of the fusion corpus
//! (`FusionCases::all`: the digital corpus, the designs of this directory and the bench's small cases) run with each
//! domain in the mode its rule chose, with every domain `Full` and with every domain `Tracked`, under the watch of its
//! unfused run. Every observation, record, accepted step and error is compared byte for byte; a difference is a defect
//! of the tracked or the full form and is never loosened away.

use piperine_parity::fused_run::FusedRun;
use piperine_plan::FusionMode;

use crate::cases::{Elaboration, FusionCases};

#[test]
fn every_design_runs_the_same_in_the_three_modes() {
    let cases = FusionCases::all();
    let scratch = tempfile::tempdir().expect("scratch");
    let mut differences = Vec::new();
    let mut refused = Vec::new();
    let mut modes_seen = Vec::new();
    for case in &cases {
        let built = match case.elaborate(scratch.path()) {
            Elaboration::Refused(reason) => {
                refused.push(format!("{}: {reason}", case.name));
                continue;
            }
            Elaboration::Built(built) => built,
        };
        let run = FusedRun::of(&built);
        modes_seen.extend(run.report().domains.iter().map(|domain| domain.mode.mode));
        let runs = run.modes(case.stop, case.step);
        eprintln!("{}: {} domain(s), {} observations, error {:?}", case.name, runs.domains, runs.chosen.observations.len(), runs.chosen.error);
        if let Some(difference) = runs.difference() {
            differences.push(format!("{}: {difference}", case.name));
        }
    }
    // the two designs the front end refuses, as in the fused-against-unfused run
    let refused: Vec<&str> = refused.iter().map(|line| line.split(':').next().expect("a name")).collect();
    assert_eq!(refused, ["aggregates/params_where/Bench", "aggregates/records_conflict/Bench"], "{refused:?}");
    assert!(modes_seen.contains(&FusionMode::Full) && modes_seen.contains(&FusionMode::Tracked), "the corpus chooses both modes: {modes_seen:?}");
    assert!(differences.is_empty(), "the modes of a domain differ:\n{}", differences.join("\n"));
}
