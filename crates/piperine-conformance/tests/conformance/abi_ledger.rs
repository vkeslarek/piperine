//! The ledger of the device ABI held to `docs/abi/`: every numbered paragraph has a row, and every row a proof that exists: a check of the kit and the device
//! that breaks it for what a producer must do, a test of the solvers or of `piperine-abi` for what a caller must do.

use piperine_conformance::abi_inventory::AbiInventory;
use piperine_conformance::ledger::{LedgerKind, LedgerProof, LedgerRow, RuleLedger};

use crate::ledger::WorkspaceProofs;

/// Readings of the rows of the ABI's table.
struct AbiRows;

impl AbiRows {
    /// The packages that call a device: a caller's row is proven by a test of one of them.
    const CALLERS: &[&str] = &["piperine-abi", "piperine-solver", "piperine-analog-solver", "piperine-digital-solver", "piperine-transpile", "piperine-mcu"];

    /// Whether `row` cites a test of a package that calls devices.
    fn is_proven_by_a_caller(row: &LedgerRow) -> bool {
        row.proofs().iter().any(|proof| matches!(proof, LedgerProof::Test { package, .. } if AbiRows::CALLERS.contains(&package.as_str())))
    }
}

#[test]
fn every_paragraph_of_the_abi_is_accounted_for() {
    WorkspaceProofs::hold(&RuleLedger::of_workspace(LedgerKind::Abi), &AbiInventory::of_workspace());
}

#[test]
fn the_table_of_the_abi_is_filled() {
    let ledger = RuleLedger::of_workspace(LedgerKind::Abi);
    assert!(!ledger.tables().is_empty() && ledger.tables().iter().all(|table| table.filled));
}

#[test]
fn a_planted_paragraph_with_no_row_is_named() {
    let table = "# filled\n8.4\tcaller\t0\ttest:a/b::c\t-\t\n";
    let ledger = RuleLedger::of_texts(&[("abi", table)]);
    let planted = AbiInventory::of_texts(&[("part.md", "### 8.4 `evaluate`\ntext\n**8.9** A planted rule.\n")]);
    assert_eq!(ledger.coverage_faults(&planted), ["part.md:3: item `8.9` has no ledger row"]);
}

#[test]
fn every_row_of_a_caller_cites_a_test_of_one() {
    let ledger = RuleLedger::of_workspace(LedgerKind::Abi);
    let rows = ledger.tables().iter().flat_map(|table| &table.rows).filter(|row| row.class == "caller");
    let unproven: Vec<&str> = rows.filter(|row| !AbiRows::is_proven_by_a_caller(row)).map(|row| row.item.as_str()).collect();
    assert!(unproven.is_empty(), "no test of a caller is cited by {}", unproven.join(", "));
}
