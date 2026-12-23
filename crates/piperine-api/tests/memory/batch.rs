//! The heap of a batch does not grow with its points beyond what its report keeps. Lane C.
//!
//! A Monte Carlo run of the divider on four threads, over one design built before the measurement: the peak of 400 draws less
//! the peak of 100 draws is at most 300 KiB, which a run that kept each draw's table or listed its points ahead would pass.

use std::path::Path;

use piperine_api::{BatchOptions, CompiledDesign, Distribution, DrawScope, MonteCarlo, Project, RequestOverrides, RunSpec, Spread, Unwatched, Vary};
use piperine_transpile::Settings;

use crate::HEAP;

/// The divider built once, which the measured runs share.
struct DividerDraws {
    design: CompiledDesign,
    spec: RunSpec,
}

impl DividerDraws {
    /// The fixture `batch_divider` on a transient to 2 us, its design in `cache`.
    fn built(cache: &Path) -> DividerDraws {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_divider.msl");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, &Settings::new(None, cache.to_path_buf())).unwrap_or_else(|f| panic!("{f}"));
        DividerDraws { design, spec }
    }

    /// The peak live heap of a run of `draws` draws of both resistors on four threads.
    fn peak(&self, draws: u32) -> usize {
        let vary = vec![Vary { param: "Resistor::r".into(), distribution: Distribution::Normal { spread: Spread::Relative(0.01) }, per: DrawScope::Instance }];
        let monte_carlo = MonteCarlo { draws, seed: 7, vary, constraints: Vec::new() };
        let options = BatchOptions { jobs: Some(4), cancel: None };
        let base = HEAP.begin();
        let report = monte_carlo.run(&self.design, &self.spec, &options, &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
        let peak = HEAP.peak_since(base);
        assert_eq!(report.draws.len(), draws as usize);
        peak
    }
}

#[test]
fn smo07_ac13_four_hundred_draws_hold_no_more_than_one_hundred() {
    let _turn = HEAP.alone();
    let cache = tempfile::tempdir().expect("tmp");
    let divider = DividerDraws::built(cache.path());
    let few = divider.peak(100);
    let many = divider.peak(400);
    eprintln!("peak live heap: 100 draws {few} B, 400 draws {many} B, difference {} B", many.saturating_sub(few));
    assert!(many.saturating_sub(few) <= 300 * 1024, "peaks {few} and {many} differ by {} B", many.saturating_sub(few));
}
