//! The source texts, designs and readers the test suites of `piperine-language` share, one type per concern. A dev-only
//! crate: no product crate depends on it, and no type is declared twice (`repeated_type_names` holds this crate too).
//!
//! - `pom`: `PomSource`, a design built from one source text, and the codes of its diagnostics; `lowering`:
//!   `LoweringCodes`, the codes of a lowering without the binding errors; `checked`: `CheckedSource`, a source run through
//!   the type checker; `elaboration` and `elaboration_forms`: the elaboration of a source to an IR and the reading of it.
//! - `buck`: `BuckSource`, the text of items of `examples/buck/src`; `generic_sources` and `nested_reach`: the sources
//!   of the generic and nested-reach tests.
//! - `fragments`: `FragmentSource`, a fragment of MSL wrapped into the smallest context that parses it; `prelude_design`:
//!   `PreludeDesign`, a design over the embedded standard library and the reads of its diagnostics; `refusals`:
//!   `ElaborationRefusals`, the codes and messages a source's elaboration refuses with.
//! - `observable_lines`: `ObservableLines`, the `observable` lines of a structural print set apart; `arena_paths`:
//!   `ArenaPaths`, a structural print with its references to the type arena named by their paths; `charge_locals`:
//!   `ChargeLocals`, a hand-built golden of a device with its charge held by the local its signal names.
//! - `source_rebuild`: `SourceRebuild`, the syntax tree of a source file rebuilt from its design.
//! - `implementations`: `ImplementationScan`, the scan of every declaration the impl index of a design replaces.
//! - `std_crate`: `StdCrate`, a standard library written in a test and a root crate over it.
//! - `twin`: `TwinSource`, a twin of `tests/e2e/twins/` loaded from disk.
//! - `gallery`: `GalleryText`, the gallery fences of Appendices D, E and F and the models each is assembled with.
//! - `book_assembly`: `BookAssembly`, the Book's source as one text, in the order of `docs/book/order.txt`.
//! - `spec_corpus` and `spec_tables`: the fenced blocks and the tables of the specification's markdown.
//!
//! Data path: `PomSource` (a design built from text) → `CheckedSource` (the same source type checked) → `Ir`.

#![deny(missing_docs)]

pub mod arena_paths;
pub mod book_assembly;
pub mod buck;
pub mod charge_locals;
pub mod checked;
pub mod elaboration;
pub mod elaboration_forms;
pub mod fragments;
pub mod gallery;
pub mod generic_sources;
pub mod implementations;
pub mod lowering;
pub mod nested_reach;
pub mod observable_lines;
pub mod pom;
pub mod prelude_design;
pub mod refusals;
pub mod source_rebuild;
pub mod std_crate;
pub mod spec_corpus;
pub mod spec_tables;
pub mod twin;
