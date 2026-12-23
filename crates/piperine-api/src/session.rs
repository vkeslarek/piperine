//! `Session`: one run request taken from source to a bound circuit of the compiled design. The
//! top is chosen (the `top` key, else the one module without ports of the root crate), the
//! design is type-checked and elaborated, and the transpiler builds it once, calling `rustc`
//! unless the cache holds it. Every failure before an analysis happens here, each
//! naming its stage, and the run's `print` entries are resolved. No analysis ever compiles.

pub(crate) mod host;
pub(crate) mod source;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use piperine_digital_solver::net::DigitalNetId;
use piperine_ir::{BodyId, CarrierRole, ChildValue, Ir};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{Design, DesignDiagnostic, Reflect};
use piperine_language::types::Types;
use piperine_plan::{FusionChoice, PlanNetlist, DeriveParamReads};
use piperine_solver::device_authoring::InitialValue;
use piperine_solver::prelude::{
    AnalogVariable, BranchIdentifier, CircuitInstance, AnalysisContext, Keep, CircuitNet, NodeIdentifier, ParamValue,
    TransferInput, TransientAnalysisOptions,
};
use piperine_transpile::{Compiled, Settings, Transpiler};

mod frequency;
pub(crate) mod observables;
mod operating_point;
pub(crate) mod paths;
mod periodic;
mod run;
mod sensitivity;
mod small_signal;
mod sweep;
mod transient;

use frequency::FrequencyRunner;
use operating_point::OperatingPointRunner;
use periodic::PeriodicRunner;
use run::AnalysisRun;
use sensitivity::SensitivityRunner;
use small_signal::SmallSignalRunner;
use sweep::DcSweepRunner;
use transient::TransientRunner;

use crate::composite::OptionType;
use crate::failure::Failure;
use crate::fusion::{FusionDecision, FusionRunReport};
use crate::noise::{NoiseProbe, NoiseReport};
use crate::held::ApiHeld;
use crate::host::{HostAction, TimedChange, TimedSet};
use crate::metadata::{DeclaredItems, Metadata};
use crate::leaf_input::LeafInput;
use crate::param_text::{ParamText, ParamTextScalar as ParamScalar};
use crate::pins::{PinPins, Unbound};
use crate::params::{Changed, Derive, Params, Underived};
use crate::plot::Plot;
use crate::probe::{NamedFlow, Probe};
use crate::record::{Record, RecordDelivery, RecordSink, Streams};
use crate::record_file::RecordFile;
use crate::table::Table;
use crate::table_file::TableFile;
use crate::project::ApiProject;
use crate::request::{RequestAnalysis, RequestOptions, RunSpec};
use crate::source::NodeSources;
use crate::statistics::TransientStatistics;
use crate::compile_timing::{CompileStage, CompileTiming, FrontEndTiming, StageClock};
use crate::run_timing::{RunTiming, StepStamps};

/// How the design of a session was built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionBuilt {
    /// `rustc` built it now; `source` is the generated Rust.
    Compiled {
        /// Path to the generated Rust source.
        source: PathBuf,
    },
    /// The cache held it; `source` is the generated Rust.
    Cached {
        /// Path to the generated Rust source.
        source: PathBuf,
    },
}

/// A compiled design, ready to run one request. The fields drop in order: the
/// circuit, which holds the loaded library's modules, before the library.
pub struct Session {
    pub(crate) circuit: Option<CircuitInstance>,
    pub(crate) ir: Arc<Ir>,
    pub(crate) compiled: Compiled,
    top: String,
    spec: RunSpec,
    probes: Vec<Probe>,
    /// The param a `dc` run sweeps, resolved against the design.
    swept: Option<ParamPath>,
    /// The record streams of the design, filtered by the run's `streams`.
    pub(crate) streams: Streams,
    /// The table the run gave, kept when the request has `plot`: the plot draws the rows the
    /// run prints (as amended).
    plotted: Option<Table>,
    /// The context every analysis of the run takes, built from the run's options.
    context: AnalysisContext,
    /// The source and the node of a `tf` or `pz` run, resolved against the design.
    transfer: Option<Transfer>,
    /// The output and input a `noise` run resolved at open.
    noise: Option<NoiseProbe>,
    /// The report of the `noise` run this session took.
    noise_report: Option<NoiseReport>,
    /// The params a `sens` run differentiates by, resolved against the design, in the order given.
    with_respect_to: Vec<ParamPath>,
    /// The host's drives due after the start of the transient, in the order given.
    pub(crate) actions: Vec<HostAction>,
    /// The `set`s the host scheduled after the start, as given: their changes are derived in time
    /// order, against the table as of each one's time, when a call adds one and when the run starts.
    pub(crate) timed_sets: Vec<TimedSet>,
    /// The node ports of the top the host has given a source (§23.1 rule 1).
    pub(crate) sources: NodeSources,
    /// The value of every param of every instance, which a `set` keeps with what derives from it.
    pub(crate) params: Params,
    /// The counts of the transient this session took, `None` before it and for any other analysis.
    statistics: Option<TransientStatistics>,
    /// When the steps of the running transient were observed; taken into `run_timing` as the run returns.
    pub(crate) step_stamps: Option<Rc<RefCell<StepStamps>>>,
    /// How long the phases of the last transient run took.
    run_timing: Option<RunTiming>,
    /// How long each stage of this session's open took.
    compile_timing: CompileTiming,
    /// How many rows of the table the run's `table_file` holds, once the run has written it.
    table_rows: Option<u64>,
    /// Whether the run is fused, and the report of the design's fusion plan.
    fusion: FusionRunReport,
    /// What the source of the design declares, for the metadata's lists of aliases and of `pub` items.
    declared: DeclaredItems,
    /// The warnings of the check, each rendered against its file.
    warnings: Vec<String>,
    /// Whether a warning of the run fails it.
    deny_warnings: bool,
}

/// What the front end made of a run: the elaborated design and what it warned about.
pub(crate) struct FrontEnd {
    /// The elaborated design.
    pub(crate) ir: Arc<Ir>,
    /// The name of the top module.
    pub(crate) top: String,
    /// What the source of the design declares.
    pub(crate) declared: DeclaredItems,
    /// The warnings of the check, each rendered against its file.
    pub(crate) warnings: Vec<String>,
    /// The time of the load, check and elaboration stages.
    pub(crate) timing: FrontEndTiming,
}

/// The input and the output of a `tf` or `pz` run, by what the solver knows them by.
#[derive(Debug, Clone)]
struct Transfer {
    /// What `input` names: the branch of a voltage source, or the two nodes of a current source.
    input: TransferInput,
    output: NodeIdentifier,
}

/// A param of an instance of the design, by the instance's full path.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamPath {
    /// Full path of the instance owning the parameter.
    pub instance: String,
    /// Parameter name within the instance.
    pub param: String,
}

impl ParamPath {
    /// `entry`, `<instance>.<param>` split at the last dot, the instance in full or relative to
    /// `top`; `E0801` when it names no param of an instance of `ir`.
    pub fn resolve(ir: &Ir, top: &str, entry: &str) -> Result<ParamPath, Failure> {
        let nothing = |why: &str| Failure::Host { code: "E0801", message: format!("`{entry}` names no param of the design: {why}") };
        let (path, param) = entry.rsplit_once('.').ok_or_else(|| nothing("a param path is <instance>.<param>"))?;
        let instances = [path.to_string(), format!("{top}.{path}")];
        let Some(instance) = instances.iter().find_map(|p| ir.instance_at(p)) else {
            let missing = || paths::PrunedPlacement::refusal(ir, top, entry).unwrap_or_else(|| nothing("no instance of that path"));
            let operator = instances.iter().find_map(|p| ir.operator_at(p)).ok_or_else(missing)?;
            return Err(ParamPath::refuse_operator(&operator, param));
        };
        if !instance.body().params().iter().any(|p| p.name == param && !p.is_inherited()) {
            return Err(nothing(&format!("the instance `{}` has no param `{param}`", instance.path())));
        }
        Ok(ParamPath { instance: instance.path().to_string(), param: param.to_string() })
    }

    /// The refusal of a write of `param` of `operator`: its value is fixed when the design is elaborated, in the code of the body that
    /// holds it (`E0803`); `E0801` when the operator has no such param.
    fn refuse_operator(operator: &piperine_ir::OperatorHandle<'_>, param: &str) -> Failure {
        let (path, placer) = (operator.path(), operator.placer());
        if !operator.params().iter().any(|declared| declared.name == param) {
            return Failure::Host { code: "E0801", message: format!("`{path}.{param}` names no param of the design: the instance `{path}` has no param `{param}`") };
        }
        let message = format!("`{path}.{param}` is a param of an instance of a module with a result: its value is fixed at elaboration, so a host cannot set it; give the placement a param of `{}` and set that", placer.path());
        Failure::Host { code: "E0803", message }
    }

    /// The full path, `<instance>.<param>`.
    pub fn label(&self) -> String {
        format!("{}.{}", self.instance, self.param)
    }

    /// Whether this param is structural: its value selects the body at elaboration.
    pub fn is_structural(&self, ir: &Ir) -> bool {
        ir.instance_at(&self.instance).and_then(|i| i.body().params().iter().find(|p| p.name == self.param).map(|p| p.structural)).unwrap_or(false)
    }

    /// Whether this param is a `str`, whose value is fixed at elaboration.
    fn is_text(&self, ir: &Ir) -> bool {
        ir.instance_at(&self.instance).and_then(|i| i.body().params().iter().find(|p| p.name == self.param).map(|p| p.value_type == piperine_ir::ValueType::Text)).unwrap_or(false)
    }

    /// The path of the instance a read of which took this param's value at elaboration (§8.2.8), if any.
    fn reader(&self, ir: &Ir) -> Option<String> {
        let reads = |path: &str, frozen: &piperine_ir::FrozenParam| frozen.param == self.param && format!("{path}.{}", frozen.instance) == self.instance;
        ir.instances().find(|instance| instance.body().frozen_params().iter().any(|frozen| reads(instance.path(), frozen))).map(|instance| instance.path().to_string())
    }

    /// `E0803` when a read took this param's value at elaboration: a write after the session opened (a `set`, a sweep, a
    /// sensitivity) would reach the child and not that read.
    pub fn refuse_read_at_elaboration(&self, ir: &Ir) -> Result<(), Failure> {
        match self.reader(ir) {
            Some(reader) => Err(Failure::Host { code: "E0803", message: format!("`{}` is read by `{reader}`, which took its value when the design was elaborated, so a write after the session opened would not reach that read: give it as a run param (before `open`), which elaborates anew", self.label()) }),
            None => Ok(()),
        }
    }

    /// `E0803` when this param is structural: a structural param selects the body at elaboration,
    /// so a write of it after the session opened (a `set` at any time, a sweep of it) would run
    /// the variant of its old value; it is refused (§23.1 rule 7). Its value before the run is a
    /// request param, an elaboration input.
    pub fn refuse_structural(&self, ir: &Ir) -> Result<(), Failure> {
        let structural = ir.instance_at(&self.instance).and_then(|i| i.body().params().iter().find(|p| p.name == self.param).map(|p| p.structural));
        match structural {
            Some(true) => Err(Failure::Host { code: "E0803", message: format!("`{}` is a structural param: its value selects the body at elaboration, so a write after the session opened would run the old variant: give it as a request param (before `open`) or re-elaborate", self.label()) }),
            _ => self.refuse_read_at_elaboration(ir),
        }
    }

    /// The params of the children of this param's instance whose placement derives them from it
    /// (`ChildValue::Expression` reading this param), each as `<child>.<param>`, or as the number of copies of the child it counts in; empty when none does.
    pub fn derived(&self, ir: &Ir) -> Vec<String> {
        let Some(instance) = ir.instance_at(&self.instance) else { return Vec::new() };
        let body = instance.body();
        let Some(index) = body.params().iter().position(|p| p.name == self.param) else { return Vec::new() };
        let mut derived = Vec::new();
        for (at, child) in body.children().iter().enumerate() {
            for (param, value) in body.child_params(at) {
                let ChildValue::Expression(expr) = value else { continue };
                if DeriveParamReads::reads(ir, *expr, index as u32) {
                    let given = ir.body(child.body).params().get(*param as usize);
                    derived.push(match given {
                        // the param an instance above gives to count its copies (§8.5.6) has no name of the source
                        Some(given) if given.is_inherited() => format!("the number of copies of `{}`", child.name),
                        given => format!("{}.{}", child.name, given.map_or("?", |p| p.name.as_str())),
                    });
                }
            }
        }
        derived
    }
}

/// A param, or one leaf of a composite param, as a host names it: `Top.r`, `Top.f.num[2]`,
/// `Top.p.x`, `Top.t.0`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamTarget {
    /// The param.
    pub param: ParamPath,
    /// The leaf of a composite param, as its layout names it; `None` for a param of one value.
    pub leaf: Option<String>,
}

impl ParamTarget {
    /// `entry` as a param of `ir`, or as a leaf of a composite param (`<instance>.<param>.<leaf>`,
    /// the instance in full or relative to `top`). `E0801` when it names neither; a composite
    /// param named without a leaf is `E0802` listing its leaves.
    pub fn resolve(ir: &Ir, top: &str, entry: &str) -> Result<ParamTarget, Failure> {
        match ParamPath::resolve(ir, top, entry) {
            Ok(param) => {
                let composite = ir.instance_at(&param.instance).and_then(|i| i.body().params().iter().find(|p| p.name == param.param).map(|p| ir.is_composite_value(&p.value_type)));
                if composite == Some(true) {
                    return Err(Failure::Host { code: "E0802", message: format!("`{entry}` is a composite param: name one of its leaves, `{entry}.<leaf>`") });
                }
                Ok(ParamTarget { param, leaf: None })
            }
            Err(named) => ParamTarget::leaf(ir, top, entry).ok_or(named),
        }
    }

    /// `entry` as a `--param` text names it: a whole param (of any type, a composite included: its type reads the text) or,
    /// failing that, a leaf of a composite param. `E0801` when it names neither.
    pub fn resolve_text(ir: &Ir, top: &str, entry: &str) -> Result<ParamTarget, Failure> {
        match ParamPath::resolve(ir, top, entry) {
            Ok(param) => Ok(ParamTarget { param, leaf: None }),
            Err(named) => ParamTarget::leaf(ir, top, entry).ok_or(named),
        }
    }

    /// `E0803` for a run param the elaboration cannot hand to a read that took the value: one read by an instance below the
    /// top, whose body its instances share, or one leaf of a composite param.
    fn refuse_unreached_run_param(&self, ir: &Ir) -> Result<(), Failure> {
        let Some(reader) = self.param.reader(ir) else { return Ok(()) };
        if reader == ir.top().path() && self.leaf.is_none() {
            return Ok(());
        }
        Err(Failure::Host { code: "E0803", message: format!("`{}` is read by `{reader}`, which took its value when the design was elaborated, and a run param reaches such a read only for a whole param read by the top: give the value in the source", self.param.label()) })
    }

    /// `entry` as `<instance>.<param><leaf>`: the longest instance path, then a composite param of
    /// it, then what remains as the leaf (`num[2]`, `x`, `0`, `[1]`).
    fn leaf(ir: &Ir, top: &str, entry: &str) -> Option<ParamTarget> {
        let segments: Vec<&str> = entry.split('.').collect();
        for split in (1..segments.len()).rev() {
            let path = segments[..split].join(".");
            let rest = segments[split..].join(".");
            let name_end = rest.find(['.', '[']).unwrap_or(rest.len());
            let (name, leaf) = rest.split_at(name_end);
            let leaf = leaf.strip_prefix('.').unwrap_or(leaf);
            let Some(instance) = [path.clone(), format!("{top}.{path}")].into_iter().find_map(|p| ir.instance_at(&p)) else { continue };
            if leaf.is_empty() || !instance.body().params().iter().any(|p| p.name == name && ir.is_composite_value(&p.value_type)) {
                continue;
            }
            return Some(ParamTarget { param: ParamPath { instance: instance.path().to_string(), param: name.to_string() }, leaf: Some(leaf.to_string()) });
        }
        None
    }

    /// The full path, `<instance>.<param>` and the leaf.
    pub fn label(&self) -> String {
        match &self.leaf {
            Some(leaf) => format!("{}.{leaf}", self.param.label()),
            None => self.param.label(),
        }
    }
}

impl Session {
    /// Writes `input` to `leaf` of the composite param `path` names, exactly at any width: the whole value after the write is
    /// checked against the param's `where` (`E0317`) before anything is changed, then written.
    pub(crate) fn set_leaf(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, path: &ParamPath, leaf: &str, input: &LeafInput) -> Result<(), Failure> {
        let change = table.leaf_change(&path.instance, &path.param, leaf, input)?;
        Session::write_composite(table, derive, circuit, path, &change.label(), change.bytes, &input.shown())
    }

    /// Writes `text` to the param `path` names as its type reads it (D24): an integer
    /// literal, a variant name, `None` or a value of `T`. A refusal changes nothing (`E0802`). An integer an
    /// `f64` cannot hold is written as its exact pin bytes.
    pub(crate) fn set_text_param(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, ir: &Ir, path: &ParamPath, text: &str) -> Result<(), Failure> {
        Session::write_text(table, derive, circuit, ir, path, text).map_err(|failure| Session::name_text(failure, &path.label(), text))
    }

    /// `failure`, when it is the refusal of a write (`E0802`: "`<label>` refuses the value ..."), as the user's own text states it:
    /// the param and the text they gave (`Open`, `Some(0.5)`), never the tag or the leaf the text became.
    fn name_text(failure: Failure, label: &str, text: &str) -> Failure {
        match failure {
            Failure::Host { code: "E0802", message } => match message.split_once("refuses the value ").and_then(|(_, rest)| rest.split_once(": ")) {
                Some((_, reason)) => Failure::Host { code: "E0802", message: format!("`{label}` refuses the value `{text}`: {reason}") },
                None => Failure::Host { code: "E0802", message },
            },
            other => other,
        }
    }

    /// [`Session::set_text_param`] before its refusals are renamed.
    fn write_text(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, ir: &Ir, path: &ParamPath, text: &str) -> Result<(), Failure> {
        let read = ParamText::read(ir, path, text)?;
        match read {
            ParamText::Exact { bytes } => Session::write_exact(table, derive, circuit, path, bytes, text),
            ParamText::Pattern { bytes } => Session::write_composite(table, derive, circuit, path, &path.label(), bytes, text),
            ParamText::Whole(scalar) => match scalar.exact_real() {
                Some(value) => Session::set_param(table, derive, circuit, path, value),
                None => Session::set_exact_integer(table, derive, circuit, path, scalar),
            },
            ParamText::Option { leaves } => Session::write_option(table, derive, circuit, path, &leaves, text),
        }
    }

    /// Writes the leaves of the `Option` param `path` names, each tag down to the payload (`text` is what the host gave): all on
    /// a copy of the table, so the param changes once, whole.
    fn write_option(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, path: &ParamPath, leaves: &[(String, LeafInput)], text: &str) -> Result<(), Failure> {
        let mut working = table.clone();
        let mut bytes = Vec::new();
        for (leaf, input) in leaves {
            let change = working.leaf_change(&path.instance, &path.param, leaf, input)?;
            working.apply_leaf(&change);
            bytes = change.bytes;
        }
        Session::write_composite(table, derive, circuit, path, &path.label(), bytes, text)
    }

    /// Writes `value`, a point of a sweep, to the param `path` names: a real param holds it, an `Option` param holds `Some` of
    /// it (§3.2.3: a value of `T` given where an `Option<T>` is expected is `Some` of it), so a source's `dc: Option<f64>` is
    /// swept as a real one is (§8.3).
    pub(crate) fn set_swept(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, ir: &Ir, path: &ParamPath, value: f64) -> Result<(), Failure> {
        let leaves = Session::param_type(ir, path).and_then(|ty| OptionType::some_leaves(ir, &ty, "", LeafInput::Number(value)));
        match leaves {
            Some(leaves) => Session::write_option(table, derive, circuit, path, &leaves, &format!("Some({value})")),
            None => Session::set_param(table, derive, circuit, path, value),
        }
    }

    /// The type of the param `path` names in `ir`; `None` when it names none.
    fn param_type(ir: &Ir, path: &ParamPath) -> Option<piperine_ir::ValueType> {
        ir.instance_at(&path.instance).and_then(|instance| instance.body().params().iter().find(|param| param.name == path.param).map(|param| param.value_type.clone()))
    }

    /// Writes the exact `bytes` of a param of a number width to its pin and into the table (`text` is what the host gave).
    fn write_exact(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, path: &ParamPath, bytes: Vec<u8>, text: &str) -> Result<(), Failure> {
        let changes = table.changes_exact(&path.instance, &path.param, bytes, text, derive)?;
        let absorbed = table.absorbs(&path.instance, &path.param);
        let mut write = |change: &Changed| {
            if Session::unwritten(circuit, change, absorbed) {
                return Ok(());
            }
            circuit.write(&change.instance, &change.param, change.param_value())
        };
        table.write_changes(&changes, &mut write)
    }

    /// Writes an integer no `f64` holds exactly to its pin as the pin's own bytes, and recomputes what a placement derives from it from
    /// those bytes (§8.1.23).
    fn set_exact_integer(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, path: &ParamPath, scalar: ParamScalar) -> Result<(), Failure> {
        let ParamScalar::Integer(value) = scalar else { return Ok(()) };
        let changes = table.changes_integer(&path.instance, &path.param, value, derive)?;
        let absorbed = table.absorbs(&path.instance, &path.param);
        let mut write = |change: &Changed| {
            if Session::unwritten(circuit, change, absorbed) {
                return Ok(());
            }
            circuit.write(&change.instance, &change.param, change.param_value())
        };
        table.write_changes(&changes, &mut write)
    }

    /// Writes the `--param` entry `text` of `target`: a leaf of a composite takes a number or a flag, a whole param is read
    /// by its type. A structural param is an elaboration input already used, so the text is only checked against its type.
    pub(crate) fn set_target_text(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, ir: &Ir, target: &ParamTarget, text: &str) -> Result<(), Failure> {
        match &target.leaf {
            Some(leaf) => {
                Session::set_leaf(table, derive, circuit, &target.param, leaf, &LeafInput::Text(text.to_string()))
            }
            None if target.param.is_structural(ir) => ParamText::read(ir, &target.param, text).map(|_| ()),
            None => Session::set_text_param(table, derive, circuit, ir, &target.param, text),
        }
    }

    /// Checks the composite param `path` holding `bytes` against its `where` (`E0317`), writes it to `circuit` and takes it into
    /// `table`; `label` is what was written (the param, or one leaf of it) and `shown` the value as the host gave it, for the
    /// refusals.
    fn write_composite(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, path: &ParamPath, label: &str, bytes: Vec<u8>, shown: &str) -> Result<(), Failure> {
        let value = ParamValue::Bytes(bytes.clone());
        let changes = table.changes_composite(&path.instance, &path.param, bytes, shown, derive)?;
        let absorbed = table.absorbs(&path.instance, &path.param);
        // the `where` of the param is checked where a device pin holds it; a param no pin holds is not written
        if circuit.holds(&path.instance, &path.param) {
            circuit.check(&path.instance, &path.param, &value).map_err(|text| {
                if text.contains("is refused, where condition") {
                    Failure::Host { code: "E0317", message: format!("the `where` of the param `{}.{}` is false for the value {shown} written at `{label}`", path.instance, path.param) }
                } else {
                    Failure::Host { code: "E0802", message: format!("`{label}` refuses the value {shown}: {text}") }
                }
            })?;
        }
        let mut write = |changed: &Changed| {
            if Session::unwritten(circuit, changed, absorbed) {
                return Ok(());
            }
            circuit.write(&changed.instance, &changed.param, changed.param_value())
        };
        table.write_changes(&changes, &mut write)
    }
}

impl Session {
    /// `spec` of `project`, from source to a bound circuit of the compiled design; `settings` locate `rustc` and the cache.
    pub fn open(project: &ApiProject, spec: &RunSpec, settings: &Settings) -> Result<Session, Failure> {
        Session::open_announced(project, spec, settings, &mut |_| {})
    }

    /// [`Session::open`], calling `compiling` with the top's name once, before `rustc` runs, when
    /// the transpiler builds a design the cache does not hold: a host says so
    /// while the build runs, not after.
    pub fn open_announced(project: &ApiProject, spec: &RunSpec, settings: &Settings, compiling: &mut dyn FnMut(&str)) -> Result<Session, Failure> {
        let opening = std::time::Instant::now();
        let FrontEnd { ir, top, declared, warnings, timing: front } = Session::elaborate(project, spec)?;
        let probes = Session::probes_of(&ir, spec)?;
        let ir = Session::with_observed(ir, &probes);
        let mut streams = Streams::of(ir.clone());
        streams.keep(&spec.streams)?;
        let swept = Session::swept_of(&ir, spec)?;
        // every param path resolves before anything compiles: a typo costs no `rustc`
        let texts = spec.param_texts.iter().map(|(entry, text)| Ok((ParamTarget::resolve_text(&ir, ir.top().path(), entry)?, text.as_str()))).collect::<Result<Vec<_>, Failure>>()?;
        let params = spec.params.iter().map(|(entry, value)| Ok((ParamTarget::resolve(&ir, ir.top().path(), entry)?, entry, *value))).collect::<Result<Vec<_>, Failure>>()?;
        for target in texts.iter().map(|(target, _)| target).chain(params.iter().map(|(target, _, _)| target)) {
            target.refuse_unreached_run_param(&ir)?;
        }
        let mut context = Session::context_of(&spec.options);
        let nodeset = Session::nodeset_of(&ir, spec)?;
        let (transfer, wrt) = Session::small_signal_of(&ir, spec, &probes)?;
        let noise = match &spec.analysis {
            RequestAnalysis::Noise { output, input, .. } => Some(NoiseProbe::resolve(&ir, ir.top().path(), output, input.as_deref())?),
            _ => None,
        };
        let session_parameters = crate::parameters::SessionParameters::of(&ir, &spec.options);
        let decision = FusionDecision::of(&spec.options, &ir);
        let netlist = Session::netlist_of(&ir, &spec.options, &session_parameters, decision.choice(&spec.options));
        let (mut circuit, compiled) = Session::bind(&ir, &netlist, settings, &top, compiling)?;
        let fusion = FusionRunReport::of(decision, &spec.options, compiled.fusion(), compiled.fusion().report(&ir));
        // the nodeset is the first iterate of every operating point the run takes, whichever analysis
        // takes it: it rides in the context, which the solver hands each of them
        context.nodeset = Session::seeds(&circuit, &nodeset)?;
        let table = Session::initial_params(&ir, &params, &texts, &compiled, &mut circuit)?;
        let compile_timing = CompileTiming::of(&front, compiled.report(), opening.elapsed());
        Ok(Session { circuit: Some(circuit), ir, compiled, top, spec: spec.clone(), probes, swept, streams, plotted: None, context, transfer, noise, noise_report: None, with_respect_to: wrt, actions: Vec::new(), timed_sets: Vec::new(), sources: NodeSources::default(), params: table, statistics: None, step_stamps: None, run_timing: None, compile_timing, table_rows: None, fusion, declared, warnings, deny_warnings: project.denies_warnings() })
    }

    /// The param a `dc` run sweeps, resolved against the design; none for any other analysis.
    fn swept_of(ir: &Ir, spec: &RunSpec) -> Result<Option<ParamPath>, Failure> {
        Ok(match &spec.analysis {
            RequestAnalysis::Dc { sweep, .. } => {
                let path = ParamPath::resolve(ir, ir.top().path(), sweep)?;
                // a sweep of a key param needs one elaboration per value (GAPS: owned by
                // sweeps-montecarlo-optimization): refused before anything compiles
                path.refuse_structural(ir)?;
                Some(path)
            }
            _ => None,
        })
    }

    /// The design compiled (or found in the cache) and bound to a circuit, with its library.
    fn bind(ir: &Arc<Ir>, netlist: &Option<PlanNetlist<'_>>, settings: &Settings, top: &str, compiling: &mut dyn FnMut(&str)) -> Result<(CircuitInstance, Compiled), Failure> {
        let transpiler = Transpiler::new(ir.clone()).map_err(|e| Failure::Backend(e.to_string()))?;
        let compiled = transpiler.compile_announced(settings, &mut || compiling(top)).map_err(|e| Failure::Backend(e.to_string()))?;
        // the compiled design owns what the bind reads: the transpiler's plans are dropped before the circuit is bound,
        // so the two never live together
        drop(transpiler);
        let circuit = match netlist {
            Some(netlist) => netlist.circuit(&compiled),
            None => compiled.circuit(),
        };
        let circuit = circuit.map_err(|e| Failure::Backend(format!("the compiled design cannot bind: {e}")))?;
        Ok((circuit, compiled))
    }

    /// What gives the derived params of a design: its compiled library, or `Underived` when nothing was compiled, which refuses
    /// every derive by name (`E0802`).
    fn derive_of(compiled: Option<&Compiled>) -> &dyn Derive {
        match compiled {
            Some(compiled) => compiled,
            None => &Underived,
        }
    }

    /// The table of every param with the run's values written: the params, then the flags', in the
    /// order given. The design's own check may refuse a value, and then no analysis runs.
    fn initial_params(ir: &Ir, params: &[(ParamTarget, &String, f64)], texts: &[(ParamTarget, &str)], compiled: &Compiled, circuit: &mut CircuitInstance) -> Result<Params, Failure> {
        let derive: &dyn Derive = compiled;
        let mut table = Params::with_plan(ir, compiled.derive_plan().clone());
        for (path, _, value) in params {
            match &path.leaf {
                Some(leaf) => Session::set_leaf(&mut table, derive, circuit, &path.param, leaf, &LeafInput::Number(*value))?,
                None => {
                    table.refuse_unfit(&path.param.instance, &path.param.param, *value)?;
                    Session::set_param(&mut table, derive, circuit, &path.param, *value)?
                }
            }
        }
        for (target, text) in texts {
            Session::set_target_text(&mut table, derive, circuit, ir, target, text)?;
        }
        Ok(table)
    }

    /// Sets `path` to `value` on `circuit` and, through `table`, every param derived from it, in
    /// instance order (X9). A param no device pin holds is not written on a device, whether it is derived,
    /// others derive from it, or nothing reads it and it has no `where`; what derives from it is written. A refusal
    /// changes nothing (`E0802`).
    pub(crate) fn set_param(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, path: &ParamPath, value: f64) -> Result<(), Failure> {
        let absorbed = table.absorbs(&path.instance, &path.param);
        let mut write = |change: &Changed| {
            if Session::unwritten(circuit, change, absorbed) {
                return Ok(());
            }
            circuit.write(&change.instance, &change.param, change.param_value())
        };
        table.set(&path.instance, &path.param, value, derive, &mut write).map(|_| ())
    }

    /// Whether `change` is left unwritten: no device pin holds the param, and it is itself
    /// derived or the table takes it alone (`absorbed`, [`Params::absorbs`]). A pinless param
    /// with a `where` no pin can check is still written, so the circuit's refusal names it.
    pub(crate) fn unwritten(circuit: &dyn PinPins, change: &Changed, absorbed: bool) -> bool {
        !circuit.holds(&change.instance, &change.param) && (change.derived || absorbed)
    }

    /// The context a run's options give: the solver's own default with each given option in its
    /// place; `temp` is Celsius in the run and Kelvin in the solver.
    pub(crate) fn context_of(options: &RequestOptions) -> AnalysisContext {
        let mut context = AnalysisContext::default();
        let tolerances = &mut context.tolerances;
        for (given, slot) in [
            (options.reltol, &mut tolerances.reltol),
            (options.abstol, &mut tolerances.abstol),
            (options.vntol, &mut tolerances.vntol),
            (options.trtol, &mut tolerances.trtol),
        ] {
            if let Some(value) = given {
                *slot = value;
            }
        }
        if let Some(celsius) = options.temp {
            tolerances.set_temperature(celsius + 273.15);
        }
        if let Some(rounds) = options.maxrounds {
            context.max_rounds = rounds;
        }
        context
    }

    /// The netlist that binds the design when the run gives a `resolution`, a `maxmicro`, the design reads session
    /// parameters or the run is fused (`fusion` is `FusionChoice::Units`); `None` leaves the compiled design's own `circuit()`,
    /// which is what a run with none of these has always used.
    fn netlist_of<'a>(ir: &'a Ir, options: &RequestOptions, session_parameters: &[(String, f64)], fusion: FusionChoice) -> Option<PlanNetlist<'a>> {
        if options.resolution.is_none() && options.maxmicro.is_none() && options.time_point_rule.is_none() && session_parameters.is_empty() && fusion == FusionChoice::Members {
            return None;
        }
        let mut netlist = PlanNetlist::new(ir).with_session_parameters(session_parameters).with_fusion(fusion);
        if let Some(seconds) = options.resolution {
            netlist = netlist.with_resolution(seconds);
        }
        if let Some(bound) = options.maxmicro {
            netlist = netlist.with_microsteps(bound as usize);
        }
        if let Some(rule) = options.time_point_rule {
            netlist = netlist.with_time_point_rule(rule);
        }
        Some(netlist)
    }

    /// What the `tf`, `pz` and `sens` requests name, resolved against `ir` before anything compiles:
    /// the voltage source `input` (`E0801` for an instance with no source flow, or several, as `i(source)`), the node `output` (`E0801`), the `wrt` params (`E0801`; `P0010` for one a child
    /// derives a param from), and for `sens` that no printed signal is a discrete net (`P0010`).
    fn small_signal_of(ir: &Ir, spec: &RunSpec, probes: &[Probe]) -> Result<(Option<Transfer>, Vec<ParamPath>), Failure> {
        let top = ir.top().path();
        let full = |entry: &str| [entry.to_string(), format!("{top}.{entry}")];
        match &spec.analysis {
            RequestAnalysis::Tf { input, output } | RequestAnalysis::Pz { input, output } => {
                if let Some(entry) = spec.print.first() {
                    let message = format!("`{entry}` is named by `print`, but a `{}` run reports its transfer and its poles and zeros, not probes: an entry of `print` is refused rather than dropped", spec.analysis.name());
                    return Err(Failure::Host { code: "P0010", message });
                }
                let named = NamedFlow::of(ir, top, input, input).ok_or_else(|| Failure::Host { code: "E0801", message: format!("`input` names no instance of the design: `{input}`") })?;
                // the branch `i(<input>)` reads (`NamedFlow`): a private flow unknown is a voltage source's, a plain flow
                // contribution a current source, excited at its two nodes
                let NamedFlow { holder: instance, source, .. } = named?;
                let transfer_input = if source.private {
                    TransferInput::Voltage(BranchIdentifier::new(instance.path().to_string(), format!("b{}.flow", source.branch)))
                } else {
                    let branch = &instance.body().branches()[source.branch];
                    TransferInput::Current { plus: Probe::node_of_terminal(&instance, branch.plus)?, minus: Probe::node_of_terminal(&instance, branch.minus)? }
                };
                let node = full(output).into_iter().find_map(|path| ir.node_at(&path));
                let node = node.ok_or_else(|| Failure::Host { code: "E0801", message: format!("`output` names no node of the design: `{output}`") })?;
                Ok((Some(Transfer { input: transfer_input, output: NodeIdentifier::Anonymous(node.id().index()) }), Vec::new()))
            }
            RequestAnalysis::Sensitivity { with_respect_to: wrt } => {
                if let Some(path) = probes.iter().find_map(|probe| match probe { Probe::Net { path, .. } | Probe::Shaped { path, .. } | Probe::Param { path, .. } | Probe::Empty { path } | Probe::Constant { path, .. } => Some(path.clone()), Probe::Term { path, .. } => Some(format!("i({path})")), Probe::Variable { path, .. } => Some(path.clone()), _ => None }) {
                    let message = format!("`{path}` is a discrete net, a param, a flow term or an operating-point variable: a `sens` run differentiates nodes and flows, not a discrete value");
                    return Err(Failure::Host { code: "P0010", message });
                }
                let params = wrt.iter().map(|entry| ParamPath::resolve(ir, top, entry)).collect::<Result<Vec<_>, Failure>>()?;
                for param in &params {
                    // a `str` param has no number to differentiate by, and no write moves it
                    if param.is_text(ir) {
                        return Err(Params::fixed_text(&param.label()));
                    }
                    param.refuse_read_at_elaboration(ir)?;
                    let derived = param.derived(ir);
                    if !derived.is_empty() {
                        let message = format!(
                            "`wrt` names `{}`, from which the params {} derive: the solver's finite difference writes one instance only, so the derivative would skip them",
                            param.label(),
                            derived.join(", ")
                        );
                        return Err(Failure::Host { code: "P0010", message });
                    }
                }
                Ok((None, params))
            }
            _ => Ok((None, Vec::new())),
        }
    }

    /// The `nodeset` entries of `spec`, each resolved to a node of `ir` (`E0801` for one that
    /// names none).
    fn nodeset_of(ir: &Ir, spec: &RunSpec) -> Result<Vec<(NodeIdentifier, f64, String)>, Failure> {
        let top = ir.top().path();
        spec.options
            .nodeset
            .iter()
            .map(|(entry, value)| {
                let node = [entry.clone(), format!("{top}.{entry}")].iter().find_map(|path| ir.node_at(path));
                let node = node.ok_or_else(|| Failure::Host { code: "E0801", message: format!("the nodeset entry `{entry}` names no node of the design") })?;
                Ok((NodeIdentifier::Anonymous(node.id().index()), *value, entry.clone()))
            })
            .collect()
    }

    /// The nodeset as the first Newton iterate of `circuit`'s operating points.
    fn seeds(circuit: &CircuitInstance, nodeset: &[(NodeIdentifier, f64, String)]) -> Result<Vec<InitialValue<piperine_solver::prelude::AnalogReference, f64>>, Failure> {
        nodeset
            .iter()
            .map(|(id, value, entry)| {
                let reference = circuit.netlist().reference_for(&AnalogVariable::Node(id.clone()));
                let reference = reference.ok_or_else(|| Failure::Backend(format!("the nodeset entry `{entry}` is no unknown of the circuit")))?;
                Ok(InitialValue { reference: reference.clone(), value: *value })
            })
            .collect()
    }

    /// How the steps of this session's transient were spent: `None` before it ran, and for any
    /// analysis but a transient.
    pub fn statistics(&self) -> Option<&TransientStatistics> {
        self.statistics.as_ref()
    }

    /// How long the setup, the steps and the teardown of the transient run took; `None` before the run and for
    /// another analysis.
    pub fn run_timing(&self) -> Option<RunTiming> {
        self.run_timing
    }

    /// How long each stage of this session's open took: the design loaded, checked and elaborated, planned, printed,
    /// built or found in the cache, its library opened, the circuit bound.
    pub fn compile_timing(&self) -> CompileTiming {
        self.compile_timing
    }

    /// The context every analysis of this session takes.
    pub fn context(&self) -> &AnalysisContext {
        &self.context
    }

    /// The stages before the design is built: the design of `spec` read, every item type-checked, its top
    /// chosen, checked and elaborated. `open` and `ApiProject::check` run the same code, so a check
    /// finds what a run would.
    pub(crate) fn elaborate(project: &ApiProject, spec: &RunSpec) -> Result<FrontEnd, Failure> {
        let mut clock = StageClock::start();
        let design = project.design(spec)?;
        let load = clock.since_last();
        let (design, top, warnings) = Session::checked_design(design, spec, project.denies_warnings())?;
        let check = clock.since_last();
        let (ir, top, declared) = Session::elaborated(design, top, spec)?;
        Ok(FrontEnd { ir, top, declared, warnings, timing: FrontEndTiming { load, check, elaborate: clock.since_last() } })
    }

    /// A loaded design checked: its diagnostics empty, every item typed (reached from the top or not: a run fails as a
    /// check does), its top chosen and checked. The design, its top and its rendered warnings, which are the errors of the
    /// failure when `deny_warnings`.
    fn checked_design(design: Design, spec: &RunSpec, deny_warnings: bool) -> Result<(Design, String, Vec<String>), Failure> {
        if !design.diagnostics().is_empty() {
            let found = design.diagnostics().to_vec();
            return Err(Failure::Diagnostics { stage: "parse", design: Box::new(design), found });
        }
        let warnings = match Types::review_model(&design) {
            Ok(warnings) => warnings,
            Err(found) => return Err(Session::diagnosed("typeck", design, found)),
        };
        let top = Session::top_of(&design, spec)?;
        if let Err(found) = Types::check(&design, &top) {
            return Err(Session::diagnosed("typeck", design, found));
        }
        let (design, warnings) = Session::warned(design, warnings, deny_warnings)?;
        Ok((design, top, warnings))
    }

    /// The warnings of a checked design, each rendered against its file; a failure of the `typeck` stage that holds them as
    /// errors when `deny` and there is one (§0.2).
    pub(crate) fn warned(design: Design, found: Vec<DesignDiagnostic>, deny: bool) -> Result<(Design, Vec<String>), Failure> {
        if deny && !found.is_empty() {
            let denied = found.into_iter().map(|d| DesignDiagnostic { file: d.file, diagnostic: d.diagnostic.denied() }).collect();
            return Err(Session::diagnosed("typeck", design, denied));
        }
        let rendered = found.iter().map(|d| Failure::rendered(&design, d)).collect();
        Ok((design, rendered))
    }

    /// The warnings of the check of this session's design, each rendered against its file.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// A checked design elaborated at `top`. The before-run bindings of key params are elaboration inputs: the
    /// elaborator lowers the variant of their values; every other binding is written after.
    fn elaborated(design: Design, top: String, spec: &RunSpec) -> Result<(Arc<Ir>, String, DeclaredItems), Failure> {
        let bound = piperine_language::elaboration::StructuralOverrides::new(&spec.params).with_texts(&spec.param_texts).with_observed(&spec.print);
        match Elaborator::new(&design).run_with(&top, &bound) {
            Ok(ir) => Ok((Arc::new(ir), top, DeclaredItems::of_design(&design))),
            Err(found) => Err(Session::diagnosed("elaborate", design, found)),
        }
    }

    /// The stages of an open up to `last` and no further: what a bench that times one stage runs at a size whose later
    /// stages it need not pay. The time of each stage run, the others zero; `Build` and `Library` run the compile
    /// whole, `Bind` is [`Session::open`] itself.
    pub fn open_until(project: &ApiProject, spec: &RunSpec, settings: &Settings, last: CompileStage) -> Result<CompileTiming, Failure> {
        if last == CompileStage::Bind {
            return Session::open(project, spec, settings).map(|session| session.compile_timing());
        }
        let mut timing = CompileTiming::default();
        let mut clock = StageClock::start();
        let design = project.design(spec)?;
        timing.set(CompileStage::Load, clock.since_last());
        if last == CompileStage::Load {
            return Ok(timing);
        }
        let (design, top, _) = Session::checked_design(design, spec, project.denies_warnings())?;
        timing.set(CompileStage::Check, clock.since_last());
        if last == CompileStage::Check {
            return Ok(timing);
        }
        let (ir, _, _) = Session::elaborated(design, top, spec)?;
        timing.set(CompileStage::Elaborate, clock.since_last());
        if last == CompileStage::Elaborate {
            return Ok(timing);
        }
        let transpiler = Transpiler::new(ir).map_err(|e| Failure::Backend(e.to_string()))?;
        timing.set(CompileStage::Plan, clock.since_last());
        if last == CompileStage::Plan {
            return Ok(timing);
        }
        if last == CompileStage::Print {
            transpiler.source().map_err(|e| Failure::Backend(e.to_string()))?;
            timing.set(CompileStage::Print, clock.since_last());
            return Ok(timing);
        }
        let compiled = transpiler.compile(settings).map_err(|e| Failure::Backend(e.to_string()))?;
        timing.set_compile(compiled.report());
        Ok(timing)
    }

    /// What a `noise` run measures and refers to, resolved at open; `None` for any other analysis.
    /// Kept for a Rust host that resolves a noise probe before the run (`tests/noise.rs`).
    pub fn noise_probe(&self) -> Option<&NoiseProbe> {
        self.noise.as_ref()
    }

    /// The report of the noise run this session took: its densities, totals and groups; `None`
    /// before the run and for any other analysis.
    pub fn noise_report(&self) -> Option<&NoiseReport> {
        self.noise_report.as_ref()
    }

    /// The top module's name.
    pub fn top(&self) -> &str {
        &self.top
    }

    /// The elaborated design.
    pub fn ir(&self) -> &Ir {
        &self.ir
    }

    /// The request this session runs.
    pub fn spec(&self) -> &RunSpec {
        &self.spec
    }

    /// The columns the result shows: the run's `print` entries resolved, in order, or the top's
    /// own signals and ports when it has none.
    pub fn probes(&self) -> &[Probe] {
        &self.probes
    }

    /// How the design was built: compiled now, or found in the cache.
    pub fn built(&self) -> SessionBuilt {
        if self.compiled.report().cache_hit { SessionBuilt::Cached { source: self.compiled.source_path() } } else { SessionBuilt::Compiled { source: self.compiled.source_path() } }
    }

    /// Whether the run is fused, every reason it is not, and the report of the design's fusion plan: its domains and
    /// each instance left out with its reason.
    pub fn fusion_report(&self) -> &FusionRunReport {
        &self.fusion
    }

    /// The bound circuit, for a host that runs an analysis of its own; `None` once the
    /// session's run has taken it.
    pub fn circuit(&mut self) -> Option<&mut CircuitInstance> {
        self.circuit.as_mut()
    }

    /// The request's analysis on the bound circuit, its result as a table; the records of the
    /// run reach `sink` as the solver delivers them. A session runs once: the analysis takes its
    /// circuit.
    pub fn run(&mut self, sink: Rc<RefCell<dyn RecordSink>>) -> Result<Table, Failure> {
        let entered = std::time::Instant::now();
        let table = self.run_to_table(sink);
        self.run_timing = self.step_stamps.take().and_then(|stamps| stamps.borrow().timing(entered, std::time::Instant::now()));
        table
    }

    /// `run` without its timing: the checks, the analysis and the files.
    fn run_to_table(&mut self, sink: Rc<RefCell<dyn RecordSink>>) -> Result<Table, Failure> {
        if self.spec.options.table_file.is_some() && self.spec.plot.is_some() {
            return Err(Failure::Backend("a table file and a plot cannot both be asked: the plot draws rows the file keeps out of memory".into()));
        }
        if let Some(circuit) = &self.circuit {
            self.sources.require_all(&self.ir)?;
            self.require_inputs(circuit)?;
        }
        let circuit = self.circuit.take().ok_or_else(|| Failure::Backend("this session has already run: open another".into()))?;
        let failure = Rc::new(RefCell::new(None));
        let records = self.spec.options.record_file.as_deref().map(|path| RecordFile::create(path, sink.clone())).transpose()?.map(|file| Rc::new(RefCell::new(file)));
        let sink: Rc<RefCell<dyn RecordSink>> = match &records {
            Some(file) => file.clone(),
            None => sink,
        };
        let delivery = Box::new(RecordDelivery { streams: self.streams.clone(), sink, failure: failure.clone(), recorder: None, finished: Rc::new(RefCell::new(None)), decoded: Record::empty(), deny_warnings: self.deny_warnings });
        let table = self.analysis(circuit, delivery);
        let table = self.write_files(table, records);
        if let (Ok(table), Some(_)) = (&table, &self.spec.plot) {
            self.plotted.get_or_insert_with(|| table.clone());
        }
        // a record that could not be decoded is a defect the run reports first: the records
        // before it were delivered, none after it was guessed
        match failure.borrow_mut().take() {
            Some(broken) => Err(broken),
            None => table,
        }
    }

    /// The end of a run's files: the records buffered are written out, and a table not written as the run went (any analysis but a
    /// transient whose columns are all single values) is written to `table_file` now. A run that failed keeps its own failure.
    fn write_files(&mut self, table: Result<Table, Failure>, records: Option<Rc<RefCell<RecordFile>>>) -> Result<Table, Failure> {
        let flushed = records.map_or(Ok(()), |file| file.borrow_mut().finish());
        let table = table?;
        flushed?;
        let Some(path) = self.spec.options.table_file.clone() else { return Ok(table) };
        if self.table_rows.is_none() {
            self.table_rows = Some(TableFile::write_table(&path, &table)?);
        }
        Ok(table)
    }

    /// How many rows the run wrote to the `table_file` of its options; `None` before the run or when the options name none.
    pub fn table_file_rows(&self) -> Option<u64> {
        self.table_rows
    }

    /// `E0187` naming the first `in` port of the top that holds no value when the analysis starts: no
    /// initial value (`= value`, or the `Default` of its type) and no value the host wrote before
    /// the run (`drive` at 0). Nothing writes such a port, so it has no value to start from.
    fn require_inputs(&self, circuit: &CircuitInstance) -> Result<(), Failure> {
        let top = self.ir.top();
        let silent = top.body().carriers().iter().find(|c| c.role == CarrierRole::In && c.initial_value.is_none() && !circuit.net_written(&format!("{}.{}", top.path(), c.name)));
        match silent {
            Some(port) => Err(Failure::Host {
                code: "E0187",
                message: format!("the `in` port `{}` of the top `{}` has no initial value, no `Default` and no value from the host: give it `= value`, or `drive` it at 0 before the run", port.name, top.path()),
            }),
            None => Ok(()),
        }
    }

    /// The request's analysis on `circuit`, every observation of the solver to `delivery`: the
    /// host's changes due in it are derived first, then the runner of the analysis's family runs.
    fn analysis(&mut self, circuit: CircuitInstance, delivery: Box<RecordDelivery>) -> Result<Table, Failure> {
        let design = self.ir.clone();
        let derive = &self.compiled;
        let changes = Session::timed_changes(&self.params, derive, &circuit, &self.timed_sets)?;
        let held = self.held_params(&circuit, &changes)?;
        let mut timed = std::mem::take(&mut self.actions);
        timed.extend(changes.iter().filter(|c| c.written).map(TimedChange::action));
        let analysis = self.spec.analysis.clone();
        let run = AnalysisRun { session: self, circuit, delivery, design, held, timed };
        match analysis {
            RequestAnalysis::Op => OperatingPointRunner::new(run).solve(),
            RequestAnalysis::Transient { stop, max_step, print_step, from } => TransientRunner::new(run).solve(stop, max_step, print_step, from),
            RequestAnalysis::Dc { from, to, step, .. } => DcSweepRunner::new(run).solve(from, to, step),
            RequestAnalysis::Ac { from, to, grid } => FrequencyRunner::new(run).ac(from, to, grid),
            RequestAnalysis::Noise { from, to, grid, .. } => FrequencyRunner::new(run).noise(from, to, grid),
            RequestAnalysis::Tf { .. } => SmallSignalRunner::new(run).transfer_function(),
            RequestAnalysis::Pz { .. } => SmallSignalRunner::new(run).poles_and_zeros(),
            RequestAnalysis::Pss { period, tstab, max_step, print_step } => PeriodicRunner::new(run).solve(period, tstab, max_step, print_step),
            RequestAnalysis::Sensitivity { .. } => SensitivityRunner::new(run).solve(),
        }
    }

    /// The params `print` names that no net of the circuit holds, and every composite param it names, each with the
    /// value the table gives it and the changes of `timed`: a row reads them from here.
    fn held_params(&self, circuit: &CircuitInstance, timed: &[TimedChange]) -> Result<Vec<ApiHeld>, Failure> {
        let nets = circuit.bound().digital.plan().nets.iter().map(|n| n.name.as_str()).collect::<Vec<_>>();
        self.probes
            .iter()
            .filter_map(|probe| match probe {
                Probe::Param { path, value_type: ty } if !nets.contains(&path.as_str()) => {
                    let (instance, param) = path.rsplit_once('.')?;
                    let changes = timed.iter().filter(|t| t.change.instance == instance && t.change.param == param).map(|t| (t.at, t.change.value)).collect();
                    Some(Ok(ApiHeld::new(path.clone(), ty.clone(), self.params.get(instance, param)?, changes)))
                }
                Probe::Shaped { path, shape, leaf, .. } => {
                    let (instance, param) = path.rsplit_once('.')?;
                    let initial = self.params.composite_bytes(instance, param)?.to_vec();
                    let ty = self.ir.instance_at(instance)?.body().params().iter().find(|p| p.name == param)?.value_type.clone();
                    let changes = timed.iter().filter(|t| t.change.instance == instance && t.change.param == param).filter_map(|t| Some((t.at, t.change.bytes.clone()?))).collect();
                    Some(ApiHeld::composite(path.clone(), ty, shape, leaf.as_deref(), initial, changes))
                }
                _ => None,
            })
            .collect()
    }

    /// The bytes of the held param at `path` at the start of a run, as a param's net holds them.
    fn held_bytes(held: &[ApiHeld], path: &str) -> Option<Vec<u8>> {
        held.iter().find(|h| h.path == path).map(|h| h.bytes_at(0.0))
    }

    /// The source and the node a `tf` or `pz` run resolved at open.
    fn transfer(&self) -> Result<&Transfer, Failure> {
        self.transfer.as_ref().ok_or_else(|| Failure::Backend("a transfer run resolved no input and output".into()))
    }

    /// The solved net of `probe` among `nets`, the one a result is keyed by.
    fn net_of(nets: &[CircuitNet], probe: &Probe) -> Result<CircuitNet, Failure> {
        let variable = match probe {
            Probe::Node { id, .. } => AnalogVariable::Node(id.clone()),
            Probe::Flow { branch, .. } => AnalogVariable::Branch(branch.clone()),
            Probe::Net { path, .. } | Probe::Shaped { path, .. } | Probe::Param { path, .. } | Probe::Empty { path } | Probe::Constant { path, .. } => return Err(Failure::Backend(format!("`{path}` is a discrete net or a param: it has no solved analog net"))),
            Probe::Term { path, .. } => return Err(Failure::Backend(format!("`i({path})` is a flow term: it has no solved analog net"))),
            Probe::Variable { path, .. } => return Err(Failure::Backend(format!("`{path}` is an operating-point variable: it has no solved analog net"))),
        };
        let found = nets.iter().find(|net| net.analog_variable().is_some_and(|v| **v == variable));
        found.cloned().ok_or_else(|| Failure::Backend(format!("`{}` is no solved net of the circuit", probe.label())))
    }

    /// The options of a transient: `max_step` is the first step and the largest; without it the
    /// first step is `stop / 1000` and the largest the solver's default. The run keeps only its
    /// last step, and no window: the rows are the recorder's.
    fn transient_options(stop: f64, max_step: Option<f64>) -> TransientAnalysisOptions {
        let options = match max_step {
            Some(step) => TransientAnalysisOptions::new(stop, step).with_max_time_step(step),
            None => TransientAnalysisOptions::new(stop, stop / 1000.0),
        };
        options.with_keep(Keep::Last)
    }

    /// `options` with the run's step budget, crossing time tolerance and smallest step in their place.
    fn bounded(mut options: TransientAnalysisOptions, run: &RequestOptions) -> TransientAnalysisOptions {
        if let Some(budget) = run.max_steps {
            options = options.with_max_steps(budget as usize);
        }
        if let Some(ttol) = run.ttol {
            options.ttol = ttol;
        }
        if let Some(floor) = run.dt_min {
            options.min_time_step = floor;
        }
        options
    }

    /// The bytes of the discrete net at `path` in the bound design: its index in the digital
    /// plan is its id.
    fn discrete(circuit: &CircuitInstance, path: &str) -> Option<Vec<u8>> {
        let b = circuit.bound();
        let at = b.digital.plan().net_by_name(path)?.0 as usize;
        let spec = &b.digital.plan().nets[at];
        if spec.count == 0 {
            return Some(b.digital.read(DigitalNetId(at as u32)).to_vec());
        }
        // an array net holds its elements apart: every element in order, one never committed at its initial value
        Some((0..spec.count).flat_map(|element| b.digital.read_element(DigitalNetId(at as u32), element).iter().copied()).collect())
    }

    /// What the design declares: every param with its value as the run uses it (the
    /// session's own table, `set`s and what they derive included), the top's ports and every
    /// record stream. No analysis runs, and none is needed.
    pub fn metadata(&self) -> Metadata {
        Metadata::of(&self.ir, &self.params, &self.declared)
    }

    /// The top of `spec` and what its design declares, elaborated and nothing else: no analysis
    /// runs (`piperine info`). The request's `params` are applied to the table, and what a placement derives from them is given by
    /// the compiled design's derive functions, every param type included, so the values shown are the ones a run uses. The design
    /// is compiled only when the request sets a param and some placement derives a param; `settings` is asked for then and not
    /// otherwise, and nothing is built. Diagnostics are the `Failure` of a design that does not elaborate, as `Session::open`
    /// gives them.
    pub fn describe(project: &ApiProject, spec: &RunSpec, settings: &dyn Fn() -> Result<Settings, Failure>) -> Result<(String, Metadata), Failure> {
        let FrontEnd { ir, top, declared, .. } = Session::elaborate(project, spec)?;
        let mut table = Params::of(&ir);
        let sets_a_param = !spec.params.is_empty() || !spec.param_texts.is_empty();
        let compiled = if sets_a_param && !table.plan().bindings().is_empty() {
            let transpiler = Transpiler::new(ir.clone()).map_err(|e| Failure::Backend(e.to_string()))?;
            Some(transpiler.compile(&settings()?).map_err(|e| Failure::Backend(e.to_string()))?)
        } else {
            None
        };
        let derive = Session::derive_of(compiled.as_ref());
        let mut unbound = Unbound;
        for (entry, value) in &spec.params {
            let target = ParamTarget::resolve(&ir, ir.top().path(), entry)?;
            match &target.leaf {
                Some(leaf) => Session::set_leaf(&mut table, derive, &mut unbound, &target.param, leaf, &LeafInput::Number(*value))?,
                None => Session::set_param(&mut table, derive, &mut unbound, &target.param, *value)?,
            }
        }
        for (entry, text) in &spec.param_texts {
            let target = ParamTarget::resolve_text(&ir, ir.top().path(), entry)?;
            Session::set_target_text(&mut table, derive, &mut unbound, &ir, &target, text)?;
        }
        Ok((top, Metadata::of(&ir, &table, &declared)))
    }

    /// The plot of the run that has completed, drawn from the rows of its table: every accepted
    /// step without `print_step`, the grid's rows with it; `P0010` for an operating point, and a
    /// `Failure` before the run.
    pub fn plot(&self) -> Result<Plot, Failure> {
        let table = self.plotted.as_ref().ok_or_else(|| Failure::Backend("no plot: the request has no `plot`, or the session has not run".into()))?;
        Plot::of(table, &self.spec.analysis)
    }

    /// The `top` key, else the one module without ports of the root crate (`P0011` when there
    /// is none or several, the candidates listed).
    fn top_of(design: &Design, spec: &RunSpec) -> Result<String, Failure> {
        if let Some(top) = &spec.top {
            return Ok(top.clone());
        }
        let root = design.root_crate();
        let candidates: Vec<&str> = root.modules().into_iter().filter(|m| m.ports().is_empty()).filter_map(|m| m.name()).collect();
        match candidates.as_slice() {
            [one] => Ok(one.to_string()),
            [] => Err(Failure::Host {
                code: "P0011",
                message: format!("no top: the crate `{}` holds no module without ports; name one with `top`", root.name()),
            }),
            several => Err(Failure::Host {
                code: "P0011",
                message: format!("no top: the crate `{}` holds several modules without ports ({}); name one with `top`", root.name(), several.join(", ")),
            }),
        }
    }

    /// `ir` with the named `let`s `probes` read marked observed (`Ir::with_observed`), so the device library writes their
    /// operating-point variables and no other: a design pays for a `let` only when the run reads it (§21 rule 6).
    fn with_observed(ir: Arc<Ir>, probes: &[Probe]) -> Arc<Ir> {
        let wanted: Vec<(BodyId, usize)> = probes
            .iter()
            .filter_map(|probe| match probe {
                Probe::Variable { instance, name, .. } => {
                    let body = ir.instance_at(instance)?.body();
                    body.observables().iter().position(|observable| observable.host_name() == *name).map(|k| (body.id(), k))
                }
                _ => None,
            })
            .collect();
        if wanted.is_empty() { ir } else { Arc::new(ir.with_observed(&wanted)) }
    }

    /// The run's `print` entries resolved against `ir` (`E0801` for one that names nothing),
    /// or the top's defaults.
    fn probes_of(ir: &Ir, spec: &RunSpec) -> Result<Vec<Probe>, Failure> {
        let top = ir.top().path();
        if spec.print.is_empty() {
            return Ok(Probe::defaults(ir, top));
        }
        spec.print.iter().map(|entry| Probe::resolve_all(ir, top, entry)).collect::<Result<Vec<_>, Failure>>().map(|all| all.into_iter().flatten().collect())
    }

    /// Packages stage diagnostics with the design that owns their sources.
    fn diagnosed(stage: &'static str, design: Design, found: Vec<DesignDiagnostic>) -> Failure {
        Failure::Diagnostics { stage, design: Box::new(design), found }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session over a design with a structural param, in a temporary directory.
    struct StructuralSession;

    impl StructuralSession {
        /// A session of a compiled divider with a transient, its design's params all marked
        /// structural: the elaborator marks none here, so the marking is written into the IR the session holds.
        fn structural_session() -> (tempfile::TempDir, Session) {
            let dir = tempfile::tempdir().expect("tmp");
            let file = dir.path().join("bench.msl");
            let text = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let r1 = Resistor(a, gnd) { r: 1k };\n}\n";
            std::fs::write(&file, text).expect("write");
            let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let overrides = crate::request::RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), top: Some("Top".into()), ..Default::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let mut session = Session::open(&project, &spec, &piperine_parity::compile_cache::CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            let marked = serde_json::to_string(session.ir()).expect("serialize").replace("\"structural\":false", "\"structural\":true");
            session.ir = Arc::new(serde_json::from_str(&marked).expect("deserialize"));
            (dir, session)
        }
    }

    #[test]
    fn set_at_refuses_a_structural_param_after_the_start_before_the_run() {
        // HII-13 AC 3 (§23.1 rule 7, F12): a set of a structural param at 0.5 us is E0803 naming
        // it, given before the run starts, and the session still runs; the same set at 0 is refused
        // too (F1): the body was elaborated with the old value, so the write would run its variant
        let (_dir, mut session) = StructuralSession::structural_session();
        match session.set_at("r1.r", 2000.0, 5e-7) {
            Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("Top.r1.r"), "{message}"),
            other => panic!("E0803, found {other:?}"),
        }
        assert!(session.circuit().is_some(), "the refusal ran no analysis");
        match session.set_at("r1.r", 2000.0, 0.0) {
            Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("Top.r1.r"), "{message}"),
            other => panic!("E0803, found {other:?}"),
        }
    }

    #[test]
    fn a_transient_keeps_only_the_last_step() {
        // LR-07 AC 1: a session's transient keeps the last step alone and sets no `record_from`
        // window; the first step and the largest are what the request gave
        let options = Session::transient_options(1.0, Some(0.25));
        assert_eq!(options.keep, Keep::Last);
        assert_eq!(options.record_from, 0.0);
        assert_eq!((options.stop_time, options.max_time_step), (1.0, 0.25));
        assert_eq!(Session::transient_options(1.0, None).keep, Keep::Last);
    }
}
