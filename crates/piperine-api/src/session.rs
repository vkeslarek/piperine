//! `Session`: one run request taken from source to a bound circuit of the compiled design. The
//! top is chosen (the `top` key, else the one module without ports of the root crate), the
//! design is type-checked and elaborated, and the transpiler builds it once, calling `rustc`
//! unless the cache holds it. Every failure before an analysis happens here, each
//! naming its stage, and the run's `print` entries are resolved. No analysis ever compiles.

pub(crate) mod host;
pub(crate) mod source;

use std::borrow::Cow;
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::TickResolution;
use piperine_ir::{InstanceRead, BinaryOp, BodyId, ChildValue, Expression, Ir, ModelTypeKind, ParamProvenance, ParamStructure, ValueType};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{Design, DesignDiagnostic, Reflect};
use piperine_language::types::Types;
use piperine_plan::{FusionChoice, PlanNetlist, DeriveParamReads};
use piperine_solver::Workers;
use piperine_solver::device_authoring::InitialValue;
use piperine_solver::prelude::{
    AnalogVariable, BranchIdentifier, CircuitInstance, AnalysisContext, Keep, CircuitNet, NodeIdentifier,
    TransferInput, TransientAnalysisOptions,
};
use piperine_transpile::{BuildStep, Compiled, ExternalStructure, Settings, Transpiler};

mod force;
mod fourier_window;
mod frequency;
mod gradients;
mod carrier_write;
mod circuit_ties;
mod host_carrier;
mod host_write;
mod joint_params;
mod last_instant;
mod link_failure;
pub(crate) mod live;
pub(crate) mod observables;
mod operating_point;
mod param_trial;
pub(crate) mod paths;
mod periodic;
mod read;
mod resolved_request;
mod row_feed;
mod run;
mod scattering;
mod sensitivity;
mod small_signal;
mod sweep;
mod top_ports;
mod transient;
mod waits;

use force::ForceMark;
use frequency::FrequencyRunner;
pub(crate) use host_write::{HostWrite, StandingWrites};
pub(crate) use joint_params::JointParams;
pub(crate) use link_failure::LinkFailure;
use live::{LiveRun, RunStage};
use operating_point::OperatingPointRunner;
pub(crate) use param_trial::ParamTrial;
use periodic::PeriodicRunner;
pub(crate) use resolved_request::ResolvedRequest;
use row_feed::RowFeed;
use run::AnalysisRun;
use scattering::ScatteringRunner;
use sensitivity::SensitivityRunner;
use small_signal::SmallSignalRunner;
use sweep::DcSweepRunner;

use piperine_transpile::OwnLinkerReason;
use crate::cancel::CancelToken;
use crate::compiled_design::CompiledDesign;
use crate::composite::OptionType;
use crate::failure::Failure;
use crate::failure::SourceTexts;
use crate::gradients::{FloatLeaf, GradientParams, SignalNames};
use crate::fusion::{FusionDecision, FusionRunReport};
use crate::noise::NoiseProbe;
use crate::held::Held;
use crate::host_value::HostValue;
use crate::host::{ScheduledAction, TimedChange, TimedSet};
use crate::metadata::{DeclaredItems, Metadata};
use crate::param_text::{ParamText, ParamTextScalar as ParamScalar};
use crate::pins::{PinPins, Unbound};
use crate::params::{Changed, Derive, Params, Underived, Stated};
use crate::plot::Plot;
use crate::probe::{NamedFlow, Probe};
use crate::external_records::{ExternalDelivery, ExternalRecords};
use crate::record::{Record, RecordDelivery, Streams};
use crate::record_file::RecordFile;
use crate::run_sink::{LentSink, RunSink};
use crate::run_stack::RunStack;
use crate::table::{TableColumn, Table};
use crate::table_file::TableFile;
use crate::project::Project;
use crate::run_control::{SessionCall, SessionState, StopReason};
use crate::request::{FastChoice, PointLimit, RequestAnalysis, RequestOptions, RunSpec};
use crate::source::NodeSources;
use crate::compile_timing::{CompileStage, CompileTiming, FrontEndTiming, StageClock};
use crate::outcome::RunOutcome;
use crate::verdict::{RunVerdict, Verdict};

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
    /// What the session holds of its run.
    pub(crate) stage: RunStage,
    /// The design, which other sessions may share.
    pub(crate) design: CompiledDesign,
    spec: RunSpec,
    probes: Vec<Probe>,
    /// The param a `dc` run sweeps, resolved against the design.
    swept: Option<ParamTarget>,
    /// The record streams of the design, filtered by the run's `streams`.
    pub(crate) streams: Arc<Streams>,
    /// The rows of a run whose recorder the session does not hold: none before the run, an analysis's table, what a transient
    /// that failed had made. Those of a live transient are its recorder's (`Session::table`).
    rows: Table,
    /// The context every analysis of the run takes, built from the run's options.
    context: AnalysisContext,
    /// The source and the node of a `tf` or `pz` run, resolved against the design.
    transfer: Option<Transfer>,
    /// The output and input a `noise` run resolved at open.
    noise: Option<NoiseProbe>,
    /// The params the run differentiates by, and those it gives no gradient, resolved against the design.
    pub(crate) gradients: GradientParams,
    /// The host's drives due after the start of the transient, and its forces and releases, in the order given before the run.
    /// They stay here once the transient has them: one a cancel ended before it began is given them again.
    pub(crate) actions: Vec<ScheduledAction>,
    /// The `set`s the host scheduled after the start, as given: their changes are derived in time
    /// order, against the table as of each one's time, when a call adds one and when the run starts.
    pub(crate) timed_sets: Vec<TimedSet>,
    /// What the running transient was given for them: a param's last write at each time.
    pub(crate) timed_sent: Vec<TimedChange>,
    /// The nodes the host named `forceable`, by path.
    pub(crate) forceable_nodes: Vec<String>,
    /// The forces and releases accepted, in the order given.
    pub(crate) force_marks: Vec<ForceMark>,
    /// The node ports of the top the host has given a source (§23.1 rule 1).
    pub(crate) sources: NodeSources,
    /// The value of every param of every instance, which a `set` keeps with what derives from it.
    pub(crate) params: Params,
    /// What the run gives beside its table; the fusion report alone before it.
    outcome: RunOutcome,
    /// How long each stage of this session's open took.
    compile_timing: CompileTiming,
    /// How many rows of the table the run's `table_file` holds, once the run has written it.
    table_rows: Option<u64>,
    /// What the checks and the `fatal`s of the run so far say, which its sink reads as it delivers the records.
    pub(crate) verdict: RunVerdict,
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
    /// What each file read as.
    pub(crate) sources: SourceTexts,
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
    /// `top`; a name with no dot is a param of `top` itself. `E0801` when it names no param of an instance of `ir`.
    pub fn resolve(ir: &Ir, top: &str, entry: &str) -> Result<ParamPath, Failure> {
        let nothing = |why: &str| Failure::Host { code: "E0801", message: format!("`{entry}` names no param of the design: {why}") };
        let (path, param) = entry.rsplit_once('.').unwrap_or((top, entry));
        let instances = [path.to_string(), format!("{top}.{path}")];
        let Some(instance) = instances.iter().find_map(|p| ir.instance_at(p)) else {
            let missing = || paths::PrunedPlacement::refusal(ir, top, entry).unwrap_or_else(|| nothing("no instance of that path"));
            let operator = instances.iter().find_map(|p| ir.operator_at(p)).ok_or_else(missing)?;
            return Err(ParamPath::refuse_operator(&operator, param));
        };
        if !instance.body().params().iter().any(|p| p.name == param && p.is_declared()) {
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

    /// Whether this param is structural, the one rule every write of a param asks (Part III §8.1.2, §8.5.10): its value
    /// selects the body at elaboration (the IR marks it), or the descriptor of its extern body reads it when the instance
    /// is created (`external`, recorded when the descriptor was held to its module; [`ExternalStructure::NONE`] before
    /// the design is compiled).
    pub fn is_structural(&self, ir: &Ir, external: &ExternalStructure) -> bool {
        self.selects_body(ir) || self.is_read_by_its_descriptor(ir, external)
    }

    /// Whether the descriptor of this param's extern body reads it when the instance is created.
    fn is_read_by_its_descriptor(&self, ir: &Ir, external: &ExternalStructure) -> bool {
        ir.instance_at(&self.instance).is_some_and(|instance| external.marks(instance.body().id(), &self.param))
    }

    /// The type this param is declared with.
    fn declared_type<'ir>(&self, ir: &'ir Ir) -> Option<&'ir piperine_ir::ValueType> {
        ir.instance_at(&self.instance).and_then(|instance| instance.body().params().iter().find(|param| param.name == self.param)).map(|param| &param.value_type)
    }

    /// The type of the value this param holds: its own, or for an `Option<T>` that of `T`, through every `Option` it nests.
    fn held_type(&self, ir: &Ir) -> Option<piperine_ir::ValueType> {
        let mut ty = self.declared_type(ir)?.clone();
        while let Some(option) = OptionType::variants(ir, &ty) {
            ty = option.payload;
        }
        Some(ty)
    }

    /// Whether this param is an `Option<T>` of a `T` of one value, through every `Option` it nests: a number given to it is
    /// `Some(number)`, under the rule a param of type `T` takes it by. An `Option` of a composite is no such param.
    fn is_option_of_one_value(&self, ir: &Ir) -> bool {
        self.declared_type(ir).is_some_and(|ty| OptionType::some_leaves(ir, ty, "", HostValue::Real(0.0)).is_some())
    }

    /// `E0802` for the number `value` when the type this param holds cannot take it.
    pub(crate) fn refuse_unfit_number(&self, ir: &Ir, params: &Params, value: f64) -> Result<(), Failure> {
        match self.held_type(ir).filter(|_| self.is_option_of_one_value(ir)) {
            Some(held) => Params::refuse_number(&self.label(), &held, value),
            None => params.refuse_unfit(&self.instance, &self.param, value),
        }
    }

    /// Whether this param holds a real a distribution or a search can move: an `f64`, or an `Option` of one.
    pub(crate) fn is_real(&self, ir: &Ir) -> bool {
        self.held_type(ir) == Some(piperine_ir::ValueType::F64)
    }

    /// Whether this param is an `Option` that holds no value in `params`: `None`, at any level it nests.
    pub(crate) fn is_none(&self, ir: &Ir, params: &Params) -> bool {
        self.is_real(ir) && self.is_option_of_one_value(ir) && self.real_in(ir, params).is_none()
    }

    /// The real this param holds in `params`, the value of its `Some` for an `Option`; `None` when it holds none.
    pub(crate) fn real_in(&self, ir: &Ir, params: &Params) -> Option<f64> {
        let mut ty = self.declared_type(ir)?.clone();
        let mut leaf = String::new();
        while let Some(option) = OptionType::variants(ir, &ty) {
            let tag = if leaf.is_empty() { "tag".to_string() } else { format!("{leaf}.tag") };
            // the tag is `Some`'s when writing it changes nothing
            let some = params.leaf_change(&self.instance, &self.param, &tag, &HostValue::Real(option.some as f64)).ok()?;
            if some.bytes != some.old {
                return None;
            }
            leaf = if leaf.is_empty() { option.payload_leaf } else { format!("{leaf}.{}", option.payload_leaf) };
            ty = option.payload;
        }
        if leaf.is_empty() {
            return params.get(&self.instance, &self.param);
        }
        params.leaf_real(&self.instance, &self.param, &leaf)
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
            Some(reader) => Err(Failure::Host { code: "E0803", message: format!("`{}` is read by `{reader}`: another placement's param is worked out from it when the design is elaborated, so set it before the session opens (a run param, which elaborates anew)", self.label()) }),
            None => Ok(()),
        }
    }

    /// Whether another value of this param before a run is another design: it selects the body at elaboration, an initial value reads it,
    /// or a read took it there (§8.2.8).
    pub(crate) fn fixes_design(&self, ir: &Ir) -> bool {
        self.selects_body(ir) || self.gives_an_initial_value(ir) || self.reader(ir).is_some()
    }

    /// Whether an initial value reads this param, which is not structural (§8.1.2): the design holds the initial value of the param's
    /// value at elaboration, and the param is written during a run as any other.
    pub(crate) fn gives_an_initial_value(&self, ir: &Ir) -> bool {
        ir.instance_at(&self.instance).is_some_and(|instance| instance.body().initial_params().contains(&self.param))
    }

    /// `E0803` for a write of a param an initial value reads made between the open of a session and the start of its run: the analysis
    /// starts from the initial value of the params in force then (§5.1.9), and the design holds the one of the open.
    pub(crate) fn refuse_before_the_start(&self, ir: &Ir) -> Result<(), Failure> {
        if !self.gives_an_initial_value(ir) {
            return Ok(());
        }
        Err(Failure::Host { code: "E0803", message: format!("an initial value reads `{}` and was computed when the design was elaborated, so a write between the open and the start of the run would leave it as it was: give the value as a request param (before `open`), or write it once the run has begun", self.label()) })
    }

    /// Whether this param's value selects the body at elaboration (the IR marks it a key param): the elaborator takes a
    /// request value of it (`StructuralOverrides`), so that value is used before any device exists. A param an extern
    /// descriptor marks `STRUCTURAL` is not one: its request value reaches the device as a write before the run, as every
    /// other param's does.
    pub fn selects_body(&self, ir: &Ir) -> bool {
        ir.instance_at(&self.instance).is_some_and(|instance| instance.body().params().iter().any(|p| p.name == self.param && p.structure != ParamStructure::Free))
    }

    /// The variant the body of this param's instance was built for, when which variant it holds selects that body: the
    /// one the param's check holds it to (ABI §9.3).
    fn pinned_variant(&self, ir: &Ir) -> Option<u32> {
        let instance = ir.instance_at(&self.instance)?;
        let params = instance.body().params();
        let index = params.iter().position(|p| p.name == self.param && p.structure == ParamStructure::Variant)?;
        let mut pending = vec![params[index].check?];
        while let Some(at) = pending.pop() {
            match ir.expression(at) {
                Expression::Binary { operator: BinaryOp::And, left, right } => pending.extend([*left, *right]),
                Expression::IsVariant { expression, variant } if matches!(ir.expression(*expression), Expression::Param(read) if *read as usize == index) => return Some(*variant),
                _ => {}
            }
        }
        None
    }

    /// Whether writing `value` to this param, or to its leaf `leaf`, keeps the variant its body was built for. An
    /// optional is given or not by the value itself; of any other enum the leaf `tag` alone says which variant.
    fn keeps_variant(&self, ir: &Ir, held: u32, leaf: Option<&str>, value: &HostValue) -> bool {
        let Some(ValueType::Enum(id)) = self.declared_type(ir) else { return true };
        let ModelTypeKind::Enum { variants, .. } = &ir.type_data(*id).kind else { return true };
        let Some(variant) = variants.get(held as usize) else { return true };
        match leaf {
            None if OptionType::payload(ir, &ValueType::Enum(*id)).is_some() => variant.fields.is_empty() == matches!(value, HostValue::Text(text) if text.trim() == "None"),
            Some("tag") => match value {
                HostValue::Real(real) => *real == variant.discriminant as f64,
                HostValue::Integer(integer) => *integer == variant.discriminant,
                _ => true,
            },
            _ => true,
        }
    }

    /// `E0803` when writing `value` to this param, or to its leaf `leaf`, after the session opened would change what was
    /// built: a param structural whole ([`ParamPath::is_structural`]) has its value read once, when the body is elaborated
    /// or the extern instance created, so a write of it (a `set` at any time, a sweep of it) would run with its old value;
    /// it is refused (§23.1 rule 7). Of one structural by its variant the write that changes the variant is. Its value
    /// before the run is a request param, an elaboration input. A param a read took at elaboration is refused as well
    /// ([`ParamPath::refuse_read_at_elaboration`]).
    pub fn refuse_structural(&self, ir: &Ir, external: &ExternalStructure, leaf: Option<&str>, value: &HostValue) -> Result<(), Failure> {
        if let Some(held) = self.pinned_variant(ir)
            && !self.is_read_by_its_descriptor(ir, external)
        {
            if self.keeps_variant(ir, held, leaf, value) {
                return self.refuse_read_at_elaboration(ir);
            }
            let holds = self.variant_said(ir, held);
            return Err(Failure::Host { code: "E0803", message: format!("`{}` {holds}, and which it holds selects the body at elaboration, so a write after the session opened would run the other body's code: give it as a request param (before `open`) or re-elaborate", self.label()) });
        }
        if !self.is_structural(ir, external) {
            return self.refuse_read_at_elaboration(ir);
        }
        let extern_body = ir.instance_at(&self.instance).is_some_and(|instance| instance.body().external().is_some());
        if !extern_body && self.reader(ir).is_some() {
            return self.refuse_read_at_elaboration(ir);
        }
        let read = match extern_body {
            true => "the descriptor of its extern module reads it when the instance is created",
            false => "its value selects the body at elaboration",
        };
        let reader = self.reader(ir).map(|reader| format!(" and it is read by `{reader}`, which took its value then")).unwrap_or_default();
        Err(Failure::Host { code: "E0803", message: format!("`{}` is a structural param: {read}{reader}, so a write after the session opened would run the old value: give it as a request param (before `open`) or re-elaborate", self.label()) })
    }

    /// What the param was built holding, `held` the position of the variant in its enum, as a refusal says it.
    fn variant_said(&self, ir: &Ir, held: u32) -> String {
        let Some(ValueType::Enum(id)) = self.declared_type(ir) else { return "holds one variant".to_string() };
        let ModelTypeKind::Enum { variants, .. } = &ir.type_data(*id).kind else { return "holds one variant".to_string() };
        let Some(variant) = variants.get(held as usize) else { return "holds one variant".to_string() };
        match OptionType::payload(ir, &ValueType::Enum(*id)) {
            Some(_) if variant.fields.is_empty() => "is not given".to_string(),
            Some(_) => "is given".to_string(),
            None => format!("holds `{}`", variant.name),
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
                        // a param the compiler made is named by what it holds, not by a path a host could write
                        Some(given) if given.source == ParamProvenance::Multiplier => format!("the number of copies of `{}`", child.name),
                        Some(given) if given.source == ParamProvenance::Captured => format!("the value `{}` captured by `{}`", given.name, child.name),
                        given => format!("{}.{}", child.name, given.map_or("?", |p| p.name.as_str())),
                    });
                }
            }
        }
        derived.extend(self.derived_in_siblings(ir));
        derived
    }

    /// The params of the other instances of this param's placer whose placement derives them from it (§8.2.8), and the
    /// placer's own that hold a default over it.
    fn derived_in_siblings(&self, ir: &Ir) -> Vec<String> {
        let Some((placer, name)) = self.instance.rsplit_once('.') else { return Vec::new() };
        let Some(body) = ir.instance_at(placer).map(|instance| instance.body()) else { return Vec::new() };
        let Some(place) = body.instance_reads().iter().position(|read| read.instance == name && read.name == self.param) else { return Vec::new() };
        let index = InstanceRead::FIRST + place as u32;
        let mut derived = Vec::new();
        for (at, child) in body.children().iter().enumerate() {
            for (param, value) in body.child_params(at) {
                let ChildValue::Expression(expression) = value else { continue };
                if DeriveParamReads::reads(ir, *expression, index) {
                    let given = ir.body(child.body).params().get(*param as usize).map_or("?", |param| param.name.as_str());
                    derived.push(format!("{}.{given}", child.name));
                }
            }
        }
        for default in body.live_defaults() {
            if DeriveParamReads::reads(ir, default.expression, index) && let Some(param) = body.params().get(default.param as usize) {
                derived.push(param.name.clone());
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
    /// Whether the variant of this param alone selects its body and writing `value` here keeps it, so that the write is
    /// one of a value: the design serves it as it is.
    pub(crate) fn keeps_the_variant(&self, ir: &Ir, value: &HostValue) -> bool {
        self.param.pinned_variant(ir).is_some_and(|held| self.param.keeps_variant(ir, held, self.leaf.as_deref(), value)) && !self.param.gives_an_initial_value(ir) && self.param.reader(ir).is_none()
    }

    /// [`ParamPath::refuse_structural`] of a write of `value` to this target.
    pub(crate) fn refuse_structural(&self, ir: &Ir, external: &ExternalStructure, value: &HostValue) -> Result<(), Failure> {
        self.param.refuse_structural(ir, external, self.leaf.as_deref(), value)
    }

    /// `entry` as a param of `ir`, or as a leaf of a composite param (`<instance>.<param>.<leaf>`,
    /// the instance in full or relative to `top`, and left out for a param of `top` itself); `E0801` when it names neither.
    /// `value`, where one is known, is what the host gives it: a real given to a composite param named without a leaf is
    /// `E0802` listing how to name one, except an `Option` of a value, which takes it as `Some`; any other value of a whole
    /// composite param is read by its type.
    pub fn resolve(ir: &Ir, top: &str, entry: &str, value: Option<&HostValue>) -> Result<ParamTarget, Failure> {
        let target = match ParamPath::resolve(ir, top, entry) {
            Ok(param) => ParamTarget { param, leaf: None },
            Err(named) => ParamTarget::leaf(ir, top, entry).ok_or(named)?,
        };
        let param = &target.param;
        let composite = target.leaf.is_none() && param.declared_type(ir).is_some_and(|ty| ir.is_composite_value(ty));
        if matches!(value, Some(HostValue::Real(_))) && composite && !param.is_option_of_one_value(ir) {
            return Err(Failure::Host { code: "E0802", message: format!("`{entry}` is a composite param: name one of its leaves, `{entry}.<leaf>`") });
        }
        Ok(target)
    }

    /// `entry` as `<instance>.<param><leaf>`: the longest instance path, then a composite param of
    /// it, then what remains as the leaf (`num[2]`, `x`, `0`, `[1]`). With no instance path left the param is `top`'s own.
    fn leaf(ir: &Ir, top: &str, entry: &str) -> Option<ParamTarget> {
        let segments: Vec<&str> = entry.split('.').collect();
        for split in (0..segments.len()).rev() {
            let path = segments[..split].join(".");
            let rest = segments[split..].join(".");
            let name_end = rest.find(['.', '[']).unwrap_or(rest.len());
            let (name, leaf) = rest.split_at(name_end);
            let leaf = leaf.strip_prefix('.').unwrap_or(leaf);
            let found = if split == 0 { ir.instance_at(top) } else { [path.clone(), format!("{top}.{path}")].into_iter().find_map(|p| ir.instance_at(&p)) };
            let Some(instance) = found else { continue };
            if leaf.is_empty() || !instance.body().params().iter().any(|p| p.name == name && ir.is_composite_value(&p.value_type)) {
                continue;
            }
            return Some(ParamTarget { param: ParamPath { instance: instance.path().to_string(), param: name.to_string() }, leaf: Some(leaf.to_string()) });
        }
        None
    }

    /// Whether a value of this target replaces the whole of what `other` holds: the same param, and this is all of it or the
    /// same leaf.
    pub(crate) fn covers(&self, other: &ParamTarget) -> bool {
        self.param == other.param && (self.leaf.is_none() || self.leaf == other.leaf)
    }

    /// `E0802` for the sweep `from + k * step` up to `to` over this target, when it holds a whole number and one of the points is an
    /// integer an `f64` does not hold: the point run would be another one.
    pub(crate) fn refuse_rounded_steps(&self, ir: &Ir, from: f64, to: f64, step: f64) -> Result<(), Failure> {
        let within = from.abs().max(to.abs()).max(step.abs()) < HostValue::EVERY_INTEGER;
        if within || !self.holds_an_integer(ir) {
            return Ok(());
        }
        // a sweep of too many points is refused where they are counted
        let count = PointLimit::sweep(from, to, step).unwrap_or(0);
        match (0..count).map(|k| k as f64).find(|k| !ParamTarget::is_exact_step(from, *k, step)) {
            Some(k) => Err(self.rounded_axis(&format!("the point {from:.0} + {k} * {step:.0}"))),
            None => Ok(()),
        }
    }

    /// `E0802` for a `log` scale between `from` and `to` over this target, when it holds a whole number and a point between the two ends
    /// can be past the integers an `f64` holds each of.
    pub(crate) fn refuse_rounded_scale(&self, ir: &Ir, from: f64, to: f64, points: u32) -> Result<(), Failure> {
        if points <= 2 || from.max(to) < HostValue::EVERY_INTEGER || !self.holds_an_integer(ir) {
            return Ok(());
        }
        Err(self.rounded_axis("a point of a `log` scale past 2^53"))
    }

    /// Whether `from + k * step` is computed with no rounding: what each of the two operations drops is 0.
    fn is_exact_step(from: f64, k: f64, step: f64) -> bool {
        let moved = k * step;
        let point = from + moved;
        let taken = point - from;
        k.mul_add(step, -moved) == 0.0 && (from - (point - taken)) + (moved - taken) == 0.0
    }

    /// The `E0802` of an axis of this target one of whose points, `what`, is rounded.
    fn rounded_axis(&self, what: &str) -> Failure {
        let label = self.label();
        let message = format!("the sweep of `{label}`: {what} is a whole number an `f64` does not hold, and an axis computes its points as `f64`: give each integer as a value of an axis (`--sweeps {label}=<value>,<value>`)");
        Failure::Host { code: "E0802", message }
    }

    /// Whether what this target names is a whole number: the param, the value of its `Some`, or the leaf.
    pub(crate) fn holds_an_integer(&self, ir: &Ir) -> bool {
        match &self.leaf {
            Some(leaf) => self.param.declared_type(ir).is_some_and(|ty| FloatLeaf::named(ir, ty, leaf).is_none()),
            None => self.param.held_type(ir).is_some_and(|ty| ty.is_integer()),
        }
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
    /// The tick of the runs of this session: the request's `resolution`, else 1 fs.
    pub(crate) fn tick_resolution(&self) -> TickResolution {
        self.spec.options.resolution.map_or_else(TickResolution::default, |seconds_per_tick| TickResolution { seconds_per_tick, discrete_alone: false })
    }

    /// Gives `input` to `leaf` of the composite param `path` names, exactly at any width.
    pub(crate) fn give_leaf(write: &mut HostWrite, path: &ParamPath, leaf: &str, input: &HostValue) -> Result<(), Failure> {
        let leaf = write.table().leaf_change(&path.instance, &path.param, leaf, input)?;
        let (label, shown) = (leaf.label(), input.refused_as());
        let mut change = write.table().given_composite(&path.instance, &path.param, leaf.bytes, &shown)?;
        change.parts = vec![leaf.part];
        write.give(label, shown, change);
        Ok(())
    }

    /// Gives `text` to the param `path` names as its type reads it (D24): an integer
    /// literal, a variant name, `None` or a value of `T`. A refusal changes nothing (`E0802`). An integer an
    /// `f64` cannot hold is written as its exact pin bytes.
    pub(crate) fn give_text(write: &mut HostWrite, ir: &Ir, path: &ParamPath, text: &str) -> Result<(), Failure> {
        let shown = format!("`{text}`");
        // a refusal names the param and the text the user gave (`Open`, `Some(0.5)`), never the tag or the leaf it became
        let stated = Stated { label: path.label(), shown: shown.clone() };
        let change = match ParamText::read(ir, path, text)? {
            ParamText::Exact { bytes } => write.table().given_exact(&path.instance, &path.param, bytes, text)?,
            ParamText::Pattern { bytes } => return Session::give_composite(write, path, path.label(), bytes, shown),
            ParamText::Whole(scalar) => match (scalar.exact_real(), scalar) {
                (Some(value), _) => write.table().given_number_stated(&path.instance, &path.param, value, Some(&stated))?,
                (None, ParamScalar::Integer(value)) => write.table().given_integer(&path.instance, &path.param, value)?,
                (None, _) => return Ok(()),
            },
            ParamText::Leaves { leaves } => return Session::give_leaves(write, path, &leaves, shown, Some(&stated)),
        };
        write.give(path.label(), shown, change);
        Ok(())
    }

    /// Gives the leaves of the param `path` names, an `Option`'s each tag down to the payload (`shown` is what the host gave): all
    /// on a copy of the table, so the param changes once, whole.
    fn give_leaves(write: &mut HostWrite, path: &ParamPath, leaves: &[(String, HostValue)], shown: String, stated: Option<&Stated>) -> Result<(), Failure> {
        let mut working = write.table().clone();
        let mut bytes = Vec::new();
        for (leaf, input) in leaves {
            let change = working.leaf_change_stated(&path.instance, &path.param, leaf, input, stated)?;
            working.apply_leaf(&change);
            bytes = change.bytes;
        }
        Session::give_composite(write, path, path.label(), bytes, shown)
    }

    /// Gives the number `value` to the param `path` names: a real param holds it, an `Option` param holds `Some` of it
    /// (§3.2.3: a value of `T` given where an `Option<T>` is expected is `Some` of it), at every door and in a sweep (§8.3).
    /// `E0802`, alike for both, for a number the type does not take.
    pub(crate) fn give_number(write: &mut HostWrite, ir: &Ir, path: &ParamPath, value: f64) -> Result<(), Failure> {
        path.refuse_unfit_number(ir, write.table(), value)?;
        let leaves = Session::param_type(ir, path).and_then(|ty| OptionType::some_leaves(ir, &ty, "", HostValue::Real(value)));
        if let Some(leaves) = leaves {
            return Session::give_leaves(write, path, &leaves, format!("Some({value})"), None);
        }
        let change = write.table().given_number(&path.instance, &path.param, value)?;
        write.give(path.label(), change.shown(), change);
        Ok(())
    }

    /// The type of the param `path` names in `ir`; `None` when it names none.
    fn param_type(ir: &Ir, path: &ParamPath) -> Option<piperine_ir::ValueType> {
        ir.instance_at(&path.instance).and_then(|instance| instance.body().params().iter().find(|param| param.name == path.param).map(|param| param.value_type.clone()))
    }

    /// Gives the composite param `path` the value `bytes`; `label` is what was written (the param, or one leaf of it) and
    /// `shown` the value as the host gave it, for the refusals.
    fn give_composite(write: &mut HostWrite, path: &ParamPath, label: String, bytes: Vec<u8>, shown: String) -> Result<(), Failure> {
        let change = write.table().given_composite(&path.instance, &path.param, bytes, &shown)?;
        write.give(label, shown, change);
        Ok(())
    }

    /// Gives `value`, a value of a request, to `target`. A key param ([`ParamPath::selects_body`]) is an elaboration input
    /// already used, so the design holds the value and it is only checked against its type; every other param, one an extern
    /// descriptor marks `STRUCTURAL` included, is written.
    pub(crate) fn give_request(write: &mut HostWrite, ir: &Ir, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        if target.param.selects_body(ir) {
            return Session::refuse_value(ir, write.table(), target, value);
        }
        Session::give_value(write, ir, target, value)
    }

    /// `E0802` for a value the param or the leaf `target` names does not hold, with nothing written.
    pub(crate) fn refuse_value(ir: &Ir, params: &Params, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        match (&target.leaf, value) {
            (Some(leaf), value) => params.leaf_change(&target.param.instance, &target.param.param, leaf, value).map(drop),
            (None, HostValue::Real(real)) => target.param.refuse_unfit_number(ir, params, *real),
            (None, other) => ParamText::read(ir, &target.param, &other.shown()).map(drop),
        }
    }

    /// Gives `value`, a value of the host, to `target`: a real is the number itself, any other value is read by the type.
    pub(crate) fn give_value(write: &mut HostWrite, ir: &Ir, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        match (&target.leaf, value) {
            (Some(leaf), value) => Session::give_leaf(write, &target.param, leaf, value),
            (None, HostValue::Real(real)) => Session::give_number(write, ir, &target.param, *real),
            (None, other) => Session::give_text(write, ir, &target.param, &other.shown()),
        }
    }
}

impl Session {
    /// `spec` of `project`, from source to a bound circuit of the compiled design; `settings` locate `rustc` and the cache.
    pub fn open(project: &Project, spec: &RunSpec, settings: &Settings) -> Result<Session, Failure> {
        Session::open_announced(project, spec, settings, &mut |_, _| {})
    }

    /// [`Session::open`], calling `compiling` with the top's name and each [`BuildStep`] when the transpiler builds a design
    /// the cache does not hold (`BuildStep::Started` once, before `rustc` runs): a host says so while the build runs, not after.
    pub fn open_announced(project: &Project, spec: &RunSpec, settings: &Settings, compiling: &mut dyn FnMut(&str, BuildStep)) -> Result<Session, Failure> {
        CompiledDesign::open(project, spec, settings, compiling)
    }

    /// The session of `spec` on `design`, whose names are `request`: a circuit of its own bound, and the request's values
    /// written together with those of `point`, the values a point of a batch gives after them (none outside a batch). `binding`
    /// is when this session's part of the open began. The devices are made here, by their own code, so it works on the stack of a
    /// run.
    pub(crate) fn bound(design: &CompiledDesign, spec: &RunSpec, request: ResolvedRequest<'_>, point: &[(String, HostValue)], binding: std::time::Instant) -> Result<Session, Failure> {
        RunStack::lent()?.run(|| Session::bound_here(design, spec, request, point, binding))
    }

    /// [`Session::bound`], on the stack of a run.
    fn bound_here(design: &CompiledDesign, spec: &RunSpec, request: ResolvedRequest<'_>, point: &[(String, HostValue)], binding: std::time::Instant) -> Result<Session, Failure> {
        let (ir, compiled) = (design.ir(), design.compiled());
        let mut context = Session::context_of(&spec.options);
        let (decision, fusion) = Session::fusion_of(design, spec);
        let mut circuit = Session::circuit_of(design, &spec.options, decision.choice(&spec.options))?;
        if let (Some(swept), RequestAnalysis::Dc { from, .. }) = (&request.swept, &spec.analysis) {
            swept.refuse_structural(ir, compiled.external_structure(), &HostValue::Real(*from))?;
        }
        let mut joint = JointParams::of(ir, compiled);
        joint.request(&request)?;
        for (path, value) in point {
            joint.value(path, value)?;
        }
        let ResolvedRequest { probes, mut streams, swept, params: _, nodeset, transfer, noise, gradients } = request;
        if streams.awaits_external() {
            streams.add_external(ExternalRecords::of(ir, compiled)?);
            streams.keep(&spec.streams)?;
        }
        // the nodeset is the first iterate of every operating point the run takes, whichever analysis
        // takes it: it rides in the context, which the solver hands each of them
        context.nodeset = Session::seeds(&circuit, &nodeset)?;
        context.reads_variables = probes.iter().any(|probe| matches!(probe, Probe::OperatingPointVariable { .. }));
        context.host_reads = Probe::host_reads(&probes, &circuit)?;
        let table = joint.commit(compiled, &mut circuit)?;
        let compile_timing = design.compile_timing().with_bind(binding.elapsed());
        // the columns of a transient are its probes; every other table names its own
        let columns = match &spec.analysis {
            RequestAnalysis::Transient { .. } => {
                let shown = probes.iter().enumerate().map(|(at, probe)| TableColumn::probe(probe.label(), at));
                let derived = SignalNames::of(ir, &probes, &gradients).columns().into_iter().map(TableColumn::from);
                std::iter::once(TableColumn::from("time")).chain(shown).chain(derived).collect()
            }
            _ => Vec::new(),
        };
        let rows = Table::of(columns, Default::default());
        Ok(Session { circuit: Some(circuit), stage: RunStage::Ready, design: design.clone(), spec: spec.clone(), probes, swept, streams: Arc::new(streams), rows, context, transfer, noise, gradients, actions: Vec::new(), timed_sets: Vec::new(), timed_sent: Vec::new(), forceable_nodes: Vec::new(), force_marks: Vec::new(), sources: NodeSources::default(), params: table, outcome: RunOutcome::opened(fusion), compile_timing, table_rows: None, verdict: RunVerdict::default() })
    }

    /// A circuit of `design` with the run's `options`, its instances in units or each as its own device as `fusion` says. The
    /// design is compiled: nothing is built here.
    pub(crate) fn circuit_of(design: &CompiledDesign, options: &RequestOptions, fusion: FusionChoice) -> Result<CircuitInstance, Failure> {
        let (ir, compiled) = (design.ir(), design.compiled());
        let session_parameters = crate::parameters::SessionParameters::of(ir, options);
        let circuit = match Session::netlist_of(ir, options, &session_parameters, fusion) {
            Some(netlist) => netlist.circuit(compiled),
            None => compiled.circuit(),
        };
        let mut circuit = circuit.map_err(|error| Failure::Backend(format!("the compiled design cannot bind: {error}")))?;
        circuit.set_workers(Workers::of_count(options.threads.and_then(|count| NonZeroUsize::new(count as usize))));
        Ok(circuit)
    }

    /// Makes the run about to start one the host may stop at any microstep and force the carriers of (§23.1): every instance is its
    /// own device, and the fusion report says why. A fused circuit is bound again from the compiled design, with everything the
    /// host said on it; a refusal leaves the session as it was.
    pub(crate) fn bind_interactive(&mut self) -> Result<(), Failure> {
        if self.outcome.fusion.decision.is_fused() {
            let written = Session::written_nets(self.circuit.as_ref().ok_or_else(Session::ran)?);
            self.circuit = Some(self.bound_again(written, FusionChoice::Members)?);
        }
        self.outcome.fusion = self.outcome.fusion.clone().interactive();
        Ok(())
    }

    /// The nodeset of the request as `circuit`, bound just now, knows its nodes.
    pub(crate) fn seed_again(&mut self, circuit: &CircuitInstance) -> Result<(), Failure> {
        self.context.nodeset = Session::seeds(circuit, &Session::nodeset_of(self.ir(), &self.spec)?)?;
        Ok(())
    }

    /// The fusion of a run of `spec` on `design`, as the session opens: what is decided, and its report.
    fn fusion_of(design: &CompiledDesign, spec: &RunSpec) -> (FusionDecision, FusionRunReport) {
        let (ir, plan) = (design.ir(), design.compiled().fusion());
        let decision = FusionDecision::of(&spec.options, ir).with_gradients(!spec.differentiated().is_empty());
        let report = FusionRunReport::of(decision.clone(), &spec.options, plan, plan.report(ir));
        (decision, report)
    }

    /// The session as it was before the run whose circuit is `run`'s, which a cancel ended inside its operating point: nothing
    /// of it happened. The design is bound again, for the solve was left half done, and everything the host said is kept: the
    /// next call begins again. The run is gone before the new circuit is bound, for an extern library may hold what a circuit
    /// runs with.
    pub(crate) fn never_ran(&mut self, run: LiveRun) -> Result<(), Failure> {
        let written = Session::written_nets(run.transient.circuit());
        drop(run);
        let (decision, report) = Session::fusion_of(&self.design, &self.spec);
        self.circuit = Some(self.bound_again(written, decision.choice(&self.spec.options))?);
        self.outcome.fusion = report;
        self.outcome.gradients = None;
        self.verdict = RunVerdict::default();
        self.stage = RunStage::Ready;
        Ok(())
    }

    /// The param, or the leaf of a composite one, a `dc` run sweeps, resolved against the design; none for any other analysis.
    fn swept_of(ir: &Ir, spec: &RunSpec) -> Result<Option<ParamTarget>, Failure> {
        Ok(match &spec.analysis {
            RequestAnalysis::Dc { sweep, from, to, step } => {
                let target = ParamTarget::resolve(ir, ir.top().path(), sweep, Some(&HostValue::Real(*from)))?;
                // a sweep of a key param needs one elaboration per value, which a batch gives (`sweeps`): refused before
                // anything compiles, and a param an extern descriptor marks once the descriptor is read
                target.refuse_structural(ir, &ExternalStructure::NONE, &HostValue::Real(*from))?;
                target.refuse_rounded_steps(ir, *from, *to, *step)?;
                Some(target)
            }
            _ => None,
        })
    }

    /// What gives the derived params of a design: its compiled library, or `Underived` when nothing was compiled, which refuses
    /// every derive by name (`E0802`).
    fn derive_of(compiled: Option<&Compiled>) -> &dyn Derive {
        match compiled {
            Some(compiled) => compiled,
            None => &Underived,
        }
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
        // every analysis of the run reads the token between two solves
        context.cancel = options.cancel.as_ref().map(CancelToken::flags);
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
    /// the instance `input` (`E0801` for an instance with no branch, or more than one, as `i(source)`), the node `output` (`E0801`), the `wrt` params (`E0801`; `P0010` for one a child
    /// derives a param from), and for `sens` that no printed signal is a discrete net (`P0010`).
    fn small_signal_of(ir: &Ir, spec: &RunSpec, probes: &[Probe]) -> Result<Option<Transfer>, Failure> {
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
                Ok(Some(Transfer { input: transfer_input, output: NodeIdentifier::Anonymous(node.id().index()) }))
            }
            RequestAnalysis::Sensitivity { .. } => match probes.iter().find_map(Probe::without_derivative) {
                Some(refusal) => Err(refusal),
                None => Ok(None),
            },
            // a `noise` run prints its densities and operating-point variables: any other entry of `print` has no column
            // there, and is refused rather than dropped
            RequestAnalysis::Noise { .. } => {
                for entry in &spec.print {
                    let columns = Probe::resolve_all(ir, top, entry)?;
                    if let Some(refusal) = columns.iter().find_map(|probe| probe.outside_noise(entry)) {
                        return Err(refusal);
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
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

    /// What the run gives beside its table: the noise report, the Fourier tables, the statistics and the timing of a transient,
    /// and the fusion report, which alone is there before the run.
    pub fn outcome(&self) -> &RunOutcome {
        &self.outcome
    }

    /// What the checks and the `fatal`s of the run so far say, those of the streams the host does not keep included: the filter
    /// of the request chooses what a sink is shown, and the verdict is that of the whole run. The records of an analysis at the
    /// last instant are that analysis's own and are not counted here.
    pub fn verdict(&self) -> Verdict {
        self.verdict.so_far()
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
    /// chosen, checked and elaborated. `open` and `Project::check` run the same code, so a check
    /// finds what a run would.
    pub(crate) fn elaborate(project: &Project, spec: &RunSpec) -> Result<FrontEnd, Failure> {
        let mut clock = StageClock::start();
        let design = project.design(spec)?;
        let load = clock.since_last();
        match Session::staged(&design, spec, project.denies_warnings(), &mut clock) {
            Ok((checked, check)) => match Session::elaborated(&checked, spec) {
                Ok((ir, declared)) => {
                    let timing = FrontEndTiming { load, check, elaborate: clock.since_last() };
                    Ok(FrontEnd { ir, top: checked.top, declared, warnings: checked.warnings, timing, sources: SourceTexts::of(&design) })
                }
                Err(found) => {
                    drop(checked);
                    Err(Session::diagnosed("elaborate", design, found))
                }
            },
            Err(refused) => Err(refused.of(design)),
        }
    }

    /// A loaded design checked: its diagnostics empty, every item typed (reached from the top or not: a run fails as a
    /// check does), its top chosen and checked. The design, its top and its rendered warnings, which are the errors of the
    /// failure when `deny_warnings`.
    fn checked_design<'d>(design: &'d Design, spec: &RunSpec, deny_warnings: bool) -> Result<CheckedTop<'d>, Refused> {
        if !design.diagnostics().is_empty() {
            return Err(Refused::Load);
        }
        let warnings = Types::review_model(design).map_err(Refused::Checked)?;
        let top = Session::top_of(design, spec).map_err(|failure| Refused::Other(Box::new(failure)))?;
        let types = Types::check(design, &top).map_err(Refused::Checked)?;
        let warnings = Session::rendered_warnings(design, warnings, deny_warnings).map_err(Refused::Checked)?;
        Ok(CheckedTop { design, types, top, warnings })
    }

    /// [`Self::checked_design`], and the time it took on `clock`.
    fn staged<'d>(design: &'d Design, spec: &RunSpec, deny_warnings: bool, clock: &mut StageClock) -> Result<(CheckedTop<'d>, Duration), Refused> {
        let checked = Session::checked_design(design, spec, deny_warnings)?;
        Ok((checked, clock.since_last()))
    }

    /// The warnings of a checked design, each rendered against its file; a failure of the `typeck` stage that holds them as
    /// errors when `deny` and there is one (§0.2).
    pub(crate) fn warned(design: Design, found: Vec<DesignDiagnostic>, deny: bool) -> Result<(Design, Vec<String>), Failure> {
        match Session::rendered_warnings(&design, found, deny) {
            Ok(rendered) => Ok((design, rendered)),
            Err(denied) => Err(Session::diagnosed("typeck", design, denied)),
        }
    }

    /// The warnings `found` rendered, or, when `deny` and there is one, the errors they are.
    fn rendered_warnings(design: &Design, found: Vec<DesignDiagnostic>, deny: bool) -> Result<Vec<String>, Vec<DesignDiagnostic>> {
        if deny && !found.is_empty() {
            return Err(found.into_iter().map(|d| DesignDiagnostic { file: d.file, diagnostic: d.diagnostic.denied() }).collect());
        }
        Ok(found.iter().map(|d| Failure::rendered(design, d)).collect())
    }

    /// The warnings of the check of this session's design, each rendered against its file.
    pub fn warnings(&self) -> &[String] {
        self.design.warnings()
    }

    /// A checked design elaborated at `top`. The before-run bindings of key params are elaboration inputs: the
    /// elaborator lowers the variant of their values; every other binding is written after.
    fn elaborated(checked: &CheckedTop<'_>, spec: &RunSpec) -> Result<(Arc<Ir>, DeclaredItems), Vec<DesignDiagnostic>> {
        let given: Vec<(String, String)> = spec.params.iter().map(|(entry, value)| (entry.clone(), value.written())).collect();
        let bound = piperine_language::elaboration::StructuralOverrides::new(&given);
        let bound = bound.with_observed(&spec.print);
        let bound = bound.with_read_nodes(spec.named_nodes().map(|(_, entry)| entry));
        let bound = match &spec.analysis {
            RequestAnalysis::Dc { sweep, from, .. } => bound.with_first_point(sweep, *from),
            _ => bound,
        };
        let ir = Session::elaborated_ir(checked, bound)?;
        Ok((Arc::new(ir), DeclaredItems::of_design(checked.design)))
    }

    /// The IR of `design` at `top` for the bindings `bound`. A design only the first point of its `dc` sweep breaks is refused by the
    /// code of a point (§23.1 rule 5): a `where` it makes false is `E0802`.
    fn elaborated_ir(checked: &CheckedTop<'_>, bound: piperine_language::elaboration::StructuralOverrides) -> Result<Ir, Vec<DesignDiagnostic>> {
        let refused = match Elaborator::new(checked.design).run_checked(&checked.types, &bound) {
            Ok(ir) => return Ok(ir),
            Err(refused) => refused,
        };
        Elaborator::new(checked.design).run_checked(&checked.types, &bound.without_first_point())?;
        Err(refused
            .into_iter()
            .map(|mut found| {
                if found.diagnostic.code == "E0317" {
                    found.diagnostic.code = Cow::Borrowed("E0802");
                }
                found
            })
            .collect())
    }

    /// The stages of an open up to `last` and no further: what a bench that times one stage runs at a size whose later
    /// stages it need not pay. The time of each stage run, the others zero; `Build` and `Library` run the compile
    /// whole, `Bind` is [`Session::open`] itself.
    pub fn open_until(project: &Project, spec: &RunSpec, settings: &Settings, last: CompileStage) -> Result<CompileTiming, Failure> {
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
        let checked = match Session::staged(&design, spec, project.denies_warnings(), &mut clock) {
            Ok((checked, check)) => {
                timing.set(CompileStage::Check, check);
                checked
            }
            Err(refused) => return Err(refused.of(design)),
        };
        if last == CompileStage::Check {
            return Ok(timing);
        }
        let ir = match Session::elaborated(&checked, spec) {
            Ok((ir, _)) => ir,
            Err(found) => {
                drop(checked);
                return Err(Session::diagnosed("elaborate", design, found));
            }
        };
        drop(checked);
        timing.set(CompileStage::Elaborate, clock.since_last());
        if last == CompileStage::Elaborate {
            return Ok(timing);
        }
        // the design `open` builds: the one its params ask, refused as `open` refuses them
        let reads = GradientParams::of(&ir, spec)?.reads(&ir);
        let transpiler = Transpiler::differentiated(ir, reads).map_err(|e| LinkFailure { project, spec }.of(e))?;
        timing.set(CompileStage::Plan, clock.since_last());
        if last == CompileStage::Plan {
            return Ok(timing);
        }
        if last == CompileStage::Print {
            transpiler.source().map_err(|e| Failure::Backend(e.to_string()))?;
            timing.set(CompileStage::Print, clock.since_last());
            return Ok(timing);
        }
        let compiled = transpiler.compile(settings).map_err(|e| LinkFailure { project, spec }.of(e))?;
        timing.set_compile(compiled.report());
        Ok(timing)
    }

    /// What a `noise` run measures and refers to, resolved at open; `None` for any other analysis.
    /// Kept for a Rust host that resolves a noise probe before the run (`tests/noise.rs`).
    pub fn noise_probe(&self) -> Option<&NoiseProbe> {
        self.noise.as_ref()
    }

    /// The top module's name.
    pub fn top(&self) -> &str {
        self.design.top()
    }

    /// The elaborated design.
    pub(crate) fn ir(&self) -> &Ir {
        self.design.ir()
    }

    /// The request this session runs.
    pub fn spec(&self) -> &RunSpec {
        &self.spec
    }

    /// Makes the transient of the session fast or normal, before it runs: `P0012` once it has begun, `P0010` where no
    /// fast run is (§17.2).
    pub fn set_fast(&mut self, choice: FastChoice) -> Result<(), Failure> {
        if !matches!(self.state(), SessionState::Ready) {
            return Err(Failure::Host { code: "P0012", message: "the run has begun: `fast` is chosen before `run`".to_string() });
        }
        self.spec = self.spec.with_fast(choice)?;
        Ok(())
    }

    /// The columns the result shows: the run's `print` entries resolved, in order, or the top's
    /// own signals and ports when it has none.
    pub fn probes(&self) -> &[Probe] {
        &self.probes
    }

    /// How the design was built: compiled now, or found in the cache.
    pub fn built(&self) -> SessionBuilt {
        self.design.built()
    }

    /// Why the design was linked by the compiler's own linker when it was built now ([`CompiledDesign::own_linker`]).
    pub fn own_linker(&self) -> Option<OwnLinkerReason> {
        self.design.own_linker()
    }

    /// The bound circuit, for a host that runs an analysis of its own; `None` once the
    /// session's run has taken it.
    pub(crate) fn circuit(&mut self) -> Option<&mut CircuitInstance> {
        self.circuit.as_mut()
    }

    /// The request's analysis on the bound circuit, its result as a table; `sink` is lent for this call, and the records of the
    /// run reach it as the solver delivers them. It is `run_until` with no wait and no stop: a suspended transient goes on to its
    /// stop, and the table is the whole run's, whose rows the session holds too without a copy (`Session::table`). A run its `CancelToken` stopped is
    /// `Failure::Cancelled`, and a transient is then suspended. A second run is `P0012` until `continue_to` moves the stop. A
    /// request with a batch key is refused (`P0010`): `Batch::run` runs it.
    ///
    /// The run works on a stack of its own, on the thread of the call, so any thread may ask for it; `sink` is called on that thread
    /// too, on the thread's own stack.
    pub fn run(&mut self, sink: &mut dyn RunSink) -> Result<Table, Failure> {
        RunStack::lent()?.observed(sink, |sink| self.run_whole(sink)).map_err(|failure| self.located(failure))
    }

    /// `failure` of a run at the placements it names, the design read again for their lines.
    pub(crate) fn located(&self, failure: Failure) -> Failure {
        failure.located(self.ir(), self.design.sources(), || self.design.source(&self.spec))
    }

    /// [`Session::run`], on the stack of the run.
    fn run_whole(&mut self, sink: &mut dyn RunSink) -> Result<Table, Failure> {
        self.refuse_batch()?;
        self.admit(SessionCall::Run)?;
        if !self.runs_a_transient() {
            if self.run_analysis(sink)? {
                return Err(Failure::Cancelled);
            }
        } else if self.run_on(&[], None, sink)?.reason == StopReason::Cancelled {
            return Err(Failure::Cancelled);
        }
        Ok(self.table().clone())
    }

    /// `P0010` when the request asks a batch: many runs, which one session is not.
    fn refuse_batch(&self) -> Result<(), Failure> {
        let given = [("sweeps", self.spec.sweep.is_some()), ("mc", self.spec.monte_carlo.is_some()), ("optimize", self.spec.optimize.is_some())];
        match given.iter().find(|(_, given)| *given) {
            Some((key, _)) => Err(Failure::Host { code: "P0010", message: format!("this run is a batch (`{key}`): run it with `Batch::run`") }),
            None => Ok(()),
        }
    }

    /// What a run needs before it starts, said before anything of the session changes: a source on each node port of the top, a
    /// value on each `in` port, and one use of the rows.
    pub(crate) fn refuse_not_ready(&self) -> Result<(), Failure> {
        if self.spec.options.table_file.is_some() && self.spec.plot.is_some() {
            return Err(Failure::Backend("a table file and a plot cannot both be asked: the plot draws rows the file keeps out of memory".into()));
        }
        self.sources.require_all(self.design.ir())?;
        self.require_solvable_circuit()?;
        self.require_inputs(self.circuit.as_ref().ok_or_else(Session::ran)?)
    }

    /// The run of an analysis that is no transient, in one call: its table is kept, and the session is over. `true` when
    /// the run's `CancelToken` ended an analysis with points at the point it was at: its rows are kept too, and it is over.
    /// A failed run keeps the rows it made (`Session::table`).
    pub(crate) fn run_analysis(&mut self, sink: &mut dyn RunSink) -> Result<bool, Failure> {
        self.refuse_not_ready()?;
        let circuit = self.circuit.take().ok_or_else(Session::ran)?;
        match self.analysis_table(circuit, sink) {
            Ok(()) => {
                self.stage = RunStage::Over;
                Ok(false)
            }
            Err(Failure::Cancelled) if self.spec.analysis.has_points() => {
                self.stage = RunStage::Over;
                Ok(true)
            }
            Err(failure) => Err(self.failed(failure)),
        }
    }

    /// Runs the analysis on `circuit`, its rows into `self.rows` and to `sink` as they are made, with its files written:
    /// those of a run its `CancelToken` stopped hold what was made.
    fn analysis_table(&mut self, circuit: CircuitInstance, sink: &mut dyn RunSink) -> Result<(), Failure> {
        let failure = Rc::new(RefCell::new(None));
        let seconds_per_tick = circuit.bound().digital.plan().resolution.seconds_per_tick;
        let gradients = self.gradient_entries();
        let mut file = None;
        let ran = {
            let lent = match self.spec.options.record_file.clone() {
                Some(path) => LentSink::new(file.insert(RecordFile::create(&path, sink)?)),
                None => LentSink::new(sink),
            };
            let mut records = lent.clone();
            let mut made = Table::default();
            let mut delivery = self.delivery(seconds_per_tick, &mut records, &failure);
            delivery.gradients = gradients.clone();
            let ran = self.analysis(circuit, delivery, RowFeed::new(&mut made, Box::new(lent)));
            self.rows = made;
            ran
        };
        let written = file.map_or(Ok(()), |mut file| file.finish());
        self.keep_gradients(gradients.as_ref());
        let stopped = matches!(ran, Err(Failure::Cancelled)) && self.spec.analysis.has_points();
        // a file that cannot be written is said, a stop being no reason to lose it; a run that failed keeps its own failure
        let ran = match ran {
            Ok(()) => written,
            Err(_) if stopped => written.and(Err(Failure::Cancelled)),
            failed => failed,
        };
        let complete = ran.is_ok() || (stopped && matches!(ran, Err(Failure::Cancelled)));
        if let (true, Some(path)) = (complete, &self.spec.options.table_file) {
            self.table_rows = Some(TableFile::write_table(path, &self.rows)?);
        }
        // a record that could not be decoded is a defect the run reports first: the records
        // before it were delivered, none after it was guessed
        let broken = failure.borrow_mut().take();
        broken.map_or(ran, Err)
    }

    /// The solver's sink of this run: the records of the session's streams go to `sink`, and the first that cannot be decoded is
    /// kept in `failure`. `seconds_per_tick` is the resolution of the run's digital engine, which the due ticks of an extern
    /// device's records are stamped with.
    fn delivery<'k>(&self, seconds_per_tick: f64, sink: &'k mut dyn RunSink, failure: &Rc<RefCell<Option<Failure>>>) -> Box<RecordDelivery<'k>> {
        let external = ExternalDelivery::new(self.streams.external_read(), seconds_per_tick);
        Box::new(RecordDelivery { streams: self.streams.clone(), sink, failure: failure.clone(), recorder: None, finished: Rc::new(RefCell::new(None)), point: Rc::new(RefCell::new(None)), decoded: Record::empty(), deny_warnings: self.design.denies_warnings(), external, verdict: self.verdict.clone(), gradients: None })
    }

    /// How many rows the run wrote to the `table_file` of its options; `None` before the run or when the options name none.
    pub fn table_file_rows(&self) -> Option<u64> {
        self.table_rows
    }

    /// The request's analysis on `circuit`, which is no transient, every observation of the solver to `delivery`: the runner of
    /// the analysis's family runs.
    fn analysis<'k>(&'k mut self, circuit: CircuitInstance, delivery: Box<RecordDelivery<'k>>, rows: RowFeed<'k>) -> Result<(), Failure> {
        let design = self.design.ir().clone();
        // a time is refused when an action is given, and a force: nothing waits for a run that has no time to land on
        if let Some(waiting) = self.actions.first() {
            return Err(Failure::Backend(format!("{} waits for a transient, and this run is `{}`", waiting.named, self.spec.analysis.name())));
        }
        let held = self.held_params(circuit.bound().digital.plan(), &[])?;
        let analysis = self.spec.analysis.clone();
        let run = AnalysisRun { session: self, circuit, delivery, design, held, rows };
        match analysis {
            RequestAnalysis::Op => OperatingPointRunner::new(run).solve(),
            RequestAnalysis::Transient { .. } => Err(Failure::Backend("a transient runs call by call (`Session::run_on`)".into())),
            RequestAnalysis::Dc { from, to, step, .. } => DcSweepRunner::new(run).solve(from, to, step),
            RequestAnalysis::Ac { from, to, grid } => FrequencyRunner::new(run).ac(from, to, grid),
            RequestAnalysis::Noise { from, to, grid, .. } => FrequencyRunner::new(run).noise(from, to, grid),
            RequestAnalysis::Tf { .. } => SmallSignalRunner::new(run).transfer_function(),
            RequestAnalysis::Pz { .. } => SmallSignalRunner::new(run).poles_and_zeros(),
            RequestAnalysis::Pss { period, tstab, max_step, print_step } => PeriodicRunner::new(run).solve(period, tstab, max_step, print_step),
            RequestAnalysis::Sensitivity { .. } => SensitivityRunner::new(run).solve(),
            RequestAnalysis::Sp { ports, z0, from, to, grid } => ScatteringRunner::new(run).solve(&ports, &z0, from, to, grid),
        }
    }

    /// The params `print` names that no net of `plan` holds, and every composite param it names, each with the
    /// value the table gives it and the changes of `timed`: a row reads them from here.
    fn held_params(&self, plan: &DigitalPlan, timed: &[TimedChange]) -> Result<Vec<Held>, Failure> {
        self.held_in(&self.probes, &self.params, plan, timed)
    }

    /// [`Session::held_params`] of the entries `probes`, with the values of `table` and the nets of `plan`.
    pub(crate) fn held_in(&self, probes: &[Probe], table: &Params, plan: &DigitalPlan, timed: &[TimedChange]) -> Result<Vec<Held>, Failure> {
        probes
            .iter()
            .filter_map(|probe| match probe {
                Probe::Param { path, value_type: ty } if plan.net_by_name(path).is_none() => {
                    let (instance, param) = path.rsplit_once('.')?;
                    let changes = timed.iter().filter(|t| t.change.instance == instance && t.change.param == param).map(|t| (t.at, t.change.value)).collect();
                    Some(Ok(Held::new(path.clone(), ty.clone(), table.get(instance, param)?, changes)))
                }
                Probe::Shaped { path, shape, leaf, .. } => {
                    let (instance, param) = path.rsplit_once('.')?;
                    let initial = table.composite_bytes(instance, param)?.to_vec();
                    let ty = self.ir().instance_at(instance)?.body().params().iter().find(|p| p.name == param)?.value_type.clone();
                    let changes = timed.iter().filter(|t| t.change.instance == instance && t.change.param == param).filter_map(|t| Some((t.at, t.change.bytes.clone()?))).collect();
                    Some(Held::composite(path.clone(), ty, shape, leaf.as_deref(), initial, changes))
                }
                _ => None,
            })
            .collect()
    }

    /// The bytes of the held param at `path` at the start of a run, as a param's net holds them.
    fn held_bytes(held: &[Held], path: &str) -> Option<Vec<u8>> {
        held.iter().find(|h| h.path == path).map(|h| h.bytes_at(0.0))
    }

    /// The bytes `range` of `bytes`, or all of them; `None` when they end before it.
    fn part_of(bytes: Vec<u8>, range: Option<Range<u64>>) -> Option<Vec<u8>> {
        let Some(range) = range else { return Some(bytes) };
        bytes.get(usize::try_from(range.start).ok()?..usize::try_from(range.end).ok()?).map(<[u8]>::to_vec)
    }

    /// The bytes `range` of the net at `path` at an operating point: the design's, else what the host holds for it.
    fn point_bytes(circuit: &CircuitInstance, held: &[Held], path: &str, range: Option<Range<u64>>) -> Option<Vec<u8>> {
        Session::discrete(circuit, path, range.clone()).or_else(|| Session::held_bytes(held, path).and_then(|bytes| Session::part_of(bytes, range)))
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
            Probe::Current { path, .. } => return Err(Failure::Backend(format!("`i({path})` is a sum of branch currents: it has no solved analog net"))),
            Probe::OperatingPointVariable { path, .. } => return Err(Failure::Backend(format!("`{path}` is an operating-point variable: it has no solved analog net"))),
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

    /// The bytes `range` of the discrete net at `path` in the bound design, or all of them: its index in the digital
    /// plan is its id. An array net holds its elements apart, every element in order, one never committed at its initial
    /// value, and only the ones the range covers are read.
    fn discrete(circuit: &CircuitInstance, path: &str, range: Option<Range<u64>>) -> Option<Vec<u8>> {
        let b = circuit.bound();
        let id = b.digital.plan().net_by_name(path)?;
        let count = b.digital.plan().element_count(id);
        let range = match range {
            Some(range) => range,
            None if count == 0 => return Some(b.digital.read(id).to_vec()),
            None => 0..count.checked_mul(u64::from(b.digital.plan().place_of(id).2))?,
        };
        let length = usize::try_from(range.end.checked_sub(range.start)?).ok()?;
        b.digital.read_window(id, range.start, length).map(Cow::into_owned)
    }

    /// What the design declares: every param with its value as the run uses it (the
    /// session's own table, `set`s and what they derive included), the top's ports and every
    /// record stream. No analysis runs, and none is needed.
    pub fn metadata(&self) -> Metadata {
        Metadata::of(self.ir(), &self.params, self.design.declared(), self.gradients.without())
    }

    /// The top of `spec` and what its design declares, elaborated and nothing else: no analysis
    /// runs (`piperine info`). The request's `params` are applied to the table, and what a placement derives from them is given by
    /// the compiled design's derive functions, every param type included, so the values shown are the ones a run uses. The design
    /// is compiled only when the request sets a param and some placement derives a param; `settings` is asked for then and not
    /// otherwise, and nothing is built. Diagnostics are the `Failure` of a design that does not elaborate, as `Session::open`
    /// gives them.
    pub fn describe(project: &Project, spec: &RunSpec, settings: &dyn Fn() -> Result<Settings, Failure>) -> Result<(String, Metadata), Failure> {
        let FrontEnd { ir, top, declared, .. } = Session::elaborate(project, spec)?;
        let excluded = GradientParams::excluded(&ir, spec)?;
        let mut table = Params::of(&ir);
        let sets_a_param = !spec.params.is_empty();
        let compiled = if sets_a_param && !table.plan().bindings().is_empty() {
            // the derive functions alone are read, which a gradient does not change
            let transpiler = Transpiler::new(ir.clone()).map_err(|e| Failure::Backend(e.to_string()))?;
            Some(transpiler.compile(&settings()?).map_err(|e| Failure::Backend(e.to_string()))?)
        } else {
            None
        };
        let derive = Session::derive_of(compiled.as_ref());
        let mut write = HostWrite::over(&table);
        for (entry, value) in &spec.params {
            let target = ParamTarget::resolve(&ir, ir.top().path(), entry, Some(value))?;
            Session::give_request(&mut write, &ir, &target, value)?;
        }
        write.commit(&mut table, derive, &mut Unbound)?;
        Ok((top, Metadata::of(&ir, &table, &declared, &excluded)))
    }

    /// The plot of the run that has completed, drawn from the rows of its table: every accepted
    /// step without `print_step`, the grid's rows with it; `P0010` for an operating point, and a
    /// `Failure` before the run and while it is suspended. It draws the signals: the derivatives of a run with `gradients`,
    /// each on a scale of its own, are in the table alone.
    pub fn plot(&self) -> Result<Plot, Failure> {
        if self.spec.plot.is_none() || !matches!(self.state(), SessionState::Finished(_)) {
            return Err(Failure::Backend("no plot: the request has no `plot`, or the session has not run".into()));
        }
        match self.outcome.gradients.as_ref().filter(|gradients| !gradients.signal_columns.is_empty()) {
            Some(gradients) => Plot::of(&self.table().without_last(gradients.signal_columns.len()), &self.spec.analysis),
            None => Plot::of(self.table(), &self.spec.analysis),
        }
    }

    /// The `top` key, else the one module without ports and without a result of the root crate (`P0011` when there
    /// is none or several, the candidates listed): a module with a result is no top (§23.1 rule 1).
    fn top_of(design: &Design, spec: &RunSpec) -> Result<String, Failure> {
        if let Some(top) = &spec.top {
            return Ok(top.clone());
        }
        let root = design.root_crate();
        let candidates: Vec<&str> = root.modules().into_iter().filter(|m| m.stands_alone()).filter_map(|m| m.name()).collect();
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
    pub(crate) fn with_observed(ir: Arc<Ir>, probes: &[Probe]) -> Arc<Ir> {
        let wanted: Vec<(BodyId, usize)> = probes
            .iter()
            .filter_map(|probe| match probe {
                Probe::OperatingPointVariable { instance, name, .. } => {
                    let body = ir.instance_at(instance)?.body();
                    body.observables().iter().position(|observable| observable.host_name() == *name).map(|k| (body.id(), k))
                }
                _ => None,
            })
            .collect();
        if wanted.is_empty() { ir } else { Arc::new(ir.with_observed(&wanted)) }
    }

    /// The run's `print` entries resolved against `ir` (`E0801` for one that names nothing),
    /// or the top's own signals. Whichever analysis asks, they are the same: they are what the design is built to give, and a
    /// design is opened again for any analysis of the same `print`. `ResolvedRequest::of` leaves out of the second what the
    /// analysis cannot print.
    pub(crate) fn probes_of(ir: &Ir, spec: &RunSpec) -> Result<Vec<Probe>, Failure> {
        let top = ir.top().path();
        if spec.print.is_empty() {
            return Ok(Probe::defaults(ir, top));
        }
        spec.print.iter().map(|entry| Probe::resolve_all(ir, top, entry)).collect::<Result<Vec<_>, Failure>>().map(|all| all.into_iter().flatten().collect())
    }

    /// The warnings of the arrays the default table of this run leaves out; none when `print` names what to print, and none
    /// for an `sp` run, whose table is the S-matrix.
    pub(crate) fn probes_left_out(ir: &Ir, spec: &RunSpec) -> Vec<String> {
        if !spec.print.is_empty() || matches!(spec.analysis, RequestAnalysis::Sp { .. }) {
            return Vec::new();
        }
        Probe::defaults_left_out(ir, ir.top().path())
    }

    /// Packages stage diagnostics with the design that owns their sources.
    fn diagnosed(stage: &'static str, design: Design, found: Vec<DesignDiagnostic>) -> Failure {
        Failure::Diagnostics { stage, design: Box::new(design), found }
    }
}

/// A design whose top is chosen and checked: what its elaboration takes.
struct CheckedTop<'d> {
    /// The design read.
    design: &'d Design,
    /// The check of `top`.
    types: Types<'d>,
    /// The module the run elaborates.
    top: String,
    /// The warnings of the check, rendered.
    warnings: Vec<String>,
}

/// Why a design did not pass its check, before the failure that holds the design is made.
enum Refused {
    /// The design did not load.
    Load,
    /// The check found errors (denied warnings among them).
    Checked(Vec<DesignDiagnostic>),
    /// A failure with no diagnostic of the design.
    Other(Box<Failure>),
}

impl Refused {
    /// The failure of the run whose design was refused.
    fn of(self, design: Design) -> Failure {
        match self {
            Refused::Load => Failure::from_load(design),
            Refused::Checked(found) => Session::diagnosed("typeck", design, found),
            Refused::Other(failure) => *failure,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::At;

    /// A session over a design with a structural param, in a temporary directory.
    struct StructuralSession;

    impl StructuralSession {
        /// A session of a compiled switch behind 1 kOhm with a transient: `short` selects the body of `Sw`, so it is structural.
        fn structural_session() -> (tempfile::TempDir, Session) {
            let dir = tempfile::tempdir().expect("tmp");
            let file = dir.path().join("bench.msl");
            let text = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\npub module Sw(a: Electrical, b: Electrical) { short: f64 = 1.0; }\nanalog for Sw { if short > 0.5 { v(a, b) +> 0.25; } else { i(a, b) +> 0.0; } }\nmodule Top() {\n    signal s: Electrical;\n    signal a: Electrical;\n    let v1 = Vsource(s, gnd) { dc: 1.0 };\n    let r1 = Resistor(s, a) { r: 1k };\n    let m = Sw(a, gnd);\n}\n";
            std::fs::write(&file, text).expect("write");
            let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let overrides = crate::request::RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), top: Some("Top".into()), ..Default::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let session = Session::open(&project, &spec, &piperine_parity::compile_cache::CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            (dir, session)
        }
    }

    #[test]
    fn set_refuses_a_structural_param_after_the_start_before_the_run() {
        // HII-13 AC 3 (§23.1 rule 7, F12): a set of a structural param at 0.5 us is E0803 naming
        // it, given before the run starts, and the session still runs; the same set at 0 is refused
        // too (F1): the body was elaborated with the old value, so the write would run its variant
        let (_dir, mut session) = StructuralSession::structural_session();
        match session.set("m.short", HostValue::Real(0.0), At::Time(5e-7)) {
            Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("Top.m.short"), "{message}"),
            other => panic!("E0803, found {other:?}"),
        }
        assert!(session.circuit().is_some(), "the refusal ran no analysis");
        match session.set("m.short", HostValue::Real(0.0), At::Start) {
            Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("Top.m.short"), "{message}"),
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
