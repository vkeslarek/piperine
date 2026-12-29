//! What elaboration does with a design the type check refuses (§0.3): nothing runs.

use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language::pom::Design;

#[test]
fn diag02_ac5_check_design_fails_elaboration_not_run() {
    // DIAG-02 AC 5: a design the check refuses is not elaborated (no pass runs), and what it reports is the check's own
    // diagnostic, with no `P` code beside it
    let design = Design::builder().source("top.msl", "module Top() { p: f64 = missing(1.0) + true; }").build();
    let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
    assert_eq!(statistics.passes, 0, "elaboration did not run");
    let found = result.expect_err("the design is refused");
    assert!(!found.is_empty() && found.iter().all(|d| !d.diagnostic.code.starts_with('P')), "{:?}", found.iter().map(|d| (d.diagnostic.code.to_string(), &d.diagnostic.message)).collect::<Vec<_>>());
}
