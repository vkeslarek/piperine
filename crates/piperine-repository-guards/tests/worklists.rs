//! The worklists: the inventory of each finding is a file of rows, each row
//! with the verdict a task gave it (`split`, `removed`, `kept: <reason>`, or `-` while it is open).
//! The unnamed tests (no record cites them) have their own file of verdicts, held the same way. A guard fails on an inventory item with no row and on a row whose item is gone; the open rows are
//! the allowance, and a task closes one by doing what its verdict says.

use std::sync::OnceLock;

use piperine_repository_guards::{ItemScan, SourceTree, UnnamedTests, Worklist, WorklistRules};

/// The scan of the workspace, taken once for the guards of this target.
static SCAN: OnceLock<ItemScan> = OnceLock::new();

/// Reads the shared scan and judges an inventory against its worklist.
struct WorklistGuards;

impl WorklistGuards {
    /// The shared scan.
    fn scan() -> &'static ItemScan {
        SCAN.get_or_init(|| ItemScan::of(&SourceTree::of_workspace()))
    }

    /// Fails when the inventory and the worklist differ.
    fn assert_clean(name: &str, inventory: std::collections::BTreeSet<String>) {
        let verdict = Worklist::read(name).judge(&inventory);
        assert!(
            verdict.unlisted.is_empty() && verdict.stale.is_empty(),
            "worklists/{name}.tsv: items with no row (add `-`, then give it a verdict):\n{}\nrows with no item (the finding is closed: delete the row):\n{}",
            verdict.unlisted.join("\n"),
            verdict.stale.join("\n")
        );
    }
}

#[test]
fn every_long_function_of_the_inventory_has_a_verdict() {
    WorklistGuards::assert_clean("long_functions", WorklistRules::long_functions(WorklistGuards::scan()));
}

#[test]
fn every_single_implementor_trait_is_removed_or_justified() {
    WorklistGuards::assert_clean("single_implementor_traits", WorklistRules::single_implementor_traits(WorklistGuards::scan()));
}

#[test]
fn every_test_only_item_has_a_verdict() {
    let tree = SourceTree::of_workspace();
    WorklistGuards::assert_clean("test_only_items", WorklistRules::test_only_items(&tree, WorklistGuards::scan()));
}

#[test]
fn every_duplicate_of_the_inventory_has_a_verdict() {
    WorklistGuards::assert_clean("duplicate_tests", WorklistRules::duplicate_tests(WorklistGuards::scan()));
}

#[test]
fn every_unnamed_test_has_exactly_one_verdict() {
    let root = SourceTree::workspace_root();
    let inventory = UnnamedTests::inventory(WorklistGuards::scan(), &root);
    let rows = UnnamedTests::verdict_rows(&root);
    let unlisted: Vec<&String> = inventory.iter().filter(|key| !rows.iter().any(|(row, _)| row == *key)).collect();
    let tests = UnnamedTests::tests(WorklistGuards::scan());
    let stale: Vec<&String> = rows.iter().map(|(row, _)| row).filter(|row| !tests.contains(*row)).collect();
    let repeated: Vec<&String> = rows.iter().filter(|(_, count)| *count > 1).map(|(row, _)| row).collect();
    let unjudged = UnnamedTests::rows_without_a_verdict(&root);
    assert!(
        unlisted.is_empty() && stale.is_empty() && repeated.is_empty() && unjudged.is_empty(),
        "{}:\nunnamed tests with no row (give each a `kept: <what it asserts that its neighbour does not>` or remove it):\n{unlisted:?}\nrows whose test is gone (delete them, or name the test that took its place):\n{stale:?}\nrows that stand more than once:\n{repeated:?}\nrows whose verdict is not `kept: <rule>` (empty, `-` or `TODO`):\n{unjudged:?}",
        UnnamedTests::verdict_path(&root).display()
    );
}

/// One row of the capability ledger of the device ABI: a capability, the tests that prove it and,
/// for a capability that is specified and not implemented, the `GAPS.md` row that tracks it.
struct LedgerRow {
    identifier: String,
    tests: Vec<String>,
    gap: String,
}

/// The ledger `.specs/features/device-abi-simplification/capabilities.tsv`: one row per capability
/// C1 to C98 and S1 of the proposal, each naming the tests that prove it as `<crate>/<target>::<test>`.
struct CapabilityLedger {
    rows: Vec<LedgerRow>,
}

impl CapabilityLedger {
    /// Reads the ledger of the repository.
    fn read() -> CapabilityLedger {
        let path = SourceTree::workspace_root().join(".specs/features/device-abi-simplification/capabilities.tsv");
        CapabilityLedger::parse(&std::fs::read_to_string(path).expect("read capabilities.tsv"))
    }

    /// Parses ledger text; `#` lines and blank lines are comments.
    fn parse(text: &str) -> CapabilityLedger {
        let rows = text
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
            .map(|line| {
                let cells: Vec<&str> = line.split('\t').collect();
                let cell = |position: usize| cells.get(position).map(|cell| cell.trim()).unwrap_or("-");
                let tests = cell(3).split(';').map(str::trim).filter(|test| !test.is_empty() && *test != "-").map(str::to_string).collect();
                LedgerRow { identifier: cell(0).to_string(), tests, gap: cell(4).to_string() }
            })
            .collect();
        CapabilityLedger { rows }
    }

    /// The identifiers the ledger must hold: C1 to C98 and S1.
    fn expected_identifiers() -> Vec<String> {
        (1..=98).map(|number| format!("C{number}")).chain(std::iter::once("S1".to_string())).collect()
    }

    /// The expected identifiers with no row, and the rows of an identifier that is not expected or stands twice.
    fn identifier_faults(&self) -> Vec<String> {
        let expected = CapabilityLedger::expected_identifiers();
        let mut faults: Vec<String> = expected.iter().filter(|id| !self.rows.iter().any(|row| &row.identifier == *id)).map(|id| format!("no row for {id}")).collect();
        for row in &self.rows {
            if !expected.contains(&row.identifier) {
                faults.push(format!("{} is not a capability of the proposal", row.identifier));
            }
            if self.rows.iter().filter(|other| other.identifier == row.identifier).count() > 1 {
                faults.push(format!("{} stands more than once", row.identifier));
            }
        }
        faults.sort();
        faults.dedup();
        faults
    }

    /// The capability rows (`C`) that name no test.
    fn rows_without_a_test(&self) -> Vec<String> {
        self.rows.iter().filter(|row| row.identifier.starts_with('C') && row.tests.is_empty()).map(|row| row.identifier.clone()).collect()
    }

    /// The unimplemented capabilities (an `S` with no test) whose gap names no row of `GAPS.md` (a row starts `| <id> |`).
    fn unimplemented_without_a_gap(&self, gaps: &str) -> Vec<String> {
        self.rows
            .iter()
            .filter(|row| row.identifier.starts_with('S') && row.tests.is_empty())
            .filter(|row| row.gap == "-" || !gaps.lines().any(|line| line.starts_with(&format!("| {} |", row.gap))))
            .map(|row| row.identifier.clone())
            .collect()
    }

    /// The tests named by a row that no source of the workspace holds.
    fn unresolved_tests(&self) -> Vec<String> {
        let root = SourceTree::workspace_root();
        self.rows
            .iter()
            .flat_map(|row| row.tests.iter().map(move |test| (row.identifier.as_str(), test.as_str())))
            .filter(|(_, test)| !CapabilityLedger::test_exists(&root, test))
            .map(|(identifier, test)| format!("{identifier}: {test}"))
            .collect()
    }

    /// Whether `<crate>/<target>::<module>::<test>` names a `#[test]` function of an integration target.
    fn test_exists(root: &std::path::Path, reference: &str) -> bool {
        let mut parts = reference.split("::");
        let Some((crate_name, target)) = parts.next().and_then(|head| head.split_once('/')) else { return false };
        let path: Vec<&str> = parts.collect();
        let Some((name, modules)) = path.split_last() else { return false };
        let tests = root.join("crates").join(crate_name).join("tests");
        let file = if modules.is_empty() { tests.join(format!("{target}.rs")) } else { tests.join(target).join(format!("{}.rs", modules.join("/"))) };
        std::fs::read_to_string(file).is_ok_and(|text| CapabilityLedger::declares_test(&text, name))
    }

    /// Whether `text` declares `fn name` under a `#[test]` attribute.
    fn declares_test(text: &str, name: &str) -> bool {
        let lines: Vec<&str> = text.lines().collect();
        let Some(position) = lines.iter().position(|line| line.trim_start().starts_with(&format!("fn {name}("))) else { return false };
        lines[..position].iter().rev().take_while(|line| line.trim_start().starts_with("#[") || line.trim_start().starts_with("///")).any(|line| line.trim() == "#[test]")
    }
}

#[test]
fn every_capability_of_the_ledger_names_a_test_that_exists() {
    let ledger = CapabilityLedger::read();
    assert_eq!(ledger.identifier_faults(), Vec::<String>::new(), "capabilities.tsv holds C1 to C98 and S1, once each");
    assert_eq!(ledger.rows_without_a_test(), Vec::<String>::new(), "a capability with no test is reported, never given a weaker one");
    assert_eq!(ledger.unresolved_tests(), Vec::<String>::new(), "capabilities.tsv names a test no source holds");
}

#[test]
fn a_ledger_that_misses_a_row_or_a_test_is_refused_and_a_complete_one_is_clean() {
    let violating = CapabilityLedger::parse("C1\tcapability\tmechanism\t-\t-\nC1\tagain\tmechanism\tpiperine-abi/contract::validate::no_such_test\t-\nC99\textra\tm\t-\t-\n");
    assert!(violating.identifier_faults().contains(&"no row for C2".to_string()));
    assert!(violating.identifier_faults().contains(&"C1 stands more than once".to_string()));
    assert!(violating.identifier_faults().contains(&"C99 is not a capability of the proposal".to_string()));
    assert_eq!(violating.rows_without_a_test(), ["C1".to_string(), "C99".to_string()]);
    assert_eq!(violating.unresolved_tests(), ["C1: piperine-abi/contract::validate::no_such_test".to_string()]);
    let clean = CapabilityLedger::parse("C1\tc\tm\tpiperine-abi/contract::validate::every_case_of_every_rule_is_refused_with_its_rule_entry_and_origin\t-\n");
    assert!(clean.rows_without_a_test().is_empty() && clean.unresolved_tests().is_empty());
    let rows: Vec<String> = CapabilityLedger::expected_identifiers().iter().map(|id| format!("{id}\tc\tm\ttest\t-")).collect();
    assert!(CapabilityLedger::parse(&rows.join("\n")).identifier_faults().is_empty());
}

#[test]
fn the_unimplemented_capability_names_its_gap() {
    let gaps = std::fs::read_to_string(SourceTree::workspace_root().join("GAPS.md")).expect("read GAPS.md");
    assert_eq!(CapabilityLedger::read().unimplemented_without_a_gap(&gaps), Vec::<String>::new(), "an unimplemented capability names a row of GAPS.md");
}

#[test]
fn a_ledger_whose_unimplemented_row_names_no_gap_is_refused() {
    let gaps = "| H19 | the overlay | Part VIII | M |\n";
    assert_eq!(CapabilityLedger::parse("S1\tc\tm\t-\t-\n").unimplemented_without_a_gap(gaps), ["S1".to_string()]);
    assert_eq!(CapabilityLedger::parse("S1\tc\tm\t-\tH99\n").unimplemented_without_a_gap(gaps), ["S1".to_string()]);
    assert!(CapabilityLedger::parse("S1\tc\tm\t-\tH19\n").unimplemented_without_a_gap(gaps).is_empty());
    assert!(CapabilityLedger::parse("S1\tc\tm\tpiperine-api/host::force::a_test\t-\n").unimplemented_without_a_gap(gaps).is_empty(), "a capability with a test is implemented");
}
