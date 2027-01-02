//! # piperine-api
//!
//! The host library (MD-20): it turns a project and a run request into a result. It prints
//! nothing and never exits; the command line (`piperine-cli`) is a shell over it, and the root
//! package `piperine` re-exports it.
//!
//! - [`failure`]: every way a request fails, typed, with what a host needs to report it.
//! - `circuit_report`: the faults of a circuit no value can cure, and how one is told.
//! - [`probe`]: what a table column shows.
//! - [`project`]: the package a command works on, its runs and the crate graph of a run.
//! - [`packages`]: the dependencies of a package added, removed, updated and listed.
//! - [`raw_file`]: a run's table as an ngspice raw plot and the file of it.
//! - [`plot`]: the geometry of a plot, as numbers.
//! - [`session`]: a run request from source to a bound circuit of the compiled design, and its run.
//! - [`run_status`]: where a run is while it goes, and how it went, as the line a person reads.
//! - [`fusion`]: whether a run is fused, why not, and what a session says of its fusion plan.
//! - [`outcome`]: what a run gives beside its table, in one value.
//! - [`gradients`]: the derivatives of a run's records and signals, and which params have any.
//! - [`statistics`]: how a transient's steps were spent.
//! - [`compile_timing`]: how long each stage of an open took: load, check, elaborate, plan, print, build, library, bind.
//! - [`run_timing`]: how long a transient's setup, steps and teardown took.
//! - [`table`]: the result of an analysis as columns of typed cells.
//! - `print_grid`: the rows of a `print_step` grid: the time of each and the tick it is compared as.
//! - [`fourier`]: the harmonics and the distortion of one signal over its last period.
//! - [`record`]: an `emit` record and its decoding.
//! - `external_records`: the records of an extern device, read by its descriptor and stamped where their commits come due.
//! - [`run_sink`]: what a host lends a run to observe it.
//! - `run_stack`: the stack a run works on, whatever thread asks for it, and the way back to the caller's for its sink.
//! - [`run_control`]: what a host says and hears when it runs a transient in pieces: states, waits, stops, instants.
//! - [`advanced`]: the bound circuit and the elaborated design, for a host that runs an analysis of its own.
//! - [`batch`]: sweeps, Monte Carlo runs and optimizations over one compiled design.
//! - [`compiled_design`]: a design built once that opens many sessions.
//! - [`cancel`]: how another thread asks a run or a batch to stop.
//! - [`host_value`]: a value a host gives a param or a port, of any kind.
//! - [`verdict`]: pass or fail of a run, from its `checks` records.
//! - [`request`]: a run request, read from a run table or from flags, validated.
//! - [`settings`]: the compiler settings a host reads from its environment.
//!
//! - [`composite`], [`number_cell`], [`leaf_input`]: the values a host reads and writes that are not one float: a composite
//!   cell, the wide numbers, one leaf of a composite param.
//! - [`params`], [`parameters`], [`param_text`], [`held`], [`pins`]: the host's table of params, the session parameters of a
//!   run, a param given as text, a param no pin holds, and where a written param lands.
//! - [`port_path`]: what the path of a port of a placed instance reads, the node or the net its placement connects.
//! - [`csv_table`], [`json_record`], [`render_number`], [`table_file`], [`record_file`]: the layouts of a table as CSV and of a record as
//!   JSON Lines, the one text of a cell, and the two files a run writes as it goes.
//! - [`leaf_encoding`]: the bytes one leaf of a composite pin holds for a value a host gives it.
//! - `given_part`: a part of a composite param a host gave, kept over the default the other parts follow.
//! - [`metadata`], [`noise`], [`recorder`], [`prelude`]: what a design declares, what a noise run names, the rows of a transient
//!   as it runs, and the names a host imports.
//!
//! Data path: `Project` → `RunSpec` → `CompiledDesign` → `Session` → `Table`, whose failures are a `Failure`.

#![deny(missing_docs)]

pub mod advanced;
pub mod batch;
pub mod cancel;
mod circuit_report;
pub mod compiled_design;
pub mod composite;
mod csv_table;
mod external_records;
mod given_part;
pub mod failure;
pub mod fourier;
pub mod fusion;
pub mod gradients;
mod held;
pub mod host_value;
mod pins;
mod print_grid;
pub mod prelude;
pub mod metadata;
pub mod noise;
pub mod number_cell;
pub mod outcome;
pub mod packages;
mod parameters;
pub mod leaf_encoding;
mod json_record;
pub mod param_text;
pub mod params;
pub mod plot;
mod port_path;
pub mod probe;
pub mod project;
pub mod raw_file;
pub mod record;
mod recorder;
mod record_file;
mod render_number;
pub mod request;
pub mod compile_timing;
pub mod run_control;
pub mod run_sink;
pub mod run_status;
mod run_stack;
pub mod run_timing;
pub mod session;
pub mod settings;
use session::{host, source};
pub mod statistics;
pub mod table;
mod table_file;
pub mod verdict;

pub use advanced::Advanced;
pub use piperine_transpile::{BuildStep, OwnLinkerReason};
pub use batch::{
    Batch, BatchOptions, BatchReport, BatchSink, CancelledBatch, CheckVerdict, Combine, CutPoint, Distribution, DrawOutcome, DrawResult, DrawScope, Method, MonteCarlo, MonteCarloReport, Objective,
    Optimize, OptimizeReport, OptimizeStop, PointResult, Spread, Sweep, SweepAxis, SweepReport, SweptReport, Unwatched, Vary,
};
pub use cancel::CancelToken;
pub use circuit_report::CircuitFaultText;
pub use piperine_plan::{CircuitFault, CircuitFaultKind};
pub use compiled_design::CompiledDesign;
pub use composite::{CellShape, CompositeCell, VariantShape};
pub use csv_table::CsvTable;
pub use json_record::JsonRecord;
pub use render_number::RenderNumber;
pub use run_status::{RunPhase, RunStatus, RunSummary};
pub use failure::{Code, Failure};
pub use fourier::{Fourier, FourierTable, Harmonic};
pub use gradients::{GradientAvailability, GradientEntry, Gradients, NoGradient, NoGradientReason};
pub use held::Held;
pub use host_value::HostValue;
pub use outcome::RunOutcome;
pub use piperine_language::types::LogicPattern;
pub use metadata::{AliasInfo, BranchInfo, CarrierInfo, DeclaredAlias, DocumentationInfo, DriveInfo, InstanceInfo, ItemInfo, Metadata, NodeInfo, OperatingPointVariableInfo, ParamInfo, ParamSource, PortInfo, SiteInfo, StreamInfo};
pub use plot::Plot;
pub use probe::{Column, Probe};
pub use project::{Checked, Project, Resolution};
pub use packages::{AddedDependency, DependencyTree, GitRef, LockChange, ManifestSource, Packages, TreeLine, TreeSource};
pub use raw_file::{RawDate, RawKind, RawPlot, RawVariable};
pub use record::{RecordField, Record, Streams, SweptPoint};
pub use run_control::{At, Instant, Progress, SessionState, Stop, StopReason, Wait};
pub use run_sink::{RunSink, Unobserved};
pub use request::{FastChoice, FourierRequest, OutputDestination, PlotTarget, RawFormat, RequestAnalysis, RequestGrid, RequestOverrides, RunSpec};
pub use compile_timing::{CompileStage, CompileTiming};
pub use run_timing::RunTiming;
pub use session::{SessionBuilt, ParamPath, ParamTarget, Session};
pub use settings::Settings;
pub use source::NodeSource;
pub use statistics::{FastPoints, FastReport, TransientStatistics};
pub use param_text::ParamText;
pub use given_part::GivenPart;
pub use params::{Changed, Derive, Params};
pub use piperine_solver::prelude::{CrossDirection, ParamValue};
pub use piperine_solver::protocol::SideAnalysisKind;
pub use piperine_ir::TypeFieldsForm;
/// What of a param's value selects its body (`ParamInfo::structure`).
pub use piperine_ir::ParamStructure;
pub use number_cell::{FloatCell, FloatFormat, NumberCell, WideCell};
pub use table::{Shown, TableCell, TableColumn, TableRows, TableRowsIterator, Table};
pub use verdict::{TargetMargin, Verdict};
