//! # piperine-api
//!
//! The host library (MD-20): it turns a project and a run request into a result. It prints
//! nothing and never exits; the command line (`piperine-cli`) is a shell over it, and the root
//! package `piperine` re-exports it.
//!
//! - [`failure`]: every way a request fails, typed, with what a host needs to report it.
//! - [`backend`]: which backend runs a design, and the order of the places that may name it.
//! - [`probe`]: what a table column shows.
//! - [`project`]: the package a command works on, its runs and the crate graph of a run.
//! - [`plot`]: the geometry of a plot, as numbers.
//! - [`session`]: a run request from source to a circuit bound on a backend, and its run.
//! - [`statistics`]: how a transient's steps were spent.
//! - [`table`]: the result of an analysis as columns of typed cells.
//! - [`record`]: an `emit` record, its decoding, and where a session hands it.
//! - [`verdict`]: pass or fail of a run, from its `checks` records.
//! - [`request`]: a run request, read from a run table or from flags, validated.
//! - [`settings`]: the one runtime selection of a backend and the compiler settings.
//!
//! - [`composite`], [`number_cell`], [`leaf_input`]: the values a host reads and writes that are not one float: a composite
//!   cell, the wide numbers, one leaf of a composite param.
//! - [`params`], [`parameters`], [`param_text`], [`held`], [`pins`]: the host's table of params, the session parameters of a
//!   run, a param given as text, a param no pin holds, and where a written param lands.
//! - [`metadata`], [`noise`], [`recorder`], [`prelude`]: what a design declares, what a noise run names, the rows of a transient
//!   as it runs, and the names a host imports.
//!
//! Data path: `ApiProject` → `RunSpec` → `Session` → `Table`, whose failures are a `Failure`.

#![deny(missing_docs)]

pub mod backend;
pub mod composite;
pub mod failure;
mod held;
mod pins;
pub mod prelude;
pub mod metadata;
pub mod noise;
pub mod number_cell;
mod parameters;
pub mod leaf_input;
pub mod param_text;
pub mod params;
pub mod plot;
pub mod probe;
pub mod project;
pub mod record;
mod recorder;
pub mod request;
pub mod session;
pub mod settings;
use session::{host, source};
pub mod statistics;
pub mod table;
pub mod verdict;

pub use backend::Backend;
pub use composite::{CellShape, CompositeCell, VariantShape};
pub use failure::Failure;
pub use held::ApiHeld;
pub use piperine_language::types::LogicPattern;
pub use metadata::{AliasDeclaration, AliasInfo, Metadata, ParamInfo, ParamSource, PortInfo, StreamInfo};
pub use plot::Plot;
pub use probe::{Column, Probe};
pub use project::{Checked, ApiProject};
pub use record::{ApiRecordField, Record, RecordSink, Streams};
pub use request::{RequestAnalysis, RequestGrid, RequestOverrides, RunSpec};
pub use session::{SessionBuilt, ParamPath, ParamTarget, Session};
pub use settings::{RuntimeSelection, SelectionError, Settings};
pub use source::NodeSource;
pub use statistics::TransientStatistics;
pub use leaf_input::LeafInput;
pub use param_text::ParamText;
pub use params::{Changed, Derive, Params};
pub use piperine_solver::prelude::ParamValue;
pub use piperine_solver::protocol::SideAnalysisKind;
pub use piperine_ir::TypeFieldsForm;
pub use number_cell::{FloatCell, FloatFormat, NumberCell, WideCell};
pub use table::{TableCell, Table};
pub use verdict::ApiVerdict;
