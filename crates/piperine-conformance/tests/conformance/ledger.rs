//! The ledger of the specification held to its text: a row per item, a proof per side, a proof that exists. Every table is held to its coverage; the rows of a
//! table are judged whole once its first line says `# filled`.

use std::sync::OnceLock;

use piperine_conformance::case_file::CaseFile;
use piperine_conformance::findings::SortedFindings;
use piperine_conformance::inventory::{SpecTableRows, SpecInventory};
use piperine_conformance::ledger::{CitedCase, GapEntries, LedgerKind, ProofSources, RuleLedger};
use piperine_repository_guards::{ItemScan, SourceTree, TestTarget, TestTargets};

use crate::cases::CaseSuite;

/// The proofs of the workspace: its tests, its cases, the tables of the specification and `GAPS.md`.
pub struct WorkspaceProofs {
    tests: TestTargets,
    rows: SpecTableRows,
    gaps: GapEntries,
}

impl WorkspaceProofs {
    /// The proofs, read once for every test of the target.
    pub fn shared() -> &'static WorkspaceProofs {
        static SHARED: OnceLock<WorkspaceProofs> = OnceLock::new();
        SHARED.get_or_init(|| {
            let tree = SourceTree::of_workspace();
            let scan = ItemScan::of(&tree);
            WorkspaceProofs { tests: TestTargets::of_workspace(&tree, &scan), rows: SpecTableRows::of_workspace(), gaps: GapEntries::of_workspace() }
        })
    }

    /// Holds one kind of table to `inventory`: every item has a row, and every row of a filled table is fresh and proven.
    pub fn hold(ledger: &RuleLedger, inventory: &SpecInventory) {
        let faults = [ledger.coverage_faults(inventory), ledger.row_faults(inventory, WorkspaceProofs::shared())].concat();
        assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
    }
}

impl ProofSources for WorkspaceProofs {
    fn holds_test(&self, package: &str, target: &str, path: &str) -> bool {
        let Some(package) = self.tests.package(package) else { return false };
        if target == "lib" {
            return package.unit_paths.iter().any(|full| TestTarget::path_names(full, path));
        }
        package.targets.iter().any(|held| held.name == target && held.holds_path(path))
    }

    fn case(&self, path: &str) -> Option<CitedCase> {
        let part = path.split('/').next()?;
        // the planted cases of the runner's own tests prove nothing of the language
        CaseSuite::PARTS.contains(&part).then(|| CaseFile::read(path).ok().map(|case| case.cited())).flatten()
    }

    fn holds_row(&self, section: &str, row: &str) -> bool {
        self.rows.holds(section, row)
    }

    fn gap_owners(&self, id: &str) -> Option<Vec<String>> {
        self.gaps.owners(id)
    }
}

#[test]
fn every_item_of_the_specification_has_a_row() {
    let faults = RuleLedger::of_workspace(LedgerKind::Specification).coverage_faults(&SpecInventory::of_workspace());
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn every_row_is_fresh_and_proven() {
    let ledger = RuleLedger::of_workspace(LedgerKind::Specification);
    for table in ledger.tables() {
        println!("{}", table.share());
    }
    let faults = ledger.row_faults(&SpecInventory::of_workspace(), WorkspaceProofs::shared());
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn every_case_file_is_cited() {
    let ledger = RuleLedger::of_workspace(LedgerKind::Specification);
    let cases = CaseSuite::PARTS.iter().flat_map(|part| CaseFile::of_part(part)).filter_map(Result::ok);
    let uncited: Vec<String> = cases.map(|case| case.name).filter(|name| !ledger.cites_case(name)).collect();
    assert!(uncited.is_empty(), "no row of the ledger cites:\n{}", uncited.join("\n"));
}

#[test]
fn every_walkthrough_row_is_accounted_for() {
    WorkspaceProofs::hold(&RuleLedger::of_workspace(LedgerKind::Gallery), &SpecInventory::walkthroughs_of_workspace());
}

#[test]
fn gaps_shares_equal_the_ledger() {
    let path = SpecInventory::workspace_root().join("GAPS.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let section: Vec<&str> = text.lines().skip_while(|line| !line.starts_with("## 9. ")).skip(1).take_while(|line| !line.starts_with("## ")).collect();
    let written: Vec<&str> = section.iter().copied().filter(|line| line.starts_with("| `")).collect();
    let counted: Vec<String> = RuleLedger::of_workspace(LedgerKind::Specification).tables().iter().map(|table| table.share().table_row()).collect();
    assert_eq!(written, counted, "the rows of GAPS.md §9 are those of the ledger, which are:\n{}", counted.join("\n"));
    let estimated: Vec<&str> = section.into_iter().filter(|line| line.contains('%')).collect();
    assert!(estimated.is_empty(), "a share of GAPS.md §9 is written by hand:\n{}", estimated.join("\n"));
}

#[test]
fn appendix_c_names_the_second_opinion_of_each_area() {
    let path = SpecInventory::workspace_root().join("docs/spec/appendix_c_implementation.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let rows: Vec<&str> = text.lines().skip_while(|line| !line.starts_with("### C.2.5 ")).skip(1).take_while(|line| !line.starts_with('#')).filter(|line| line.starts_with("| ")).skip(2).collect();
    for opinion in ["ngspice", "Verilator", "XSPICE", "elaboration against the run", "event-driven", "closed form"] {
        assert!(rows.iter().any(|row| row.contains(opinion)), "no area of C.2.5 has the second opinion `{opinion}`");
    }
    for row in rows {
        let cells: Vec<&str> = row.trim_matches('|').split('|').map(str::trim).collect();
        let [area, opinion, held] = cells[..] else { panic!("`{row}` has {} cells where a row has 3", cells.len()) };
        assert!(!area.is_empty() && !opinion.is_empty(), "`{row}` names an area and its second opinion");
        // `<test>`, target `<target>` of `<package>`
        let parts: Vec<&str> = held.split('`').collect();
        let ["", test, ", target ", target, " of ", package, ""] = parts[..] else { panic!("`{held}` is no test, target and package") };
        assert!(WorkspaceProofs::shared().holds_test(package, target, test), "{area}: there is no test {held}");
    }
}

#[test]
fn every_finding_is_closed_or_owned() {
    let faults = SortedFindings::of_workspace().faults(WorkspaceProofs::shared());
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn the_proofs_of_the_workspace_are_found() {
    let proofs = WorkspaceProofs::shared();
    assert!(proofs.holds_test("piperine-conformance", "conformance", "ledger::the_proofs_of_the_workspace_are_found"));
    assert!(proofs.holds_test("piperine-conformance", "lib", "ledger::tests::a_dangling_proof_is_reported"));
    assert!(!proofs.holds_test("piperine-conformance", "lib", "ledger::the_proofs_of_the_workspace_are_found"));
    assert!(proofs.holds_row("B.3.6", "1") && proofs.holds_row("B.2.1", "24") && proofs.holds_row("H.1", "rotate_left"));
    assert!(!proofs.holds_row("B.3.6", "99") && !proofs.holds_row("H.1", "rotate") && !proofs.holds_row("Z.1", "1"));
    assert_eq!(proofs.gap_owners("L12"), Some(vec!["foreign-models".to_string()]));
    assert_eq!(proofs.gap_owners("L999"), None);
    assert_eq!(proofs.case("runner/accepted.msl"), None);
}
