//! The conformance suite of the MSL specification: every rule of `docs/spec/` has a row in a ledger, and every row a proof that exists.
//!
//! - Reading the specification: `inventory` (the rules, notes, codes and walkthrough rows of the text, each with a fingerprint) and `abi_inventory`
//!   (the numbered paragraphs of `docs/abi/`).
//! - Holding the proofs: `ledger` (the tables of `ledger/` and the faults of their rows).
//! - Cases written in MSL: `case_file` (a file of `cases/` and its header) and `case_runner` (the file checked or run against that header);
//!   `run_expectation` (what must be so of a run: its checks) and `run_claim` (the cells of its table and the records it wrote).
//! - What the suite found: `findings` (the sorted list of findings, each with its repair or its owner).
//! - What the suite costs: `suite_designs` (the one way to the compiler, and the count of what is compiled).
//! - Cases made from the specification's own tables: `placement`, `signatures` and `expressions`.
//! - A second opinion on the discrete side: `change_list` (what a net did, live or recorded).
//!
//! Data path: `SpecInventory` → `RuleLedger` (its rows cite a `CaseFile`) → `CaseRunner` → `CaseVerdict`.

#![deny(missing_docs)]

pub mod abi_inventory;
pub mod case_file;
pub mod case_runner;
pub mod change_list;
pub mod expressions;
pub mod findings;
pub mod inventory;
pub mod ledger;
pub mod placement;
pub mod run_claim;
pub mod run_expectation;
pub mod signatures;
pub mod suite_designs;
