//! The structure of one body: its params, nodes, branches, children and the records that tie them together.

use crate::differentiate::BodyPartials;
use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::dependencies::DependenciesMemo;
use crate::ids::{BodyId, ExpressionId, NatureId, StatementId};
use crate::real::IrReal;
use crate::model::{Carrier, CarrierWindow, TypeConstant, Drive, ElementNames, EmptyArray, Event, EventSource, GenericInstance, HistorySites, Hoisted, NodeArray, NoiseSource, Observable, UnlistedObservable, IrOrigin, PartialDerivative, WholeDerivative, DigitalReaction, SessionParameter, AnalogSite, Stream, TraceSite, ValueType};

/// A module body and the analog, digital and structural records it owns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyData {
    pub(crate) name: String,
    pub(crate) origin: IrOrigin,
    pub(crate) params: Vec<BodyParam>,
    pub(crate) nodes: Vec<BodyNode>,
    pub(crate) branches: Vec<Branch>,
    pub(crate) limits: Vec<AnalogSite>,
    pub(crate) stimuli: Vec<AnalogSite>,
    pub(crate) locals: Vec<Local>,
    pub(crate) analog: Option<Vec<StatementId>>,
    pub(crate) children: Vec<Child>,
    /// The instance of a generic module this body lowers; `None` for a module as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) instance: Option<GenericInstance>,
    /// The discrete carriers (`in`/`out` ports of a `Bit` type, `signal`s): ports first.
    #[serde(default)]
    pub(crate) carriers: Vec<Carrier>,
    /// The arrays of nodes: each names `count` consecutive entries of `nodes`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) node_arrays: Vec<NodeArray>,
    /// The arrays declared with no element, each by its name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) empty_arrays: Vec<EmptyArray>,
    /// The names of the elements of each array of carriers whose element `k` is not `name[k]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) element_names: Vec<ElementNames>,
    /// The carriers whose initial value holds whoever drives them (`Body::keeps_initial_value`), by index.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) kept_initial_values: BTreeSet<u32>,
    /// The window of an array of carriers each child's port is given, parallel to `child_carriers`: `None` for a port
    /// bound whole or to a scalar carrier.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) child_windows: Vec<Vec<Option<CarrierWindow>>>,
    /// The definitions `c = value;` and `c = value after d;`, in source order.
    #[serde(default)]
    pub(crate) drives: Vec<Drive>,
    /// The table of locals the drives and the events read and bind (a loop, or a closure's parameter, in the value of a
    /// definition or the argument of an event), which all of them share; empty when none binds a local of its own, and they
    /// read `locals`.
    /// See `Body::drive_locals`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) drive_locals: Vec<Local>,
    /// The events the body's reactions wait on, by index.
    #[serde(default)]
    pub(crate) events: Vec<Event>,
    /// The `on` blocks of the body's `digital` blocks, in source order.
    #[serde(default)]
    pub(crate) reactions: Vec<DigitalReaction>,
    /// The record streams the body's `emit` sites write, by index.
    #[serde(default)]
    pub(crate) streams: Vec<Stream>,
    /// The history sites: each `ddt` that is not a whole addend of an unconditional contribution, `delay`, `convolve` and
    /// `last_accepted`, by identity (`Expression::History`).
    #[serde(default, skip_serializing_if = "HistorySites::is_empty")]
    pub(crate) history_sites: HistorySites,
    /// The noise sources: each `noise(psd, name)` (§14.8), by index (`Expression::Noise`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) noise_sources: Vec<NoiseSource>,
    /// The session parameters the body reads (`simparam`, §14.4), one per name, by index
    /// (`Expression::SessionParameter`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) session_parameters: Vec<SessionParameter>,
    /// The trace sites: each `emit` in the `analog` block (§19 rule 4), by index
    /// (`Statement::Trace`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) traces: Vec<TraceSite>,
    /// The named `let`s of the body and of its `analog` block the host reads by path (§21 rule 5): one per name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) observables: Vec<Observable>,
    /// The statements run after the `analog` block, at an accepted solution only, for the values the observables of the body
    /// read: the `let`s that no `analog` statement reads. They write no branch and no site.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) observation: Vec<StatementId>,
    /// The named `let`s of the body the host cannot read by path, because their value places a primitive: named, so the refusal names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unlisted_observables: Vec<UnlistedObservable>,
    /// The `ddx` calls the elaborator differentiated (§14.2), by index, kept so a reader
    /// sees where one was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) partial_derivatives: Vec<PartialDerivative>,
    /// The `analog` block written again with the tangents of its roots, and the table of them (`differentiate::body_partials`);
    /// `None` for a body without a block, and before the partials are written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) partials: Option<BodyPartials>,
    /// The `ddt`s that are whole addends of a contribution, each by its addend's value, kept so a
    /// report names where the `ddt` was written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) whole_derivatives: Vec<WholeDerivative>,
    /// The modules placed in an expression whose nodes or `analog` statements joined this body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) hoisted: Vec<Hoisted>,
    /// The fixed zero-potential branches dropped from this body: each is one node in every
    /// instance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) merges: Vec<Merge>,
    /// The `pub` nodes and carriers of children this body reads (`inst.name`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) reaches: Vec<Reach>,
    /// The params of children whose value a read of this body took at elaboration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) frozen_params: Vec<FrozenParam>,
    /// The names of the params an initial value of this body reads and that are not `structural` (§8.1.2): the initial value holds the
    /// one they had at elaboration, so another value before a run is another body, and a write during a run changes no initial value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) initial_params: Vec<String>,
    /// The defaults that read a param no elaboration fixes, in the order of their params (§8.1.16): a host's write of what one
    /// reads recomputes it in each instance that holds it (`InstanceData::live_defaults`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) live_defaults: Vec<LiveDefault>,
    /// The params of placed instances that child params and live defaults read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) instance_reads: Vec<InstanceRead>,
    /// The ammeters `p.inflow()` adds, one per port read so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) inflows: Vec<Inflow>,
    /// The param values of each child (by index into `children`) that `Child::params` does not
    /// hold: set by `IrBuilder::child_param`, empty for a child with none. See `ChildValue`.
    #[serde(default)]
    pub(crate) child_params: Vec<Vec<(u32, ChildValue)>>,
    /// The carriers each child's carrier ports are bound to (by index into `children`): one entry
    /// per carrier port of the child's body, in its order, the parent's carrier or none (open).
    /// Set by `IrBuilder::bind_child_carriers`; empty for a child with none.
    #[serde(default)]
    pub(crate) child_carriers: Vec<Vec<Option<u32>>>,
    /// The foreign device this body stands for (`extern "cosim" module`, §8.5.7): `None` for a body lowered from MSL. An
    /// external body has ports and listed params and no behavior of its own (`Ir::check`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) external: Option<ExternalBody>,
    /// The memo of `Body::dependencies`: derived, so outside equality and serialization.
    #[serde(skip)]
    pub(crate) dependencies: DependenciesMemo,
}

impl Child {
    /// Releases the spare capacity of the child's name, terminals and params once the body is built.
    pub(crate) fn release_spare_capacity(&mut self) {
        self.name.shrink_to_fit();
        self.nodes.shrink_to_fit();
        self.params.shrink_to_fit();
    }
}

impl BodyData {
    /// The table of locals the code of a drive and of an event indexes: their own, or the body's when none binds a local.
    pub(crate) fn locals_of_drives(&self) -> &[Local] {
        if self.drive_locals.is_empty() { &self.locals } else { &self.drive_locals }
    }

    /// The values of the crossings that index the body's own table of locals: none when the drives and the events have a table
    /// of their own ([`Self::locals_of_drives`]). The number of a local says nothing without its table, so a reader of the body's
    /// code, which keeps, renames and prints locals by their numbers, takes no code of the other.
    pub(crate) fn crossings_over_body_locals(&self) -> impl Iterator<Item = ExpressionId> + '_ {
        let events = if self.drive_locals.is_empty() { self.events.as_slice() } else { &[] };
        events.iter().filter_map(|event| match event.source {
            EventSource::Cross { expression, .. } => Some(expression),
            _ => None,
        })
    }

    /// Releases the spare capacity of the lists that grow with the size of the body (its params, nodes, children and
    /// each child's own lists, carriers, windows and drives) once the body is built.
    pub(crate) fn release_spare_capacity(&mut self) {
        self.params.shrink_to_fit();
        self.nodes.shrink_to_fit();
        self.children.iter_mut().for_each(Child::release_spare_capacity);
        self.children.shrink_to_fit();
        self.carriers.shrink_to_fit();
        self.child_windows.shrink_to_fit();
        self.drives.shrink_to_fit();
    }
}

/// A body parameter, its type, default and constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyParam {
    /// The parameter's declared name.
    pub name: String,
    /// The parameter's value type.
    pub value_type: ValueType,
    /// The default value, if one was declared.
    pub default: Option<TypeConstant>,
    /// The `where` expression; it reads the param itself as `Expression::Param`. A `where` of a placed module that reads this
    /// param (a value over the placer's param, §8.1.1) is joined into it.
    pub check: Option<ExpressionId>,
    /// What the check judges when it is more than the param's own `where`: the params whose `where` it holds, by their path in the
    /// body (`laplace_nd#[0].den`), the param's own name first when it has a `where` of its own. `None` when the check is the param's own.
    #[serde(default)]
    pub check_label: Option<String>,
    /// What of the parameter's value the body's elaborated structure depends on.
    pub structure: ParamStructure,
    /// Who made the param.
    #[serde(default)]
    pub source: ParamProvenance,
    /// The parameter's source origin.
    pub origin: IrOrigin,
}

impl BodyParam {
    /// Whether some part of this param selects the body at elaboration.
    pub fn is_structural(&self) -> bool {
        self.structure != ParamStructure::Free
    }
}

/// The part of a param's value that selects the body at elaboration (MSL §8.1.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamStructure {
    /// Nothing: a write of the param during a run keeps the body.
    #[default]
    Free,
    /// Which variant of its enum it holds, and nothing the variant carries: a write that keeps the variant keeps the body.
    Variant,
    /// The whole value: a write makes another body.
    Whole,
}

impl ParamStructure {
    /// The word of the printed form; none for [`ParamStructure::Free`].
    pub fn word(self) -> Option<&'static str> {
        match self {
            ParamStructure::Free => None,
            ParamStructure::Variant => Some("variant-structural"),
            ParamStructure::Whole => Some("structural"),
        }
    }
}

/// Who made a param of a body. A host sees the params of the design, and none the compiler made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamProvenance {
    /// A param of the design: the author's, or one of the source the compiler places on a port of the top.
    #[default]
    Declared,
    /// A value a function value captured (§8.1.19), given to the instance that holds it.
    Captured,
    /// A param the body takes from an instance above it, to count its copies (§8.5.6).
    Multiplier,
}

/// A node slot declared by a body, before instance bindings are applied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyNode {
    /// The node's name in the body.
    pub name: String,
    /// The node's analog nature.
    pub nature: NatureId,
    /// The node's role in the body.
    pub role: NodeRole,
    /// The declared initial potential, if any.
    pub initial_value: Option<IrReal>,
    /// The node's source origin.
    pub origin: IrOrigin,
}

/// The role of a node slot in a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRole {
    /// A node exposed as a port.
    Port,
    /// A node declared within the body.
    Signal,
    /// A node of a child the body reaches into (`inst.name`, §8.2.8): the placement binds it to
    /// the child instance's node once the child is placed (`IrBuilder::bind_reached_node`), and
    /// the body's `reaches` list names which one.
    Reached,
}

/// An end of a probe or a branch: a node of the body (by index) or ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Terminal {
    /// A node slot of the body, by index.
    Node(u32),
    /// The reference node at zero potential.
    Ground,
    /// The child's own node `k` (a `signal` of the child's body): valid only in a slot of
    /// `Child::nodes`, where it keeps the authored placement a full view of the source
    /// (analog-structure Q1, S4). `Ir::check` names any other use.
    Own(u32),
}

/// An oriented branch between two terminals of a body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    /// The positive terminal of the branch.
    pub plus: Terminal,
    /// The negative terminal of the branch.
    pub minus: Terminal,
    /// The branch's contribution and unknown kind.
    pub kind: BranchKind,
}

impl BodyParam {
    /// The name of the param number `param` a body takes from the instance number `above` of those above it that stand for more than one
    /// copy (§8.5.6). It holds a `$`, so it is the name of no param of the module.
    pub fn inherited_name(above: usize, param: usize) -> String {
        format!("copies{above}$param{param}")
    }

    /// Whether the param is one of the design, which a host lists, reads and writes; one the compiler made is not.
    pub fn is_declared(&self) -> bool {
        self.source == ParamProvenance::Declared
    }

    /// The name of the check pin and function of this param's `where`: `check:` and what the check judges, the param's own name
    /// unless a placed module's `where` is joined into it (`check_label`).
    pub fn check_name(&self) -> String {
        format!("check:{}", self.check_label.as_deref().unwrap_or(&self.name))
    }
}

/// The contributions and unknown associated with a branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BranchKind {
    /// Only flow contributions: the sum is the branch's current.
    Flow,
    /// Only potential contributions: the branch has a private flow unknown.
    Potential,
    /// Both quantities may contribute, each under its own conditions (§11 rule 2): in a solve
    /// the enabled kind decides the branch's equation. Its private flow unknown is shaped like a
    /// potential branch's.
    Switch,
}

/// A branch dropped from a body because its kind is fixed to potential and every contribution to
/// it is a zero no condition selects, and nothing reads its flow (§11 rule 3): its two ends are
/// one node in every instance. The ends are terminals of the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merge {
    /// The positive terminal of the dropped branch.
    pub plus: Terminal,
    /// The negative terminal of the dropped branch.
    pub minus: Terminal,
}

/// A `pub` item of the child placement `child` (an index into `BodyData::children`) that this
/// body reads as `inst.name` (§8.2.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    /// The index of the child placement in the body.
    pub child: u32,
    /// The local slot and child item it represents.
    pub item: ReachedItem,
}

/// A param of a child that a read of this body took the value of while the design was elaborated (§8.2.8): a later write
/// of it would reach the child and not the read, so a host refuses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenParam {
    /// The path of the child below the instance of this body, `load` or `p.mid.c0`.
    pub instance: String,
    /// The name of the param in the child.
    pub param: String,
}

/// A public param of a placed instance that a value the host recomputes reads (§8.2.8): an expression a child's param or a live
/// default is computed by reads it as `Expression::Param(InstanceRead::FIRST + k)`, `k` its place in `Body::instance_reads`. No
/// other code of the body reads it: what it computes with holds the constant of elaboration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceRead {
    /// The name of the child of the body that holds the param.
    pub instance: String,
    /// The index of the param in the child's body.
    pub param: u32,
    /// The name of the param.
    pub name: String,
    /// Its type.
    pub value_type: ValueType,
}

impl InstanceRead {
    /// The first param index that names an instance read: no body declares so many params.
    pub const FIRST: u32 = 1 << 31;

    /// The place in `Body::instance_reads` that the param index `index` names, when it names one.
    pub fn place(index: u32) -> Option<usize> {
        index.checked_sub(InstanceRead::FIRST).map(|place| place as usize)
    }
}

/// A default the body recomputes: param `param` is `expression` over the body's earlier params (§8.1.16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveDefault {
    /// The index of the param in the body.
    pub param: u32,
    /// The default, over the body's params: it reads only params before `param`.
    pub expression: ExpressionId,
}

/// What a `Reach` names: the body's own node or carrier of role `Reached` or `Resolved` (`node`, `carrier`),
/// and the child's node or carrier it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReachedItem {
    /// A reached analog node.
    Node {
        /// The index of the reached node in this body.
        node: u32,
        /// The index of the node in the child's body.
        child_node: u32,
    },
    /// A reached discrete carrier.
    Carrier {
        /// The index of the reached carrier in this body.
        carrier: u32,
        /// The index of the carrier in the child's body.
        child_carrier: u32,
    },
}

/// `p.inflow()` (§6 rule 5): the flow entering the module at port `port` (a node index) is
/// measured by the zero-potential branch `branch` (an index into `branches`) between the port's
/// inside node and the port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inflow {
    /// The index of the port node in the body.
    pub port: u32,
    /// The index of the measuring branch in the body.
    pub branch: u32,
}

/// A named local slot and its value type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Local {
    /// The local's name.
    pub name: String,
    /// The local's value type.
    pub value_type: ValueType,
    /// Whether the body assigns the local (§1.5.12), whatever its `let` wrote: only an assignable
    /// local is the target of a `Statement::Assign`. A function parameter and a loop variable are never
    /// assignable, and a generated `let` keeps `mut` exactly for a local that is.
    #[serde(default)]
    pub mutable: bool,
}

/// An authored placement inside a body (the tree the device author wrote).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Child {
    /// The placement's name in its parent body.
    pub name: String,
    /// The body instantiated by the placement.
    pub body: BodyId,
    /// Bindings for the child body's node slots, in their order.
    pub nodes: Vec<Terminal>,
    /// Constant parameter assignments, keyed by child parameter index.
    pub params: Vec<(u32, TypeConstant)>,
    /// The placement's source origin.
    pub origin: IrOrigin,
}

/// The value a placement gives one param of its child, as the authored tree shows it
/// (`Child(...) { r: r_top }`). `Child::params` keeps the constant entries; an entry that reads
/// the parent's params lives beside the child (`Body::child_params`), and the flat instance
/// table holds the constant it elaborates to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChildValue {
    /// A constant assigned to the child's parameter.
    Const(TypeConstant),
    /// An expression over the parent body's params: literals, params, operators, casts, math
    /// functions and calls. It reads no node, carrier, local or environment.
    Expression(ExpressionId),
}

/// The foreign device an `extern` module names (§8.5.7 to §8.5.11): the interface it speaks, the library its `#[link]`
/// resolves to, and the model of that library it binds. The library is a path: the IR never opens it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalBody {
    /// The interface the foreign device speaks.
    pub abi: ExternalAbi,
    /// The library file, resolved against the directory of the declaring source (§8.5.9).
    pub library: PathBuf,
    /// The model of the library the module binds, `#[link(.., model = "m")]`; `None` when the link names none.
    pub model: Option<String>,
    /// Where the `extern` module was declared.
    pub origin: IrOrigin,
}

/// The interface of an external body's foreign device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExternalAbi {
    /// `extern "cosim"`: a device of the Piperine device ABI with discrete ports only (§8.5.11).
    Cosim,
}

impl ExternalAbi {
    /// The ABI string the source writes for this interface.
    pub fn text(self) -> &'static str {
        match self {
            ExternalAbi::Cosim => "cosim",
        }
    }
}
