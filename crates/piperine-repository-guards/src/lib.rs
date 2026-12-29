//! The guards over the repository itself, and the scan they share.
//!
//! This crate is test-only and depends on no other crate of the workspace, so a guard cannot be
//! satisfied by the code it judges. It reads the Rust sources as text and as syntax:
//!
//! - `source_tree`: every `.rs` file of the workspace, parsed once and marked product or test code;
//! - `module_declaration`: the `mod x;` and `#[path]` declarations that connect one file to the next;
//! - `item_scan`: one `ScannedItem` per file, module, type, field, variant, `impl`, method,
//!   function, lint attribute and `unwrap`/`expect` call;
//! - `scan_visitor`: the walk over one file's syntax that produces those items;
//! - `feature_file`, `cargo_command`, `test_targets`, `proof_ledger`: the proofs of every feature
//!   folder read and checked against the tests that exist;
//! - `allowance`, `ownership_rules`, `structure_rules`: the ratchet guards, their allowance files
//!   and the rules they judge;
//! - `naming_rules`, `rename_map`, `documentation_rules`: the glossary, the dictionary, the map of names to rename
//!   and the doc-comment rules;
//! - `abi_citations`: the citations of the device ABI specification, the retired document that nothing may cite, and the
//!   map from its sections to the specification's;
//! - `renamed_names`: a source file cut into code, comments and literals, and the retired names a comment still spells;
//! - `refusal_forms`: the forms of the front end's refusal table that no source raises;
//! - `seam_rules`: the retired names of the owner-to-sub-solver seam and the integers its traits no longer take;
//! - `member_paths`: the members each workspace type declares, and the `Type::member` paths of comments that name none;
//! - `spice_notice`: the notice of the SPICE model library, its header and its sentence;
//! - `suite_census`, `worklist`, `worklist_rules`, `unnamed_tests`: the census of the suite and the
//!   inventories that tasks give verdicts to;
//! - `repoint`: the rewrite that keeps those proofs true while tests move, merge and are removed.
//!
//! Data path: `SourceTree` → `ItemScan` → a rule's `Findings` → the allowance's verdict (`AllowanceVerdict`).
#![deny(missing_docs)]

mod abi_citations;
mod allowance;
mod cargo_command;
mod documentation_rules;
mod feature_file;
mod item_scan;
mod member_paths;
mod module_declaration;
mod naming_rules;
mod ownership_rules;
mod proof_ledger;
mod refusal_forms;
mod renamed_names;
mod rename_map;
mod repoint;
mod scan_visitor;
mod seam_rules;
mod source_tree;
mod spice_notice;
mod suite_census;
mod structure_rules;
mod test_targets;
mod unnamed_tests;
mod worklist;
mod worklist_rules;

pub use abi_citations::{AbiCiteRules, AbiSections, CitingFile, SectionMap};
pub use member_paths::DeclaredMembers;
pub use item_scan::{FreeFunctionPermit, ScannedKind, ItemScan, CodeOrigin, ScannedItem};
pub use module_declaration::ModuleDeclaration;
pub use source_tree::{RustSource, SourceTree};
pub use spice_notice::{SpiceNoticeRules, SpiceSource};
pub use cargo_command::{CargoCommandLine, CargoTestCommand};
pub use feature_file::{CheckLine, FeatureFile, LoneProofLine, ProofLine, RunLine};
pub use proof_ledger::{DanglingReference, ProofLedger};
pub use repoint::{RepointMap, RepointRow, Repointer, RetiredRow, TestReference};
pub use test_targets::{PackageTests, TestTarget, TestTargets};
pub use allowance::{Allowance, Findings, AllowanceVerdict};
pub use ownership_rules::OwnershipRules;
pub use refusal_forms::RefusalForms;
pub use seam_rules::SeamRules;
pub use structure_rules::StructureRules;
pub use documentation_rules::DocumentationRules;
pub use naming_rules::{Dictionary, Glossary, NameWords, NamingRules};
pub use rename_map::{RenameMap, RenameRow};
pub use renamed_names::{RenamedNames, SegmentKind, SourceSegment, SourceSegments};
pub use suite_census::{CrateCensus, SuiteCensus};
pub use worklist::Worklist;
pub use worklist_rules::WorklistRules;
pub use unnamed_tests::UnnamedTests;
