//! The parity and test-support harness. Its core is the M1 parity check: ngspice is run at test time on `tests/e2e/twins/*.cir`
//! and the MSL twins of those fixtures are compared against it under one tolerance contract. The library serves the
//! integration targets of this crate and, for part of it, those of the host and transpiler crates.
//!
//! - Parity: `ngspice` (locating and running it), `golden` (what one run produced), `corpus` (where the twins live), `contract`
//!   (the tolerance contracts), `observed_variable` (the named `let` a comparison reads), `deviation`, `operating_point`, `waveform`, `scratch`, `scenario`.
//! - Running a design: `bench`, `host` (a twin run as a user runs it),
//!   `spice` (the matrices of the SPICE model library and the walker that runs them), `source` (the model-file runners), `digital_cases` and `digital_session` (the digital bench's designs and one run of them), `project`, `buck_fixture`, `probe`, `mixed_design`, `fused_run` (the same design run fused and unfused), `compiled` (one body compiled and
//!   called through the ABI).
//! - Shared by other crates' tests: `compile_cache` (the one compile cache of a test run), `panic_message`, `tree_copy`,
//!   `table_columns`, `table_listing` (a design's table file as text), `sinks` (the record sinks), `deep_stack` (the thread of a test whose
//!   design is set up by a long computation), `observed_variable`, `marginal_cost` (the
//!   marginal rule the compile bench and the scale spike judge a series by).
//!
//! Data path: `Twin` → `NgspiceReference` (the golden) → `Deviation` from the `ToleranceContract`.

#![deny(missing_docs)]

pub mod bench;
pub mod buck_fixture;
pub mod compile_cache;
pub mod compiled;
pub mod contract;
pub mod tree_copy;
pub mod corpus;
pub mod deep_stack;
pub mod deviation;
pub mod digital_cases;
pub mod digital_session;
pub mod fused_run;
pub mod marginal_cost;
pub mod golden;
pub mod host;
pub mod mixed_design;
pub mod ngspice;
pub mod observed_variable;
pub mod panic_message;
pub mod operating_point;
pub mod probe;
pub mod project;
pub mod scenario;
pub mod scratch;
pub mod source;
pub mod sinks;
pub mod spice;
pub mod table_columns;
pub mod table_listing;
pub mod waveform;
