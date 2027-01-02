//! `RunSpec`: one validated run request, whether a `[run.<name>]` table of `Piperine.toml` or
//! the flags of the command line spelled it. Every fault is a
//! `P0010`: at the span of the key, the value or the run's name when the manifest gave it, with
//! no span when a flag did.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use piperine_ir::Ir;
use piperine_language::msl::Span;
use piperine_solver::prelude::{Seconds, TransientAnalysisOptions};
use toml::de::DeTable;

mod batch_keys;
mod grid;
mod options;
mod overrides;
mod plot_target;
mod output_destination;
mod point_limit;
mod raw_format;
mod rules;
mod run_table;

pub use grid::RequestGrid;
pub(crate) use options::FastStepRange;
pub use options::{FastChoice, RequestOptions};
pub use overrides::RequestOverrides;
pub use plot_target::PlotTarget;
pub use output_destination::OutputDestination;
pub(crate) use point_limit::PointLimit;
pub use raw_format::RawFormat;

use batch_keys::BatchKeys;
use crate::batch::{MonteCarlo, Optimize, Sweep};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::session::ParamTarget;
use crate::statistics::FastReport;

/// The analysis of a run, with the numbers it reads.
#[derive(Debug, Clone, PartialEq)]
pub enum RequestAnalysis {
    /// The operating point.
    Op,
    /// A DC sweep: the param `sweep` at `from + k*step` while not past `to`.
    Dc {
        /// Parameter path to sweep.
        sweep: String,
        /// Initial parameter value.
        from: f64,
        /// Sweep limit.
        to: f64,
        /// Increment between parameter values.
        step: f64,
    },
    /// A small-signal sweep from `from` to `to` hertz.
    Ac {
        /// Starting frequency in hertz.
        from: f64,
        /// Final frequency in hertz.
        to: f64,
        /// Spacing of frequencies in the sweep.
        grid: RequestGrid,
    },
    /// A transient to `stop`; `from` is the first time the result keeps (ngspice's `tstart`).
    Transient {
        /// End time in seconds.
        stop: f64,
        /// Maximum solver step in seconds, if specified.
        max_step: Option<f64>,
        /// Output sampling interval in seconds, if specified.
        print_step: Option<f64>,
        /// Earliest time retained in the result, if specified.
        from: Option<f64>,
    },
    /// The DC transfer function (ngspice `.tf`) from the instance `input` to the node `output`.
    Tf {
        /// Path of the instance that excites.
        input: String,
        /// Path of the output node.
        output: String,
    },
    /// The poles and zeros (ngspice `.pz`) of the transfer from the instance `input` to the node `output`.
    Pz {
        /// Path of the instance that excites.
        input: String,
        /// Path of the output node.
        output: String,
    },
    /// The DC sensitivity (ngspice `.sens`) of the printed signals with respect to each param of `wrt`.
    Sensitivity {
        /// Parameter paths to differentiate against.
        with_respect_to: Vec<String>,
    },
    /// The noise analysis: the density of `output` from `from` to `to` hertz; with `input`, also
    /// referred to that source instance.
    Noise {
        /// Output whose noise density is measured.
        output: String,
        /// Input source for input-referred noise, if requested.
        input: Option<String>,
        /// Starting frequency in hertz.
        from: f64,
        /// Final frequency in hertz.
        to: f64,
        /// Spacing of frequencies in the sweep.
        grid: RequestGrid,
    },
    /// The periodic steady state of a circuit driven with period `period`; the orbit starts at
    /// `tstab` (a transient of that length comes first). `max_step` bounds the steps of a shot.
    Pss {
        /// Period of the circuit's drive in seconds.
        period: f64,
        /// Initial transient duration in seconds before shooting.
        tstab: f64,
        /// Maximum step of a shot in seconds, if specified.
        max_step: Option<f64>,
        /// Output sampling interval in seconds, if specified.
        print_step: Option<f64>,
    },
    /// `sp`: the scattering matrix between `ports` over a frequency sweep.
    Sp {
        /// Path of the node of each port, in the order the matrix numbers them from 1.
        ports: Vec<String>,
        /// Reference impedance of each port in ohms, one for each of `ports`.
        z0: Vec<f64>,
        /// Starting frequency in hertz.
        from: f64,
        /// Final frequency in hertz.
        to: f64,
        /// Spacing of frequencies in the sweep.
        grid: RequestGrid,
    },
}

/// What the first column of an analysis's result is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResultAxis {
    /// None: an operating point, whose one row has no scale.
    Point,
    /// The swept param.
    Swept,
    /// The time.
    Time,
    /// The frequency, on a logarithmic axis with `log`; with `phasors` each signal is a magnitude and a phase.
    Frequency {
        /// Whether the grid is per decade.
        log: bool,
        /// Whether each signal is complex.
        phasors: bool,
    },
    /// No scale: the table is a list of named values.
    Values,
}

/// Why the ends of a sweep are refused.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RangeFault {
    /// The key at fault.
    pub(crate) key: &'static str,
    /// What the refusal says.
    pub(crate) message: String,
    /// The label under the key where the request writes one.
    pub(crate) label: &'static str,
}

/// The `fourier` and `harmonics` keys of a run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FourierRequest {
    /// The fundamental frequency in hertz.
    pub fundamental: f64,
    /// How many harmonics the table has, the fundamental counted.
    pub harmonics: u32,
}

impl FourierRequest {
    /// The harmonics of a run that gives no `harmonics`.
    pub const DEFAULT_HARMONICS: u32 = 9;
    /// The most harmonics a table has: the last its grid of points resolves.
    pub const MOST_HARMONICS: u32 = 99;

    /// The default harmonics of `fundamental` hertz.
    pub fn new(fundamental: f64) -> FourierRequest {
        FourierRequest { fundamental, harmonics: FourierRequest::DEFAULT_HARMONICS }
    }
}

impl RequestAnalysis {
    /// The ten names a user writes, in the order they are listed.
    pub const NAMES: [&'static str; 10] = ["op", "dc", "ac", "transient", "tf", "pz", "sens", "pss", "noise", "sp"];

    /// The names as a fault lists them: each in backquotes, comma separated.
    fn listed() -> String {
        RequestAnalysis::NAMES.map(|name| format!("`{name}`")).join(", ")
    }

    /// The analyses whose result has derivatives to give (`gradients`).
    pub(crate) const GIVE_GRADIENTS: [&'static str; 3] = ["op", "dc", "transient"];

    /// Whether a run of this analysis gives gradients.
    pub(crate) fn gives_gradients(&self) -> bool {
        RequestAnalysis::GIVE_GRADIENTS.contains(&self.name())
    }

    /// Whether the table of a run is a list of signals, which `print` names and the top's defaults fill.
    pub(crate) fn prints_signals(&self) -> bool {
        !matches!(self, RequestAnalysis::Tf { .. } | RequestAnalysis::Pz { .. } | RequestAnalysis::Sp { .. })
    }

    /// What the first column of the result is, which a raw file and a plot lay it out by.
    pub(crate) fn axis(&self) -> ResultAxis {
        match self {
            RequestAnalysis::Op => ResultAxis::Point,
            RequestAnalysis::Dc { .. } => ResultAxis::Swept,
            RequestAnalysis::Transient { .. } | RequestAnalysis::Pss { .. } => ResultAxis::Time,
            RequestAnalysis::Ac { grid, .. } => ResultAxis::Frequency { log: matches!(grid, RequestGrid::PerDecade(_)), phasors: true },
            RequestAnalysis::Noise { grid, .. } => ResultAxis::Frequency { log: matches!(grid, RequestGrid::PerDecade(_)), phasors: false },
            RequestAnalysis::Tf { .. } | RequestAnalysis::Pz { .. } | RequestAnalysis::Sensitivity { .. } | RequestAnalysis::Sp { .. } => ResultAxis::Values,
        }
    }

    /// The rules of the ends of a sweep, the same for a request read from a project and one a host wrote itself: ends that are
    /// finite numbers; for a `dc` sweep a step that is not 0, points toward `to` and gives no more points than the limit; for a
    /// sweep over frequency a `from` greater than 0, a `to` not under it and a grid with no more frequencies than the limit.
    pub(crate) fn checked(&self) -> Result<(), RangeFault> {
        let fault = |key: &'static str, message: String, label: &'static str| Err(RangeFault { key, message, label });
        let (from, to, grid) = match self {
            RequestAnalysis::Dc { from, to, .. } => (*from, *to, None),
            RequestAnalysis::Ac { from, to, grid } | RequestAnalysis::Noise { from, to, grid, .. } | RequestAnalysis::Sp { from, to, grid, .. } => (*from, *to, Some(*grid)),
            _ => return Ok(()),
        };
        if let Some((key, value)) = [("from", from), ("to", to)].into_iter().find(|(_, value)| !value.is_finite()) {
            return fault(key, format!("`{key}` must be a finite number, found {value}"), "not finite");
        }
        if let RequestAnalysis::Dc { step, .. } = self {
            return match PointLimit::sweep(from, to, *step) {
                Ok(_) => Ok(()),
                Err(sweep) => fault("step", sweep.message().to_string(), sweep.label()),
            };
        }
        if !(from > 0.0) {
            return fault("from", format!("`from` must be greater than 0, found {from}"), "not greater than 0");
        }
        if to < from {
            return fault("to", format!("`to` ({to}) is less than `from` ({from})"), "less than `from`");
        }
        if let Some(grid) = grid
            && PointLimit::frequencies(grid, from, to).is_none()
        {
            let (key, count) = match grid {
                RequestGrid::PerDecade(count) => ("per_decade", count),
                RequestGrid::Points(count) => ("points", count),
            };
            return fault(key, format!("`{key}` {count} from {from} to {to} hertz gives more than {} frequencies", PointLimit::MOST), "too many frequencies");
        }
        Ok(())
    }

    /// The name a user writes.
    pub fn name(&self) -> &'static str {
        match self {
            RequestAnalysis::Op => "op",
            RequestAnalysis::Dc { .. } => "dc",
            RequestAnalysis::Ac { .. } => "ac",
            RequestAnalysis::Transient { .. } => "transient",
            RequestAnalysis::Tf { .. } => "tf",
            RequestAnalysis::Pz { .. } => "pz",
            RequestAnalysis::Sensitivity { .. } => "sens",
            RequestAnalysis::Pss { .. } => "pss",
            RequestAnalysis::Noise { .. } => "noise",
            RequestAnalysis::Sp { .. } => "sp",
        }
    }

    /// Whether the analysis solves points one after another, whose rows a stopped run keeps. A transient is one, and is
    /// suspended rather than ended.
    pub(crate) fn has_points(&self) -> bool {
        match self {
            RequestAnalysis::Dc { .. } | RequestAnalysis::Ac { .. } | RequestAnalysis::Noise { .. } | RequestAnalysis::Sp { .. } | RequestAnalysis::Transient { .. } | RequestAnalysis::Pss { .. } => true,
            RequestAnalysis::Op | RequestAnalysis::Tf { .. } | RequestAnalysis::Pz { .. } | RequestAnalysis::Sensitivity { .. } => false,
        }
    }
}

/// One run request, validated.
#[derive(Debug, Clone, PartialEq)]
pub struct RunSpec {
    /// Name of the run.
    pub name: String,
    /// Bench source path, when specified.
    pub bench: Option<PathBuf>,
    /// Top design name, when specified.
    pub top: Option<String>,
    /// Analysis and its validated arguments.
    pub analysis: RequestAnalysis,
    /// Signal entries to include in the result table.
    pub print: Vec<String>,
    /// Record streams to deliver to the host.
    pub streams: Vec<String>,
    /// Parameter assignments, applied in order: a real is the number itself, any other value is read by the param's type when
    /// the session opens (`RequestOverrides::params`).
    pub params: Vec<(String, HostValue)>,
    /// Destination for the result table as CSV, if requested.
    pub csv: Option<PathBuf>,
    /// Destination for emitted records, if requested.
    pub records: Option<PathBuf>,
    /// Destination for the plot, if requested: the path as written, `-` for the terminal (`RunSpec::plot_target`).
    pub plot: Option<PathBuf>,
    /// Destination for the result as an ngspice raw file, if requested.
    pub raw: Option<PathBuf>,
    /// The form of the raw file.
    pub raw_format: RawFormat,
    /// Whether the terminal shows the passing `checks` records too.
    pub all_checks: bool,
    /// The params to differentiate by (`gradients`), in order; empty for a run with no gradient.
    pub gradients: Vec<String>,
    /// The params this session gives no gradient (`exclude_gradients`).
    pub exclude_gradients: Vec<String>,
    /// The session options, read for every analysis.
    pub options: RequestOptions,
    /// The Fourier table asked of each printed analog signal of a transient or a periodic run.
    pub fourier: Option<FourierRequest>,
    /// The sweep of a batch over this request; `None` for one run. A session refuses a request that has it (`Batch::run`).
    pub sweep: Option<Sweep>,
    /// The Monte Carlo run of a batch over this request.
    pub monte_carlo: Option<MonteCarlo>,
    /// The optimization of a batch over this request.
    pub optimize: Option<Optimize>,
    /// How many points of a batch run at once. `None` is one for each core, and one alone for a design that places an
    /// `extern "cosim"` device, whose firmware's mutable `static`s every session of the process shares (`BatchOptions::jobs`).
    pub jobs: Option<usize>,
    /// What spelled the request, kept so that flags can be merged and validated again.
    keys: Keys,
    /// The manifest the keys were read from; `None` for a request made from flags.
    source: Option<RequestSource>,
}

impl RunSpec {
    /// The fast step of the run, seconds; `None` for a normal run and for any analysis but a transient.
    pub fn fast_step(&self) -> Option<f64> {
        match self.analysis {
            RequestAnalysis::Transient { stop, .. } => self.options.fast_step_for(stop),
            _ => None,
        }
    }

    /// The line that says what runs on the top `top`: `run <name>: <analysis>, top <top>`, and for a fast run its fast
    /// step.
    pub fn heading(&self, top: &str) -> String {
        let fast = self.fast_step().map(|step| format!(", {}", FastReport::label(step))).unwrap_or_default();
        format!("run {}: {}, top {top}{fast}", self.name, self.analysis.name())
    }

    /// This request as `choice` asks its speed; `P0010`, naming the key, where no fast run is (§17.2).
    pub fn with_fast(&self, choice: FastChoice) -> Result<RunSpec, Failure> {
        let mut spec = self.clone();
        let (key, fast, fast_step) = match choice {
            FastChoice::Off => ("fast", None, None),
            FastChoice::On => ("fast", Some(true), None),
            FastChoice::Step(step) => ("fast_step", None, Some(step)),
        };
        (spec.options.fast, spec.options.fast_step) = (fast, fast_step);
        if choice == FastChoice::Off {
            return Ok(spec);
        }
        let refused = |why: String| Failure::Host { code: "P0010", message: format!("run `{}`: {why}", self.name) };
        let RequestAnalysis::Transient { stop, max_step, .. } = self.analysis else {
            return Err(refused(format!("`{key}` is a key of a transient, and this run is a `{}`", self.analysis.name())));
        };
        if !self.gradients.is_empty() {
            return Err(refused(format!("`{key}` does not go with `gradients`")));
        }
        let tick = self.options.resolution.unwrap_or(TransientAnalysisOptions::SMALLEST_STEP);
        if let Some(step) = spec.fast_step()
            && let Some(why) = FastStepRange::new(stop, max_step, self.options.dt_min, tick).refusal(step)
        {
            return Err(refused(format!("the fast step of `{key}` is {step}, {why}", step = Seconds(step))));
        }
        Ok(spec)
    }
}

/// The manifest a request was read from: where a `P0010` points.
#[derive(Debug, Clone, PartialEq)]
struct RequestSource {
    file: PathBuf,
    text: String,
}

/// A value and where the manifest wrote it (`None` when a flag gave it).
#[derive(Debug, Clone, PartialEq)]
struct RequestGiven<T> {
    value: T,
    at: Option<Span>,
}

impl<T> RequestGiven<T> {
    /// A value a flag gave: no span.
    fn flag(value: T) -> RequestGiven<T> {
        RequestGiven { value, at: None }
    }
}

/// Every key of a run as given, before the rules of an analysis are applied.
#[derive(Debug, Clone, Default, PartialEq)]
struct Keys {
    /// Where the manifest wrote the name of the run.
    name_at: Option<Span>,
    /// The values, each in the field of its key.
    values: RequestOverrides,
    /// The keys given, each with where the manifest wrote its value (`None` when a flag gave it).
    given: BTreeMap<&'static str, Option<Span>>,
    /// The batch keys of the run table, typed as they were read.
    batch: BatchKeys,
}

impl Keys {
    /// The span of a key, if the manifest wrote it.
    fn at(&self, key: &str) -> Option<Span> {
        self.given.get(key).copied().flatten()
    }

    /// Whether the key is given.
    fn has(&self, key: &str) -> bool {
        self.given.contains_key(key)
    }
}

/// The names `simparam` may not set: each has its own key (a solver option or the temperatures).
const OPTION_NAMES: [&str; 8] = ["reltol", "abstol", "vntol", "trtol", "temp", "resolution", "ttol", "dt_min"];

/// The lowest temperature, degrees Celsius: `temp` must be above it.
const ABSOLUTE_ZERO: f64 = -273.15;

/// The keys of a run table, in the order of the request spec, then the session options of
/// a session.
const RUN_KEYS: [&str; 53] = [
    "bench", "top", "analysis", "stop", "max_step", "print_step", "sweep", "from", "to", "step", "per_decade", "points", "print", "streams",
    "params", "csv", "records", "plot", "raw", "raw_format", "all_checks", "reltol", "abstol", "vntol", "trtol", "temp", "resolution", "maxrounds",
    "maxmicro", "nodeset", "max_steps", "ttol", "dt_min", "fast", "fast_step", "input", "output", "wrt", "period", "tstab", "simparam",
    "ports", "z0", "fourier", "harmonics", "sweeps", "mc", "vary", "optimize", "jobs", "gradients", "exclude_gradients", "threads",
];

/// The keys whose meaning belongs to an analysis; each analysis reads the ones `reads` lists.
const ANALYSIS_KEYS: [&str; 20] = ["fast", "fast_step", "stop", "max_step", "print_step", "sweep", "from", "to", "step", "per_decade", "points", "plot", "input", "output", "wrt", "period", "tstab", "ports", "z0", "gradients"];

impl RunSpec {
    /// The params the run differentiates by, as written: those of `wrt` for a `sens` run, else those of `gradients`.
    pub(crate) fn differentiated(&self) -> &[String] {
        match &self.analysis {
            RequestAnalysis::Sensitivity { with_respect_to } => with_respect_to,
            _ => &self.gradients,
        }
    }

    /// Every `[run.<name>]` of the manifest `text` (the content of `file`), in source order. A
    /// manifest with no `run` table has no run. Every fault of every run is returned.
    pub fn read(text: &str, file: &Path) -> Result<Vec<RunSpec>, Vec<Failure>> {
        let source = RequestSource { file: file.to_path_buf(), text: text.to_string() };
        let table = match DeTable::parse(text) {
            Ok(table) => table,
            Err(e) => {
                let range = e.span().unwrap_or(0..0);
                let span = Span::new(range.start, range.end.max(range.start + 1).min(text.len().max(range.start)));
                return Err(vec![source.fault(Some(span), format!("the manifest is not valid TOML: {}", e.message()), "not valid TOML")]);
            }
        };
        let Some(run) = table.get_ref().get("run") else { return Ok(Vec::new()) };
        let Some(runs) = run.get_ref().as_table() else {
            return Err(vec![source.fault(Some(Keys::span_of(run)), "`run` must be a table of runs, `[run.<name>]`".into(), "expected a table")]);
        };
        let (mut specs, mut faults) = (Vec::new(), Vec::new());
        for (name, value) in Keys::entries(runs) {
            match source.run(name, value) {
                Ok(spec) => specs.push(spec),
                Err(mut more) => faults.append(&mut more),
            }
        }
        if faults.is_empty() { Ok(specs) } else { Err(faults) }
    }

    /// The entries that name a node the solver works on, each after the key that holds it: the `output` of a transfer or a noise run,
    /// the `ports` of a scattering one and the nodes of the `nodeset`. Those of `print` are read from the solution and change nothing.
    pub(crate) fn named_nodes(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let (output, ports): (Option<&String>, &[String]) = match &self.analysis {
            RequestAnalysis::Tf { output, .. } | RequestAnalysis::Pz { output, .. } | RequestAnalysis::Noise { output, .. } => (Some(output), &[]),
            RequestAnalysis::Sp { ports, .. } => (None, ports.as_slice()),
            RequestAnalysis::Op | RequestAnalysis::Dc { .. } | RequestAnalysis::Ac { .. } | RequestAnalysis::Transient { .. } | RequestAnalysis::Sensitivity { .. } | RequestAnalysis::Pss { .. } => (None, &[]),
        };
        let measured = output.into_iter().map(|entry| ("output", entry.as_str())).chain(ports.iter().map(|entry| ("ports", entry.as_str())));
        measured.chain(self.options.nodeset.iter().map(|(entry, _)| ("nodeset", entry.as_str())))
    }

    /// A request made from flags alone: a lone file's run, named `name`.
    pub fn from_flags(name: &str, overrides: &RequestOverrides) -> Result<RunSpec, Failure> {
        let keys = Keys::default().with(overrides);
        keys.spec(name.to_string(), None)?.with_whole_batch()
    }

    /// This request with `overrides` applied (a flag over the key it shares), validated again.
    pub fn merged(&self, overrides: &RequestOverrides) -> Result<RunSpec, Failure> {
        let keys = self.keys.clone().with(overrides);
        keys.spec(self.name.clone(), self.source.clone())?.with_whole_batch()
    }

    /// This request with `values` added to its params, validated again. `design` says which param each path names (`r1.r`,
    /// `Top.r1.r`; `r`, `Top.r`), so a value takes the place of all the request gave the same param, however it wrote it. A value
    /// of a whole composite param replaces its leaves; a value of one leaf is written after the whole. Everything else is as it
    /// was, the host's own options included. `E0801` for a value that names no param of `design`.
    pub fn with_values(&self, design: &CompiledDesign, values: &[(String, HostValue)]) -> Result<RunSpec, Failure> {
        self.with_values_in(design.ir(), values)
    }

    /// [`RunSpec::with_values`] on the elaborated design `ir`.
    pub(crate) fn with_values_in(&self, ir: &Ir, values: &[(String, HostValue)]) -> Result<RunSpec, Failure> {
        let mut given = self.clone();
        for (path, value) in values {
            let target = ParamTarget::resolve(ir, ir.top().path(), path, None)?;
            // an entry that names nothing here keeps its own refusal: it is not the param of the value
            let named = |entry: &str| ParamTarget::resolve(ir, ir.top().path(), entry, None).ok();
            given.params.retain(|(entry, _)| !named(entry).is_some_and(|held| target.covers(&held)));
            given.params.push((path.clone(), value.clone()));
        }
        given.keys.values.params = given.params.clone();
        // the rules of `Project::request`, over the keys as they are now
        given.keys.clone().spec(given.name.clone(), given.source.clone())?;
        Ok(given)
    }

    /// The format of `plot`; `None` without the key.
    pub fn plot_target(&self) -> Option<PlotTarget> {
        // the rules refused a path of no format when the request was read
        self.plot.as_ref().and_then(|path| PlotTarget::read(path).ok())
    }

    /// Whether an output of the run takes standard output (a `csv`, a `records` or a `raw` of `-`), which then holds
    /// it alone: the rest of the report goes elsewhere. A text plot is part of the report.
    pub fn data_on_standard_output(&self) -> bool {
        [&self.csv, &self.records, &self.raw].into_iter().flatten().any(|path| OutputDestination::read(path) == OutputDestination::StandardOutput)
    }

    /// This request without its batch keys: what one point runs, on one thread, the batch having a point on each.
    pub fn point(&self) -> RunSpec {
        RunSpec { sweep: None, monte_carlo: None, optimize: None, jobs: None, options: RequestOptions { threads: Some(1), ..self.options.clone() }, ..self.clone() }
    }

    /// Where the manifest wrote the `bench` value; `None` when a flag gave it or there is none.
    pub(crate) fn bench_at(&self) -> Option<Span> {
        self.keys.at("bench")
    }

    /// A `P0010` at `at` in the manifest this request was read from, or with no span when the
    /// request has no manifest or `at` is `None`.
    pub(crate) fn fault(&self, at: Option<Span>, message: String, label: &str) -> Failure {
        RequestSource::fault_in(self.source.as_ref(), at, message, label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "Piperine.toml";

    /// A manifest of named runs as text, and what reading it gives: the runs, or the one fault it has.
    struct RunManifest;

    impl RunManifest {
        /// The manifest text: a `[package]` and then `runs`.
        fn manifest(runs: &str) -> String {
            format!("[package]\nname = \"rc\"\nversion = \"0.1.0\"\n\n{runs}")
        }

        fn read(runs: &str) -> Result<Vec<RunSpec>, Vec<Failure>> {
            RunSpec::read(&RunManifest::manifest(runs), Path::new(FILE))
        }

        fn one(runs: &str) -> RunSpec {
            let mut all = RunManifest::read(runs).unwrap_or_else(|f| panic!("{f:?}"));
            assert_eq!(all.len(), 1, "one run");
            all.remove(0)
        }

        /// The single fault of a manifest that has exactly one.
        fn fault(runs: &str) -> Failure {
            let mut faults = RunManifest::read(runs).expect_err("the run is refused");
            assert_eq!(faults.len(), 1, "one fault: {faults:?}");
            faults.remove(0)
        }

        /// The code, the message and the spanned text of a fault the manifest located.
        fn located(f: &Failure) -> (&str, &str, &str) {
            match f {
                Failure::Request { diagnostic, text, .. } => {
                    let (span, _) = &diagnostic.primary;
                    (&diagnostic.code, &diagnostic.message, &text[span.start..span.end])
                }
                other => panic!("a located P0010, found {other:?}"),
            }
        }
    }

    /// The options a run request spells out.
    struct SampleOptions;

    impl SampleOptions {
        fn options() -> RequestOptions {
            RequestOptions {
                reltol: Some(1e-4),
                abstol: Some(1e-13),
                vntol: Some(2e-6),
                trtol: Some(5.0),
                temp: Some(75.0),
                resolution: Some(1e-12),
                maxrounds: Some(30),
                maxmicro: Some(500),
                max_steps: Some(4_000_000),
                threads: None,
                ttol: None,
                dt_min: None,
                fast: None,
                fast_step: None,
                nodeset: vec![("Top.a".into(), 1.5), ("Top.b".into(), 0.0)],
                session_parameters: vec![],
                time_point_rule: None,
                fusion: None,
                fusion_mode: None,
                table_file: None,
                record_file: None,
                cancel: None,
            }
        }
    }

    #[test]
    fn a_run_table_reads_its_nineteen_keys() {
        // CLI-03 AC 1: each key read where the design's run table puts it. The analysis-bound
        // numbers are spread over three runs, since each analysis reads its own (CLI-03 AC 7).
        let runs = RunManifest::read(
            r#"
[run.step]
bench = "benches/step.msl"
top = "Step"
analysis = "transient"
stop = 10e-6
max_step = 10e-9
print_step = 1e-6
from = 2e-6
fast = true
fast_step = 2e-9
print = ["out", "i(v1)"]
streams = ["trip", "checks"]
params = { "r1.r" = 2000.0, "c1.c" = 1 }
csv = "out/step.csv"
records = "out/step.jsonl"
plot = "out/step.svg"
all_checks = true

[run.iv]
analysis = "dc"
sweep = "v1.dc"
from = -1.0
to = 0.8
step = 0.05

[run.bode]
analysis = "ac"
from = 1e3
to = 1e7
per_decade = 10

[run.lin]
analysis = "ac"
from = 1e3
to = 5e3
points = 5
"#,
        )
        .unwrap_or_else(|f| panic!("{f:?}"));
        let names: Vec<&str> = runs.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["step", "iv", "bode", "lin"], "source order");
        let step = &runs[0];
        assert_eq!(step.bench.as_deref(), Some(Path::new("benches/step.msl")));
        assert_eq!(step.top.as_deref(), Some("Step"));
        assert_eq!(step.analysis, RequestAnalysis::Transient { stop: 10e-6, max_step: Some(10e-9), print_step: Some(1e-6), from: Some(2e-6) });
        assert_eq!((step.options.fast, step.options.fast_step), (Some(true), Some(2e-9)));
        assert_eq!(step.print, ["out", "i(v1)"]);
        assert_eq!(step.streams, ["trip", "checks"]);
        assert_eq!(step.params, [("r1.r".to_string(), HostValue::Real(2000.0)), ("c1.c".to_string(), HostValue::Real(1.0))], "an integer is a number");
        assert_eq!(step.csv.as_deref(), Some(Path::new("out/step.csv")));
        assert_eq!(step.records.as_deref(), Some(Path::new("out/step.jsonl")));
        assert_eq!(step.plot.as_deref(), Some(Path::new("out/step.svg")));
        assert!(step.all_checks && !runs[1].all_checks, "`all_checks` is off unless a run turns it on");
        assert_eq!(runs[1].analysis, RequestAnalysis::Dc { sweep: "v1.dc".into(), from: -1.0, to: 0.8, step: 0.05 });
        assert_eq!(runs[2].analysis, RequestAnalysis::Ac { from: 1e3, to: 1e7, grid: RequestGrid::PerDecade(10) });
        assert_eq!(runs[3].analysis, RequestAnalysis::Ac { from: 1e3, to: 5e3, grid: RequestGrid::Points(5) });
        // the nineteen keys of CLI-03 AC 1 but the removed `backend` (a design is always compiled), `all_checks`
        // (CLI-06 AC 7), the nine session options of HII-01, `max_steps` (HII-01 amendment), the four of `sp` and `fourier` and the five batch
        // keys (SMO), the two of the raw file and the two of gradients, `threads` (the count of threads of a run) and the two of the fast transient, no more
        assert_eq!(RUN_KEYS.len(), 53);
        // a manifest with no run table has no run
        assert_eq!(RunManifest::read("").map(|r| r.len()).ok(), Some(0));
    }

    #[test]
    fn a_run_key_named_backend_is_an_unknown_key() {
        // IR-P2 AC 4: a design is always compiled, so `backend` is a key no run takes: P0010 at the key, listing the 53 keys
        let f = RunManifest::fault("[run.x]\nanalysis = \"op\"\nbackend = \"rust\"\n");
        let (code, message, at) = RunManifest::located(&f);
        assert_eq!((code, at), ("P0010", "backend"));
        assert!(message.contains("unknown key `backend`"), "{message}");
        assert!(message.ends_with(&format!("a run takes {}", RUN_KEYS.join(", "))), "{message}");
        assert_eq!(RUN_KEYS.len(), 53);
        assert!(!RUN_KEYS.contains(&"backend"), "{message}");
    }

    #[test]
    fn an_unknown_key_or_a_wrong_type_is_p0010_at_its_span() {
        // CLI-03 AC 4: the span covers the key
        let f = RunManifest::fault("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\nstopp = 1\n");
        let (code, message, at) = RunManifest::located(&f);
        assert_eq!((code, at), ("P0010", "stopp"));
        assert!(message.contains("`stopp`"), "{message}");
        let f = RunManifest::fault("[run.a]\nanalysis = \"transient\"\nstop = \"x\"\n");
        let (code, message, at) = RunManifest::located(&f);
        assert_eq!(code, "P0010");
        assert!(at.starts_with("stop") && at.contains("\"x\""), "the span covers `stop` and its value: {at:?}");
        assert!(message.contains("`stop`") && message.contains("number"), "{message}");
        // a list that holds a non-string is the wrong type too
        let f = RunManifest::fault("[run.a]\nanalysis = \"op\"\nprint = [1]\n");
        let (_, _, at) = RunManifest::located(&f);
        assert!(at.starts_with("print"), "{at:?}");
        // every fault of a manifest is returned, in source order
        let faults = RunManifest::read("[run.a]\nanalysis = \"op\"\nfoo = 1\nbar = 2\n").expect_err("two unknown keys");
        let spans: Vec<&str> = faults.iter().map(|f| RunManifest::located(f).2).collect();
        assert_eq!(spans, ["foo", "bar"]);
    }

    #[test]
    fn analysis_is_one_of_four() {
        // CLI-03 AC 5: absent, the fault is at the run's name; unknown, at the value
        for (runs, at) in [("[run.a]\nstop = 1e-3\n", "a"), ("[run.a]\nanalysis = \"tran\"\nstop = 1e-3\n", "\"tran\"")] {
            let f = RunManifest::fault(runs);
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", at), "{runs}");
            for name in ["`op`", "`dc`", "`ac`", "`transient`"] {
                assert!(message.contains(name), "{message} names {name}");
            }
        }
    }

    #[test]
    fn a_transient_needs_a_positive_stop() {
        // CLI-03 AC 6: each fault names its key
        let cases = [
            ("analysis = \"transient\"\n", "stop", "a"),
            ("analysis = \"transient\"\nstop = 0\n", "stop", "0"),
            ("analysis = \"transient\"\nstop = 1e-3\nmax_step = -1\n", "max_step", "-1"),
            ("analysis = \"transient\"\nstop = 1e-3\nprint_step = 0\n", "print_step", "0"),
        ];
        for (keys, key, at) in cases {
            let f = RunManifest::fault(&format!("[run.a]\n{keys}"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", at), "{keys}");
            assert!(message.contains(&format!("`{key}`")), "{message} names `{key}`");
        }
        // contract D10: `from` of a transient is the first time kept, `0 <= from < stop`
        let f = RunManifest::fault("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\nfrom = 1e-3\n");
        let (_, message, spanned) = RunManifest::located(&f);
        assert_eq!(spanned, "1e-3");
        assert!(message.contains("`from`"), "{message}");
        assert!(RunManifest::read("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\nfrom = 0\n").is_ok());
    }

    #[test]
    fn a_key_outside_its_analysis_is_p0010() {
        // CLI-03 AC 7: the fault names the key and the analysis
        for (keys, key, analysis, at) in [
            ("analysis = \"op\"\nstop = 1e-3\n", "stop", "op", "1e-3"),
            ("analysis = \"transient\"\nstop = 1e-3\nsweep = \"v1.dc\"\n", "sweep", "transient", "\"v1.dc\""),
            ("analysis = \"op\"\nplot = \"a.svg\"\n", "plot", "op", "\"a.svg\""),
        ] {
            let f = RunManifest::fault(&format!("[run.a]\n{keys}"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!(code, "P0010");
            assert!(message.contains(&format!("`{key}`")) && message.contains(&format!("`{analysis}`")), "{message}");
            assert_eq!(spanned, at, "the span is the key's value");
        }
    }

    #[test]
    fn a_run_name_is_an_identifier() {
        // spec edge 1: `[run."a b"]` is P0010 at the name
        let f = RunManifest::fault("[run.\"a b\"]\nanalysis = \"op\"\n");
        let (code, message, spanned) = RunManifest::located(&f);
        assert_eq!(code, "P0010");
        assert!(spanned.contains("a b"), "{spanned:?}");
        assert!(message.contains("`a b`"), "{message}");
        assert_eq!(RunManifest::one("[run.a_1]\nanalysis = \"op\"\n").name, "a_1");
    }

    #[test]
    fn a_dc_sweep_needs_its_four_keys_and_a_step_toward_to() {
        // CLI-09 AC 3
        let whole = |without: &str| {
            ["sweep = \"v1.dc\"", "from = 0", "to = 1", "step = 0.25"].iter().filter(|k| !k.starts_with(without)).cloned().collect::<Vec<_>>().join("\n")
        };
        for key in ["sweep", "from", "to", "step"] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"dc\"\n{}\n", whole(key)));
            let (code, message, _) = RunManifest::located(&f);
            assert_eq!(code, "P0010");
            assert!(message.contains(&format!("`{key}`")), "{message} names `{key}`");
        }
        for (step, at) in [("0", "0"), ("-0.1", "-0.1")] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"dc\"\nsweep = \"v1.dc\"\nfrom = 0\nto = 1\nstep = {step}\n"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", at));
            assert!(message.contains("`step`"), "{message}");
        }
        // a step toward `to`, down
        let down = RunManifest::one("[run.a]\nanalysis = \"dc\"\nsweep = \"v1.dc\"\nfrom = 1\nto = 0\nstep = -0.25\n");
        assert_eq!(down.analysis, RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 1.0, to: 0.0, step: -0.25 });
    }

    #[test]
    fn an_ac_grid_is_exactly_one_of_two_and_its_range_is_ordered() {
        // CLI-09 AC 5: each fault names the keys
        let cases: [(&str, &[&str]); 4] = [
            ("from = 1e3\nto = 1e7\nper_decade = 10\npoints = 5", &["per_decade", "points"]),
            ("from = 1e3\nto = 1e7", &["per_decade", "points"]),
            ("from = 0\nto = 1e7\nper_decade = 10", &["from"]),
            ("from = 1e3\nto = 1e2\nper_decade = 10", &["to", "from"]),
        ];
        for (keys, named) in cases {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"ac\"\n{keys}\n"));
            let (code, message, _) = RunManifest::located(&f);
            assert_eq!(code, "P0010", "{keys}");
            for key in named {
                assert!(message.contains(&format!("`{key}`")), "{message} names `{key}`");
            }
        }
        // `to` equal to `from` is ordered
        assert!(RunManifest::read("[run.a]\nanalysis = \"ac\"\nfrom = 1e3\nto = 1e3\npoints = 1\n").is_ok());
    }

    #[test]
    fn per_decade_gives_round_count_log10_plus_one_points() {
        // CLI-09 AC 4: 1e3 to 1e7 is 4 decades, so 10 per decade is 4 * 10 + 1 = 41 (the 41
        // rows of ac_rc's ngspice export); 1 to 1e3 at 3 per decade is 3 * 3 + 1 = 10
        assert_eq!(RequestGrid::PerDecade(10).steps(1e3, 1e7), 41);
        assert_eq!(RequestGrid::PerDecade(3).steps(1.0, 1e3), 10);
        // not a whole number of decades: 10 * log10(5) = 6.99, which rounds to 7, so 8 points
        assert_eq!(RequestGrid::PerDecade(10).steps(1.0, 5.0), 8);
        // `from` equal to `to` is one point
        assert_eq!(RequestGrid::PerDecade(10).steps(1e3, 1e3), 1);
        // AC 6: `points = n` is n points in all
        assert_eq!(RequestGrid::Points(5).steps(1e3, 5e3), 5);
    }

    #[test]
    fn a_flag_overrides_a_key() {
        // CLI-03 AC 3: the flag wins; a key no flag names keeps the table's value
        let table = RunManifest::one("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\nprint_step = 1e-4\nprint = [\"out\"]\nparams = { \"r1.r\" = 2000.0 }\n");
        let flags = RequestOverrides { stop: Some(2e-3), print: vec!["vin".into()], params: vec![("r1.r".into(), HostValue::Real(1000.0))], ..RequestOverrides::default() };
        let merged = table.merged(&flags).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(merged.analysis, RequestAnalysis::Transient { stop: 2e-3, max_step: None, print_step: Some(1e-4), from: None });
        assert_eq!(merged.print, ["vin"], "a list flag replaces the key");
        // CLI-10 AC 1: the table's params first, then the flags'
        assert_eq!(merged.params, [("r1.r".to_string(), HostValue::Real(2000.0)), ("r1.r".to_string(), HostValue::Real(1000.0))]);
        assert_eq!(merged.name, "a");
        // no flag: the table's request unchanged
        assert_eq!(table.merged(&RequestOverrides::default()).ok().as_ref(), Some(&table));
        // the merged request is validated again: a flag that breaks a rule is a P0010 naming
        // the key, with no span since no manifest wrote it
        let bad = table.merged(&RequestOverrides { stop: Some(0.0), ..RequestOverrides::default() }).expect_err("stop 0");
        assert!(matches!(&bad, Failure::Host { code: "P0010", message } if message.contains("`stop`")), "{bad:?}");
        let other = table.merged(&RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }).expect_err("op reads no stop");
        assert!(other.to_string().contains("`stop`") && other.to_string().contains("`op`"), "{other}");
        // a request from flags alone, as a lone file's
        let lone = RunSpec::from_flags("divider", &RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((lone.name.as_str(), &lone.analysis), ("divider", &RequestAnalysis::Op));
        assert!(RunSpec::from_flags("divider", &RequestOverrides::default()).is_err(), "no analysis");
    }

    /// The nine session option keys, as a run table gives them.
    const ALL_OPTIONS: &str = "reltol = 1e-4\nabstol = 1e-13\nvntol = 2e-6\ntrtol = 5\ntemp = 75\nresolution = 1e-12\nmaxrounds = 30\nmaxmicro = 500\nmax_steps = 4000000\nnodeset = { \"Top.a\" = 1.5, \"Top.b\" = 0 }\n";

    #[test]
    fn option_keys_are_read_for_every_analysis() {
        // HII-01 AC 1: the nine keys are read by each of the eight analyses; a run that gives none
        // has no option (HII-02 AC 1)
        let analyses = [
            "analysis = \"op\"\n",
            "analysis = \"dc\"\nsweep = \"v1.dc\"\nfrom = 0\nto = 1\nstep = 0.5\n",
            "analysis = \"ac\"\nfrom = 1\nto = 10\npoints = 3\n",
            "analysis = \"transient\"\nstop = 1e-3\n",
            "analysis = \"tf\"\ninput = \"v1\"\noutput = \"out\"\n",
            "analysis = \"pz\"\ninput = \"v1\"\noutput = \"out\"\n",
            "analysis = \"sens\"\nwrt = [\"r1.r\"]\n",
            "analysis = \"pss\"\nperiod = 1e-3\n",
        ];
        for analysis in analyses {
            let spec = RunManifest::one(&format!("[run.a]\n{analysis}{ALL_OPTIONS}"));
            assert_eq!(spec.options, SampleOptions::options(), "{analysis}");
            assert_eq!(RunManifest::one(&format!("[run.a]\n{analysis}")).options, RequestOptions::default(), "{analysis}");
        }
        let first = RUN_KEYS.iter().position(|key| *key == "reltol").expect("the key `reltol`");
        assert_eq!(RUN_KEYS[first..first + 10], ["reltol", "abstol", "vntol", "trtol", "temp", "resolution", "maxrounds", "maxmicro", "nodeset", "max_steps"]);
    }

    #[test]
    fn tolerance_keys_must_be_positive() {
        // HII-01 AC 3: not a number greater than 0 is a P0010 at the value, naming the key
        for key in ["reltol", "abstol", "vntol", "trtol", "resolution"] {
            for value in ["0", "-1e-3"] {
                let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"op\"\n{key} = {value}\n"));
                let (code, message, at) = RunManifest::located(&f);
                assert_eq!((code, at), ("P0010", value), "{key} = {value}");
                assert!(message.contains(&format!("`{key}`")) && message.contains("greater than 0"), "{message}");
            }
            RunManifest::one(&format!("[run.a]\nanalysis = \"op\"\n{key} = 1e-9\n"));
        }
    }

    #[test]
    fn a_number_that_is_not_finite_is_p0010() {
        // Part VIII §23.1: a value that is not finite and positive is refused before the run, naming the key; an infinite tolerance made
        // every solve converge at its first guess. What bounds nothing is a key left out. So the ends of a sweep, `temp` and `tstab`.
        let transient = "analysis = \"transient\"\nstop = 1e-3\n";
        let periodic = "analysis = \"pss\"\n";
        let cases = [
            ("analysis = \"op\"\n", "reltol"),
            ("analysis = \"op\"\n", "abstol"),
            ("analysis = \"op\"\n", "vntol"),
            ("analysis = \"op\"\n", "trtol"),
            ("analysis = \"op\"\n", "resolution"),
            ("analysis = \"op\"\n", "temp"),
            ("analysis = \"transient\"\n", "stop"),
            (transient, "max_step"),
            (transient, "print_step"),
            (periodic, "period"),
            ("analysis = \"pss\"\nperiod = 1e-3\n", "tstab"),
            ("analysis = \"dc\"\nsweep = \"v1.dc\"\nto = 1\nstep = 1\n", "from"),
            ("analysis = \"dc\"\nsweep = \"v1.dc\"\nfrom = 0\nstep = 1\n", "to"),
            ("analysis = \"ac\"\nto = 1e3\npoints = 3\n", "from"),
            ("analysis = \"ac\"\nfrom = 1\npoints = 3\n", "to"),
        ];
        for (keys, key) in cases {
            for value in ["inf", "nan"] {
                let f = RunManifest::fault(&format!("[run.a]\n{keys}{key} = {value}\n"));
                let (code, message, at) = RunManifest::located(&f);
                assert_eq!((code, at), ("P0010", value), "{key} = {value}: {message}");
                assert!(message.contains(&format!("`{key}` must be ")), "{key} = {value}: {message}");
            }
        }
        // the flags and the host's keywords are judged by the same rule
        for overrides in [RequestOverrides { reltol: Some(f64::INFINITY), ..RequestOverrides::default() }, RequestOverrides { temp: Some(f64::INFINITY), ..RequestOverrides::default() }] {
            let asked = RequestOverrides { analysis: Some("op".into()), ..overrides };
            assert!(matches!(RunSpec::from_flags("a", &asked), Err(Failure::Host { code: "P0010", .. })), "{asked:?}");
        }
    }

    #[test]
    fn a_sweep_with_more_points_than_the_limit_is_p0010_naming_the_key() {
        // Part VIII §23.1: refused before the run, at the key that gives the count; the limit is 10000000 points
        let dc = "analysis = \"dc\"\nsweep = \"v1.dc\"\n";
        let ac = "analysis = \"ac\"\n";
        let cases = [
            (format!("{dc}from = 0\nto = 1\nstep = 1e-30\n"), "step", "1e-30"),
            // k = 0 to 10000000: one point over
            (format!("{dc}from = 0\nto = 10000000\nstep = 1\n"), "step", "1"),
            // `to - from` is not a finite number of steps
            (format!("{dc}from = -1e308\nto = 1e308\nstep = 1\n"), "step", "1"),
            (format!("{ac}from = 1\nto = 1e3\npoints = 10000001\n"), "points", "10000001"),
            // `to / from` is infinite
            (format!("{ac}from = 1e-300\nto = 1e300\nper_decade = 1\n"), "per_decade", "1"),
            // 3 decades of 4000000 points each
            (format!("{ac}from = 1\nto = 1e3\nper_decade = 4000000\n"), "per_decade", "4000000"),
        ];
        for (keys, key, value) in &cases {
            let f = RunManifest::fault(&format!("[run.a]\n{keys}"));
            let (code, message, at) = RunManifest::located(&f);
            assert_eq!((code, at), ("P0010", *value), "{keys}: {message}");
            assert!(message.contains(&format!("`{key}`")) && message.contains("more than 10000000"), "{keys}: {message}");
        }
        // k = 0 to 9999999 and 10000000 frequencies are the limit itself
        RunManifest::one(&format!("[run.a]\n{dc}from = 0\nto = 9999999\nstep = 1\n"));
        RunManifest::one(&format!("[run.a]\n{ac}from = 1\nto = 1e3\npoints = 10000000\n"));
    }

    #[test]
    fn a_print_step_under_a_tick_or_over_the_row_limit_is_p0010() {
        // §15 T2 and Part VIII §23.1: a grid of zero ticks, or of more than 10000000 rows held in memory, is refused before the run
        let transient = "analysis = \"transient\"\nstop = 1e-6\n";
        let periodic = "analysis = \"pss\"\nperiod = 1e-6\n";
        for keys in [transient, periodic] {
            for (value, why) in [("1e-30", "zero ticks"), ("1e-15", "more than 10000000 rows")] {
                let f = RunManifest::fault(&format!("[run.a]\n{keys}print_step = {value}\n"));
                let (code, message, at) = RunManifest::located(&f);
                assert_eq!((code, at), ("P0010", value), "{keys}print_step = {value}: {message}");
                assert!(message.contains("`print_step`") && message.contains(why), "{message}");
            }
            // 1e6 rows
            RunManifest::one(&format!("[run.a]\n{keys}print_step = 1e-12\n"));
        }
        // the rows from `from` on are the ones held, and rows that leave for a table file are not
        RunManifest::one(&format!("[run.a]\n{transient}from = 9.99e-7\nprint_step = 1e-15\n"));
        let filed = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print_step: Some(1e-15), table_file: Some("rows.csv".into()), ..RequestOverrides::default() };
        assert!(RunSpec::from_flags("a", &filed).is_ok());
    }

    #[test]
    fn temp_must_be_above_absolute_zero() {
        // HII-01 AC 4: -273.15 itself is refused, a value above it (negative included) is read
        for value in ["-273.15", "-300"] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"op\"\ntemp = {value}\n"));
            let (code, message, at) = RunManifest::located(&f);
            assert_eq!((code, at), ("P0010", value));
            assert!(message.contains("`temp`") && message.contains("-273.15"), "{message}");
        }
        assert_eq!(RunManifest::one("[run.a]\nanalysis = \"op\"\ntemp = -273.0\n").options.temp, Some(-273.0));
        assert_eq!(RunManifest::one("[run.a]\nanalysis = \"op\"\ntemp = 0\n").options.temp, Some(0.0), "an integer is a number");
    }

    #[test]
    fn bounds_must_be_whole_numbers_of_at_least_one() {
        // HII-01 AC 5: 0, a fraction and a negative number are each a P0010 naming the key
        for key in ["maxrounds", "maxmicro", "max_steps"] {
            for value in ["0", "1.5", "-2"] {
                let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"op\"\n{key} = {value}\n"));
                let (code, message, _) = RunManifest::located(&f);
                assert_eq!(code, "P0010", "{key} = {value}");
                assert!(message.contains(&format!("`{key}`")), "{message}");
            }
        }
        let spec = RunManifest::one("[run.a]\nanalysis = \"op\"\nmaxrounds = 1\nmaxmicro = 1\n");
        assert_eq!((spec.options.maxrounds, spec.options.maxmicro), (Some(1), Some(1)));
    }

    #[test]
    fn a_flag_wins_over_its_option_key() {
        // HII-01 AC 2: a flag replaces the key it shares; a nodeset flag replaces the entry of its
        // path and leaves the others; a bad flag value is a P0010 with no span
        let table = RunManifest::one(&format!("[run.a]\nanalysis = \"op\"\n{ALL_OPTIONS}"));
        let flags = RequestOverrides {
            reltol: Some(1e-6),
            temp: Some(-40.0),
            maxrounds: Some(3),
            nodeset: vec![("Top.a".into(), 9.0), ("Top.c".into(), 2.0)],
            ..RequestOverrides::default()
        };
        let merged = table.merged(&flags).unwrap_or_else(|f| panic!("{f}"));
        let want = RequestOptions {
            reltol: Some(1e-6),
            temp: Some(-40.0),
            maxrounds: Some(3),
            nodeset: vec![("Top.a".into(), 9.0), ("Top.b".into(), 0.0), ("Top.c".into(), 2.0)],
            ..SampleOptions::options()
        };
        assert_eq!(merged.options, want);
        let alone = RunSpec::from_flags("a", &RequestOverrides { analysis: Some("op".into()), vntol: Some(1e-7), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(alone.options, RequestOptions { vntol: Some(1e-7), ..RequestOptions::default() });
        let bad = table.merged(&RequestOverrides { maxmicro: Some(0), ..RequestOverrides::default() }).expect_err("maxmicro 0");
        assert!(matches!(&bad, Failure::Host { code: "P0010", message } if message.contains("`maxmicro`")), "{bad:?}");
    }

    #[test]
    fn tf_and_pz_need_input_and_output() {
        // HII-04 AC 3 and HII-05 AC 4: a run lacking either key is a P0010 naming it
        for analysis in ["tf", "pz"] {
            let both = RunManifest::one(&format!("[run.a]\nanalysis = \"{analysis}\"\ninput = \"v1\"\noutput = \"out\"\n"));
            let want = if analysis == "tf" { RequestAnalysis::Tf { input: "v1".into(), output: "out".into() } } else { RequestAnalysis::Pz { input: "v1".into(), output: "out".into() } };
            assert_eq!(both.analysis, want);
            for (keys, missing) in [("output = \"out\"\n", "input"), ("input = \"v1\"\n", "output"), ("", "input")] {
                let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"{analysis}\"\n{keys}"));
                let (code, message, spanned) = RunManifest::located(&f);
                assert_eq!((code, spanned), ("P0010", "a"), "{analysis} {keys}");
                assert!(message.contains(&format!("`{missing}`")) && message.contains(&format!("`{analysis}`")), "{message}");
            }
        }
        // a flag gives the key as a table does
        let flags = RequestOverrides { analysis: Some("tf".into()), input: Some("v1".into()), output: Some("out".into()), ..RequestOverrides::default() };
        let spec = RunSpec::from_flags("d", &flags).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(spec.analysis, RequestAnalysis::Tf { input: "v1".into(), output: "out".into() });
        // `input` belongs to `tf` and `pz` alone
        let f = RunManifest::fault("[run.a]\nanalysis = \"op\"\ninput = \"v1\"\n");
        let (_, message, spanned) = RunManifest::located(&f);
        assert!(message.contains("`input`") && message.contains("`op`"), "{message}");
        assert_eq!(spanned, "\"v1\"");
    }

    #[test]
    fn pss_needs_a_positive_period_and_a_non_negative_tstab() {
        // HII-07 AC 5: a `pss` run lacking `period`, with a `period` not above 0 or a negative
        // `tstab` is a P0010 naming the key
        let ok = RunManifest::one("[run.a]\nanalysis = \"pss\"\nperiod = 1e-3\ntstab = 5e-3\nprint_step = 1e-5\n");
        assert_eq!(ok.analysis, RequestAnalysis::Pss { period: 1e-3, tstab: 5e-3, max_step: None, print_step: Some(1e-5) });
        // `tstab` defaults to 0, and 0 itself is allowed
        for keys in ["", "tstab = 0\n"] {
            let spec = RunManifest::one(&format!("[run.a]\nanalysis = \"pss\"\nperiod = 2e-3\n{keys}"));
            assert_eq!(spec.analysis, RequestAnalysis::Pss { period: 2e-3, tstab: 0.0, max_step: None, print_step: None }, "{keys:?}");
        }
        for (keys, key, at) in [("", "period", "a"), ("period = 0\n", "period", "0"), ("period = -1e-3\n", "period", "-1e-3"), ("period = 1e-3\ntstab = -1e-3\n", "tstab", "-1e-3")] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"pss\"\n{keys}"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", at), "{keys:?}");
            assert!(message.contains(&format!("`{key}`")), "{message}");
        }
        // a flag gives the keys as a table does, and wins over the table
        let table = RunManifest::one("[run.a]\nanalysis = \"pss\"\nperiod = 1e-3\n");
        let merged = table.merged(&RequestOverrides { period: Some(4e-3), tstab: Some(1e-3), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(merged.analysis, RequestAnalysis::Pss { period: 4e-3, tstab: 1e-3, max_step: None, print_step: None });
        // `period` and `tstab` belong to `pss` alone, and `plot` is allowed on it
        let f = RunManifest::fault("[run.a]\nanalysis = \"op\"\nperiod = 1e-3\n");
        assert!(RunManifest::located(&f).1.contains("`period`"), "{f:?}");
        RunManifest::one("[run.a]\nanalysis = \"pss\"\nperiod = 1e-3\nplot = \"p.svg\"\n");
    }

    #[test]
    fn sensitivity_needs_a_non_empty_with_respect_to() {
        // HII-06 AC 3: no `wrt`, or an empty one, is a P0010 naming the key
        let ok = RunManifest::one("[run.a]\nanalysis = \"sens\"\nwrt = [\"r1.r\", \"r2.r\"]\n");
        assert_eq!(ok.analysis, RequestAnalysis::Sensitivity { with_respect_to: vec!["r1.r".into(), "r2.r".into()] });
        for (keys, at) in [("", "a"), ("wrt = []\n", "[]")] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"sens\"\n{keys}"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", at), "{keys:?}");
            assert!(message.contains("`wrt`"), "{message}");
        }
        // the flag list replaces the key, in the order given
        let table = RunManifest::one("[run.a]\nanalysis = \"sens\"\nwrt = [\"r1.r\"]\n");
        let merged = table.merged(&RequestOverrides { with_respect_to: vec!["r2.r".into(), "v1.dc".into()], ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(merged.analysis, RequestAnalysis::Sensitivity { with_respect_to: vec!["r2.r".into(), "v1.dc".into()] });
        // `wrt` belongs to `sens` alone
        let f = RunManifest::fault("[run.a]\nanalysis = \"tf\"\ninput = \"v1\"\noutput = \"out\"\nwrt = [\"r1.r\"]\n");
        assert!(RunManifest::located(&f).1.contains("`wrt`"), "{f:?}");
    }

    #[test]
    fn the_eight_analysis_names() {
        // HII-08 AC 3: eight names, in the order listed, each written in an unknown-analysis fault
        assert_eq!(RequestAnalysis::NAMES, ["op", "dc", "ac", "transient", "tf", "pz", "sens", "pss", "noise", "sp"]);
        let f = RunManifest::fault("[run.a]\nanalysis = \"tran\"\nstop = 1e-3\n");
        let (_, message, _) = RunManifest::located(&f);
        for name in RequestAnalysis::NAMES {
            assert!(message.contains(&format!("`{name}`")), "{message} names {name}");
        }
        for (analysis, keys) in [("tf", "input = \"v1\"\noutput = \"o\"\n"), ("pz", "input = \"v1\"\noutput = \"o\"\n"), ("sens", "wrt = [\"r.r\"]\n"), ("pss", "period = 1e-3\n")] {
            assert_eq!(RunManifest::one(&format!("[run.a]\nanalysis = \"{analysis}\"\n{keys}")).analysis.name(), analysis);
        }
    }

    #[test]
    fn plot_is_refused_for_tf_pz_and_sensitivity() {
        // HII-08 AC 3: a `plot` key on a run of the three is a P0010 at the key's value, naming both
        for (analysis, keys) in [("tf", "input = \"v1\"\noutput = \"o\"\n"), ("pz", "input = \"v1\"\noutput = \"o\"\n"), ("sens", "wrt = [\"r.r\"]\n")] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"{analysis}\"\n{keys}plot = \"p.svg\"\n"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", "\"p.svg\""), "{analysis}");
            assert!(message.contains("`plot`") && message.contains(&format!("`{analysis}`")), "{message}");
        }
    }

    /// A top with a param of its own, an instance with one of the same name, an `Option` param, a tuple with a flag and a structural one, elaborated
    /// and not compiled.
    struct NamedParams {
        ir: std::sync::Arc<Ir>,
    }

    impl NamedParams {
        /// The source.
        const SOURCE: &'static str = "module Resistor(p: Electrical, n: Electrical) { r: f64 = 1e3; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\nmodule Top() {\n    r: f64 = 1.0;\n    sections: usize = 2;\n    limit: Option<f64> = None;\n    gate: (bool, f64) = (false, 0.0);\n    signal taps: [Electrical; sections];\n    let r1 = Resistor(taps[0], gnd);\n}\n";

        /// The design.
        fn elaborated() -> NamedParams {
            let directory = tempfile::tempdir().expect("tmp");
            let file = directory.path().join("named.msl");
            std::fs::write(&file, NamedParams::SOURCE).expect("write");
            let project = crate::project::Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let spec = NamedParams::request(None, &[], &[]);
            let front_end = crate::session::Session::elaborate(&project, &spec).unwrap_or_else(|f| panic!("{}", f.report()));
            NamedParams { ir: front_end.ir }
        }

        /// An operating point that names `top` or not and gives `numbers` and `texts`.
        fn request(top: Option<&str>, numbers: &[(&str, f64)], texts: &[(&str, &str)]) -> RunSpec {
            let overrides = RequestOverrides {
                analysis: Some("op".into()),
                top: top.map(str::to_string),
                params: numbers.iter().map(|(path, value)| (path.to_string(), HostValue::Real(*value))).chain(texts.iter().map(|(path, text)| (path.to_string(), HostValue::Text(text.to_string())))).collect(),
                
                ..RequestOverrides::default()
            };
            RunSpec::from_flags("a", &overrides).unwrap_or_else(|f| panic!("{f}"))
        }

        /// `spec` with `values`.
        fn given(&self, spec: &RunSpec, values: &[(&str, HostValue)]) -> RunSpec {
            let values: Vec<(String, HostValue)> = values.iter().map(|(path, value)| (path.to_string(), value.clone())).collect();
            spec.with_values_in(&self.ir, &values).unwrap_or_else(|f| panic!("{f}"))
        }
    }

    #[test]
    fn the_values_of_a_point_replace_the_params_they_name() {
        let design = NamedParams::elaborated();
        // every spelling of a param against every other, numbers and texts, with and without a `top` key
        for top in [None, Some("Top")] {
            for spellings in [["r1.r", "Top.r1.r"], ["r", "Top.r"]] {
                for held in spellings {
                    for path in spellings {
                        let requests = [NamedParams::request(top, &[(held, 5.0)], &[]), NamedParams::request(top, &[], &[(held, "5")])];
                        for request in requests {
                            let number = design.given(&request, &[(path, HostValue::Real(7.0))]);
                            assert_eq!(number.params, [(path.to_string(), HostValue::Real(7.0))], "{held} then {path}, top {top:?}");
                            let text = design.given(&request, &[(path, HostValue::Text("7".into()))]);
                            assert_eq!(text.params, [(path.to_string(), HostValue::Text("7".into()))], "{held} then {path}, top {top:?}");
                        }
                    }
                }
            }
        }
        // the param `r` of the top is not the one of `r1`
        let both = design.given(&NamedParams::request(None, &[("r", 5.0)], &[]), &[("r1.r", HostValue::Real(7.0))]);
        assert_eq!(both.params, [("r".to_string(), HostValue::Real(5.0)), ("r1.r".to_string(), HostValue::Real(7.0))]);
        // the last of two values of one point wins, and flags merged later start from the values
        let twice = design.given(&NamedParams::request(None, &[], &[]), &[("sections", HostValue::Integer(3)), ("Top.sections", HostValue::Real(4.0))]);
        assert_eq!(twice.params, [("Top.sections".to_string(), HostValue::Real(4.0))]);
        let merged = twice.merged(&RequestOverrides { reltol: Some(1e-4), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(merged.params, twice.params);
    }

    #[test]
    fn a_value_of_a_leaf_wins_over_the_whole_param_and_a_whole_one_over_its_leaves() {
        let design = NamedParams::elaborated();
        let whole = NamedParams::request(None, &[], &[("gate", "(false, 0)")]);
        // the leaves follow the whole they change, each in the kind the point gave it
        let leaves = design.given(&whole, &[("Top.gate.0", HostValue::Real(1.0)), ("gate.1", HostValue::Real(2e3))]);
        let expected = [("gate", HostValue::Text("(false, 0)".into())), ("Top.gate.0", HostValue::Real(1.0)), ("gate.1", HostValue::Real(2e3))].map(|(path, value)| (path.to_string(), value));
        assert_eq!(leaves.params, expected);
        // a leaf given again replaces itself alone
        let again = design.given(&leaves, &[("Top.gate.1", HostValue::Real(0.5))]);
        assert_eq!(again.params, [expected[0].clone(), expected[1].clone(), ("Top.gate.1".to_string(), HostValue::Real(0.5))]);
        // the whole param replaces what was given to its leaves, numbers and texts
        let numbers = NamedParams::request(None, &[("limit.Some.0", 3.0)], &[("Top.limit.tag", "Some")]);
        let replaced = design.given(&numbers, &[("Top.limit", HostValue::Text("Some(4)".into()))]);
        assert_eq!(replaced.params, [("Top.limit".to_string(), HostValue::Text("Some(4)".into()))]);
    }

    #[test]
    fn a_value_of_no_param_is_e0801() {
        let refused = NamedParams::request(None, &[], &[]).with_values_in(&NamedParams::elaborated().ir, &[("r9.r".to_string(), HostValue::Real(1.0))]);
        assert!(matches!(&refused, Err(Failure::Host { code: "E0801", message }) if message.contains("r9.r")), "{refused:?}");
    }

    #[test]
    fn a_point_is_the_request_without_its_batch() {
        let base = RunSpec::from_flags("a", &RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        let monte_carlo = MonteCarlo { draws: 2, seed: 7, vary: Vec::new(), constraints: Vec::new() };
        let batch = RunSpec { sweep: Some(Sweep { axes: Vec::new() }), monte_carlo: Some(monte_carlo), jobs: Some(4), ..base.clone() };
        assert_eq!(batch.point().sweep, None);
        assert_eq!(batch.point(), base.point());
        assert_eq!(batch.point().options.threads, Some(1));
    }

    /// The runs of `sp` and of `fourier`, and the refusal of a wrong one.
    struct HostAnalysisRun;

    impl HostAnalysisRun {
        /// An `sp` run with the lines `keys`.
        fn scattering(keys: &str) -> String {
            format!("[run.a]\nanalysis = \"sp\"\nfrom = 1e3\nto = 1e9\nper_decade = 1\n{keys}")
        }

        /// The reference impedances of the `sp` run with the lines `keys`.
        fn impedances(keys: &str) -> Vec<f64> {
            match RunManifest::one(&HostAnalysisRun::scattering(keys)).analysis {
                RequestAnalysis::Sp { z0, .. } => z0,
                other => panic!("an `sp` run, found {other:?}"),
            }
        }

        /// A `transient` run to `stop` with the lines `keys`.
        fn transient(stop: &str, keys: &str) -> String {
            format!("[run.a]\nanalysis = \"transient\"\nstop = {stop}\n{keys}")
        }

        /// Asserts that the fault of `runs` is a `P0010` whose message has each of `names`.
        fn refused(runs: &str, names: &[&str]) {
            let fault = RunManifest::fault(runs);
            let (code, message, _) = RunManifest::located(&fault);
            assert_eq!(code, "P0010", "{runs}");
            assert!(names.iter().all(|name| message.contains(&format!("`{name}`"))), "{runs}: {message}");
        }
    }

    #[test]
    fn one_z0_is_used_for_every_port() {
        assert_eq!(HostAnalysisRun::impedances("ports = [\"a\", \"b\", \"c\"]\nz0 = 75\n"), [75.0, 75.0, 75.0]);
    }

    #[test]
    fn a_z0_list_gives_each_port_its_own() {
        assert_eq!(HostAnalysisRun::impedances("ports = [\"a\", \"b\"]\nz0 = [50, 75]\n"), [50.0, 75.0]);
    }

    #[test]
    fn z0_not_given_is_50_for_every_port() {
        let run = RunManifest::one(&HostAnalysisRun::scattering("ports = [\"a\", \"b\"]\n"));
        let ports = vec!["a".to_string(), "b".to_string()];
        assert_eq!(run.analysis, RequestAnalysis::Sp { ports, z0: vec![50.0, 50.0], from: 1e3, to: 1e9, grid: RequestGrid::PerDecade(1) });
    }

    #[test]
    fn sp_without_ports_is_p0010() {
        for keys in ["", "ports = []\n"] {
            HostAnalysisRun::refused(&HostAnalysisRun::scattering(keys), &["ports", "sp"]);
        }
    }

    #[test]
    fn a_z0_not_positive_or_of_the_wrong_length_is_p0010() {
        for z0 in ["0", "-50", "[50, 0]", "[50, 75, 100]"] {
            HostAnalysisRun::refused(&HostAnalysisRun::scattering(&format!("ports = [\"a\", \"b\"]\nz0 = {z0}\n")), &["z0"]);
        }
    }

    #[test]
    fn a_key_sp_does_not_read_is_p0010() {
        for (key, value) in [("stop", "1e-3"), ("sweep", "\"v1.dc\""), ("plot", "\"a.svg\"")] {
            HostAnalysisRun::refused(&HostAnalysisRun::scattering(&format!("ports = [\"a\"]\n{key} = {value}\n")), &[key, "sp"]);
        }
    }

    #[test]
    fn harmonics_not_given_is_9() {
        let run = RunManifest::one(&HostAnalysisRun::transient("3e-3", "fourier = 1e3\n"));
        assert_eq!(run.fourier, Some(FourierRequest { fundamental: 1e3, harmonics: 9 }));
        assert_eq!(RunManifest::one(&HostAnalysisRun::transient("3e-3", "")).fourier, None);
        let given = RunManifest::one(&HostAnalysisRun::transient("3e-3", "fourier = 1e3\nharmonics = 99\n"));
        assert_eq!(given.fourier, Some(FourierRequest { fundamental: 1e3, harmonics: 99 }));
    }

    #[test]
    fn a_fourier_not_positive_or_harmonics_outside_1_to_99_is_p0010() {
        for fourier in ["0", "-1"] {
            HostAnalysisRun::refused(&HostAnalysisRun::transient("3e-3", &format!("fourier = {fourier}\n")), &["fourier"]);
        }
        for harmonics in ["0", "100", "2.5"] {
            HostAnalysisRun::refused(&HostAnalysisRun::transient("3e-3", &format!("fourier = 1e3\nharmonics = {harmonics}\n")), &["harmonics"]);
        }
    }

    #[test]
    fn harmonics_without_fourier_is_p0010() {
        HostAnalysisRun::refused(&HostAnalysisRun::transient("3e-3", "harmonics = 5\n"), &["harmonics", "fourier"]);
    }

    #[test]
    fn a_transient_shorter_than_one_period_is_p0010() {
        HostAnalysisRun::refused(&HostAnalysisRun::transient("5e-4", "fourier = 1e3\n"), &["fourier", "stop"]);
        HostAnalysisRun::refused(&HostAnalysisRun::transient("3e-3", "from = 2.5e-3\nfourier = 1e3\n"), &["fourier", "stop"]);
        // exactly one period, as the stop itself and as the difference of two times
        for (stop, from) in [("1e-3", ""), ("3e-3", "from = 2e-3\n")] {
            let run = RunManifest::one(&HostAnalysisRun::transient(stop, &format!("{from}fourier = 1e3\n")));
            assert_eq!(run.fourier, Some(FourierRequest::new(1e3)), "{stop} {from}");
        }
    }

    #[test]
    fn a_fourier_period_longer_than_the_pss_period_is_p0010() {
        let periodic = |fourier: &str| format!("[run.a]\nanalysis = \"pss\"\nperiod = 4e-6\nfourier = {fourier}\n");
        HostAnalysisRun::refused(&periodic("100e3"), &["fourier", "period"]);
        assert_eq!(RunManifest::one(&periodic("250e3")).fourier, Some(FourierRequest::new(250e3)));
    }

    #[test]
    fn fourier_on_another_analysis_is_p0010() {
        let runs = [
            ("op", ""),
            ("dc", "sweep = \"v1.dc\"\nfrom = 0\nto = 1\nstep = 0.1\n"),
            ("ac", "from = 1\nto = 10\npoints = 3\n"),
            ("tf", "input = \"v1\"\noutput = \"out\"\n"),
            ("pz", "input = \"v1\"\noutput = \"out\"\n"),
            ("sens", "wrt = [\"r1.r\"]\n"),
            ("noise", "output = \"out\"\nfrom = 1\nto = 10\npoints = 3\n"),
            ("sp", "ports = [\"a\"]\nfrom = 1\nto = 10\npoints = 3\n"),
        ];
        for (analysis, keys) in runs {
            HostAnalysisRun::refused(&format!("[run.a]\nanalysis = \"{analysis}\"\n{keys}fourier = 1e3\n"), &["fourier", analysis]);
        }
    }

    #[test]
    fn disto_is_refused_naming_fourier() {
        HostAnalysisRun::refused("[run.a]\nanalysis = \"disto\"\n", &["disto", "fourier", "pss"]);
    }

    /// The analyses whose result is no vector over a scale, with the keys each needs.
    const NO_RAW: [(&str, &str); 4] = [
        ("tf", "input = \"v1\"\noutput = \"o\"\n"),
        ("pz", "input = \"v1\"\noutput = \"o\"\n"),
        ("sens", "wrt = [\"r.r\"]\n"),
        ("sp", "ports = [\"a\"]\nfrom = 1\nto = 10\npoints = 3\n"),
    ];

    #[test]
    fn raw_is_refused_for_tf_pz_sens_and_sp() {
        // CLP-07 AC 4: a P0010 at the key's value, naming the key and the analysis
        for (analysis, keys) in NO_RAW {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"{analysis}\"\n{keys}raw = \"a.raw\"\n"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", "\"a.raw\""), "{analysis}");
            assert!(message.contains("`raw`") && message.contains(&format!("`{analysis}`")), "{message}");
        }
        // the other six analyses take it
        for keys in [
            "analysis = \"op\"\n",
            "analysis = \"dc\"\nsweep = \"v1.dc\"\nfrom = 0\nto = 1\nstep = 0.5\n",
            "analysis = \"ac\"\nfrom = 1\nto = 10\npoints = 3\n",
            "analysis = \"transient\"\nstop = 1e-3\n",
            "analysis = \"pss\"\nperiod = 1e-3\n",
            "analysis = \"noise\"\noutput = \"o\"\nfrom = 1\nto = 10\npoints = 3\n",
        ] {
            let spec = RunManifest::one(&format!("[run.a]\n{keys}raw = \"a.raw\"\n"));
            assert_eq!(spec.raw.as_deref(), Some(Path::new("a.raw")), "{keys}");
            assert_eq!(spec.raw_format, RawFormat::Binary, "binary when not said");
        }
    }

    #[test]
    fn raw_format_is_binary_or_ascii() {
        // CLP-06 AC 3
        for (text, format) in [("binary", RawFormat::Binary), ("ascii", RawFormat::Ascii)] {
            let spec = RunManifest::one(&format!("[run.a]\nanalysis = \"op\"\nraw = \"a.raw\"\nraw_format = \"{text}\"\n"));
            assert_eq!(spec.raw_format, format, "{text}");
        }
        let f = RunManifest::fault("[run.a]\nanalysis = \"op\"\nraw = \"a.raw\"\nraw_format = \"ASCII\"\n");
        let (code, message, spanned) = RunManifest::located(&f);
        assert_eq!((code, spanned), ("P0010", "\"ASCII\""));
        assert!(message.contains("`raw_format`") && message.contains("`binary`") && message.contains("`ascii`"), "{message}");
        // a flag is read as the key is
        let flags = RequestOverrides { analysis: Some("op".into()), raw: Some("b.raw".into()), raw_format: Some("ascii".into()), ..RequestOverrides::default() };
        let spec = RunSpec::from_flags("a", &flags).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((spec.raw.as_deref(), spec.raw_format), (Some(Path::new("b.raw")), RawFormat::Ascii));
    }

    #[test]
    fn raw_format_needs_raw() {
        // CLP-06 AC 3
        let f = RunManifest::fault("[run.a]\nanalysis = \"op\"\nraw_format = \"ascii\"\n");
        let (code, message, spanned) = RunManifest::located(&f);
        assert_eq!((code, spanned), ("P0010", "\"ascii\""));
        assert!(message.contains("`raw_format` needs `raw`"), "{message}");
    }

    #[test]
    fn a_plot_path_is_svg_png_or_the_terminal() {
        // CLP-08 AC 3, the accepted side; the case of an extension does not matter
        for (path, target) in [
            ("out/a.svg", PlotTarget::Svg("out/a.svg".into())),
            ("a.PNG", PlotTarget::Png("a.PNG".into())),
            ("-", PlotTarget::Terminal),
        ] {
            let spec = RunManifest::one(&format!("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\nplot = \"{path}\"\n"));
            assert_eq!(spec.plot.as_deref(), Some(Path::new(path)), "the path as written");
            assert_eq!(spec.plot_target(), Some(target), "{path}");
        }
        assert_eq!(RunManifest::one("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\n").plot_target(), None);
    }

    #[test]
    fn a_plot_of_another_extension_is_refused() {
        // CLP-08 AC 3: a P0010 at the value, naming the key and the two extensions
        for path in ["a.pdf", "plot", "a.svg.txt"] {
            let f = RunManifest::fault(&format!("[run.a]\nanalysis = \"transient\"\nstop = 1e-3\nplot = \"{path}\"\n"));
            let (code, message, spanned) = RunManifest::located(&f);
            assert_eq!((code, spanned), ("P0010", format!("\"{path}\"").as_str()));
            assert!(message.contains("`plot`") && message.contains("`.svg`") && message.contains("`.png`"), "{message}");
        }
        let flags = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-3), plot: Some("a.gif".into()), ..RequestOverrides::default() };
        let refused = RunSpec::from_flags("a", &flags).expect_err("a gif");
        assert!(matches!(&refused, Failure::Host { code: "P0010", message } if message.contains("`plot`")), "{refused:?}");
    }
}
