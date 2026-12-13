//! The fusion report of four bench cases pinned as text (domains, members, modes, exclusions and their reasons), taken
//! before the plan's lookups were keyed (feature `front-end-scaling`, FS-P3 AC 4): a change to how the plan finds a
//! net, a port or a place never changes what it fuses.

use std::path::PathBuf;
use std::sync::Arc;

use piperine_parity::digital_cases::{BenchCase, BenchCases, BenchSeries, SeriesKind};
use piperine_parity::project::ParityProject;
use piperine_transpile::Transpiler;

/// One bench case and the file its report is pinned in.
struct PinnedReport {
    case: BenchCase,
}

impl PinnedReport {
    /// The four cases: `flops100`, `pipeline100`, `chain100` and `grid` at two rows of a thousand.
    fn cases() -> Vec<PinnedReport> {
        let named = |name: &str| BenchCases::named(name).unwrap_or_else(|| panic!("the bench case `{name}`"));
        let grid = BenchSeries { kind: SeriesKind::Grid }.case(2 * BenchSeries::ROW_SIZE);
        [named("flops100"), named("pipeline100"), named("chain100"), grid].into_iter().map(|case| PinnedReport { case }).collect()
    }

    /// The file the report of the case is pinned in.
    fn file(&self) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/pinned").join(format!("{}.txt", self.case.name))
    }

    /// The report of the case as the transpiler plans it today: elaborated from its text, planned, no library built.
    fn report(&self, scratch: &std::path::Path) -> String {
        let root = scratch.join(format!("{}.msl", self.case.name));
        std::fs::write(&root, &self.case.source).expect("the case's source is written");
        let ir = ParityProject::new(&root).elaborate(self.case.top).unwrap_or_else(|refusal| panic!("{}: {refusal}", self.case.name));
        let ir = Arc::new(ir);
        let transpiler = Transpiler::new(ir.clone()).unwrap_or_else(|e| panic!("{}: {e}", self.case.name));
        format!("{}\n", transpiler.fusion().report(&ir).text())
    }

    /// The difference between the report and its pin, named; `None` when they are the same text.
    fn difference(&self, scratch: &std::path::Path) -> Option<String> {
        let pinned = std::fs::read_to_string(self.file()).unwrap_or_else(|e| panic!("the pin {}: {e}", self.file().display()));
        let report = self.report(scratch);
        (report != pinned).then(|| format!("{}: the fusion report differs from {}:\n{report}", self.case.name, self.file().display()))
    }
}

#[test]
fn the_fusion_report_of_the_bench_cases_is_pinned() {
    let scratch = tempfile::tempdir().expect("scratch");
    let differences: Vec<String> = PinnedReport::cases().iter().filter_map(|pinned| pinned.difference(scratch.path())).collect();
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
