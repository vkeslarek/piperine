//! The storage types of the IR: the arenas of [`Ir`], the data they hold, and the
//! analog and digital value and statement node set.
//!
//! The aggregates (`Ir` and the `*Data` structs) keep their fields crate-private and are read
//! through handles. The small leaf structs a builder caller assembles (`Param`, `BodyNode`,
//! `Child`, ...) have public fields: they are inputs to [`IrBuilder`](crate::IrBuilder).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::{BodyId, InstanceId, NatureId, IrNetId, NodeId};
use crate::real::IrReal;
use crate::model::reading::carrier_uses::CarrierUses;
use crate::model::reading::memo::Memo;
use crate::model::reading::path_index::PathIndex;

pub(crate) mod check;
pub(crate) mod print;
pub(crate) mod reading;
pub(crate) mod written_locals;
mod analog;
mod body;
mod digital;
mod function;
mod function_names;
mod history;
mod instance_path;
mod leaf_enums;
mod observables;
mod operators;
mod source_branches;
mod terminal_current;
mod tag_width;
mod observation_reach;
mod observed_mirrors;
mod types;
mod value;

pub use analog::{NoiseSource, PartialDerivative, SessionParameter, AnalogSite, TraceSite, WholeDerivative};
pub use body::{BodyData, BodyNode, Branch, BranchKind, Child, ChildValue, ExternalAbi, ExternalBody, FrozenParam, Inflow, LiveDefault, InstanceRead, Local, Merge, NodeRole, BodyParam, ParamProvenance, ParamStructure, Reach, ReachedItem, Terminal};
pub use digital::{Carrier, CarrierRole, CarrierWindow, CommitTarget, Drive, EmitField, ElementNames, EmptyArray, Event, EventSource, NodeArray, DigitalReaction, Stream, StreamField};
pub(crate) use observables::ObservableIndex;
pub use observation_reach::ObservableFaults;
pub use observables::{Observable, ObservableScope, UnlistedObservable, UnlistedPlacement};
pub use operators::{Hoisted, HoistedParam, OperatorHandle};
pub use terminal_current::{BranchShare, TerminalCurrent};
pub use history::{HistoryInterpolation, HistoryOperator, HistoryRole, HistorySite, HistorySiteId, HistorySites};
pub use function::{FunctionData, GenericInstance};
pub use function_names::FunctionName;
pub use instance_path::InstancePathComponent;
pub use tag_width::TagWidth;
pub use leaf_enums::{DispatchArm, LeafEnum};
pub(crate) use types::TypeNames;
pub use types::{AggregateData, TypeConstant, Derives, TypeFieldsForm, ReprForm, TypeData, ModelTypeKind, TypeReach, ValueType, TypeVariantData, WideData};
pub(crate) use value::{MethodOperands, MethodResult};
pub use value::{Addend, ExpressionRead, ValueAnalysisKind, BinaryOp, ValueEnvironment, Expression, ExpressionData, ValueExtrapolation, PresencePart, ValueMethod, Operator, Place, Projection, QuantityRole, Statement, TableControl, TableDegree, UnaryOp};

/// A source position, printed `file:line:column`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrOrigin {
    /// The source file containing the item, one text shared by every item of the file.
    pub file: Arc<str>,
    /// The line within the source file.
    pub line: u32,
    /// The column within the source line.
    pub column: u32,
}

/// An elaborated design: every arena, owned by one value. Written only by `IrBuilder`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ir {
    pub(crate) natures: Vec<IrNatureData>,
    pub(crate) bodies: Vec<BodyData>,
    pub(crate) functions: Vec<FunctionData>,
    pub(crate) expressions: Vec<ExpressionData>,
    pub(crate) statements: Vec<Statement>,
    pub(crate) instances: Vec<InstanceData>,
    pub(crate) nodes: Vec<NodeData>,
    pub(crate) top: InstanceId,
    /// The discrete nets, the twins of `nodes` for carriers; empty in an analog design.
    #[serde(default)]
    pub(crate) nets: Vec<NetData>,
    /// The authored paths of the nodes a merge removed, each with the node that stands for it now.
    #[serde(default)]
    pub(crate) aliases: Vec<NodeAlias>,
    /// The source structs and enums the values of the design are typed by: `ValueType::Struct` and
    /// `ValueType::Enum` name an entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) types: Vec<TypeData>,
    /// The composite constants: `TypeConstant::Aggregate` names an entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) aggregates: Vec<AggregateData>,
    /// The constants of integer types wider than 64 bits, named by constant and expression handles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) wides: Vec<WideData>,
    /// The texts a value of type `str` indexes (`ValueType::Text`): each once, the empty text first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) texts: Vec<String>,
    /// The memo of where each carrier is met by others (`Body::is_reached`, `Body::is_bound_by_child`): derived, so
    /// outside equality and serialization.
    #[serde(skip)]
    pub(crate) carrier_uses: Memo<CarrierUses>,
    /// The memo of where each path stands (`Ir::instance_at`, `Ir::node_at`, `Ir::net_at`): derived, as `carrier_uses`.
    #[serde(skip)]
    pub(crate) paths: Memo<PathIndex>,
    /// The memo of the broken invariants (`Ir::check`): derived, as `carrier_uses`.
    #[serde(skip)]
    pub(crate) broken: Memo<Vec<check::Broken>>,
    /// The memo of the locals each expression writes (`Ir::written_locals`): derived, as `carrier_uses`.
    #[serde(skip)]
    pub(crate) written: Memo<written_locals::WrittenLocals>,
}

/// The authored path of a node that a merge (a fixed zero-potential branch) removed from the arena,
/// and what it stands for after the merge: the surviving node, or ground. A name the author wrote
/// stays reachable (`Ir::node_at`, `Ir::is_ground_alias`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeAlias {
    pub(crate) path: String,
    pub(crate) node: NodeRef,
}

impl NodeAlias {
    /// Releases the spare capacity of the path once the design is built (a path written by `format!` holds more).
    pub(crate) fn release_spare_capacity(&mut self) {
        self.path.shrink_to_fit();
    }
}

/// A nature and the quantities associated with its nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrNatureData {
    pub(crate) name: String,
    pub(crate) potential: IrQuantity,
    pub(crate) flow: Option<IrQuantity>,
}

/// The potential or the flow quantity of a nature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrQuantity {
    /// The quantity's declared name.
    pub name: String,
    /// The access function for this quantity.
    pub access: String,
    /// The quantity's declared units.
    pub units: String,
    /// The absolute tolerance associated with the quantity.
    pub abstol: IrReal,
}

/// A placed body and its bindings in the elaborated instance tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceData {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) body: BodyId,
    pub(crate) parent: Option<InstanceId>,
    pub(crate) children: Vec<InstanceId>,
    pub(crate) nodes: Vec<NodeRef>,
    pub(crate) params: Vec<TypeConstant>,
    pub(crate) origin: IrOrigin,
    /// One net per carrier of the body, ports and signals, in the body's order; empty when the
    /// body has no carrier.
    #[serde(default)]
    pub(crate) nets: Vec<IrNetId>,
    /// Where each param's value came from, one per param in the body's order (§8.6.14, §21 rule 11). The elaborator records
    /// it for every instance; the printed and the serialized forms carry it only when an alias bound a param
    /// ([`ParamOrigin::is_shown`]), so the IR of a design with no alias is what it was. A derived record: the plan and the
    /// backends do not read it.
    #[serde(default, skip_serializing_if = "ParamOrigin::is_hidden")]
    pub(crate) param_origins: Vec<ParamOrigin>,
    /// The indices of the params of the instance that hold their default, ascending: nothing bound them at elaboration, and the
    /// body lists a `LiveDefault` of each (§8.1.16).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) live_defaults: Vec<u32>,
    /// The path of the alias the instance was written through (§8.6.6), the head as written; `None` for an instance placed by
    /// its module's name. A derived record, read by the host's list of aliases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) alias: Option<String>,
}

impl InstanceData {
    /// Releases the spare capacity of the instance's path, name and lists once the design is built.
    pub(crate) fn release_spare_capacity(&mut self) {
        self.path.shrink_to_fit();
        self.name.shrink_to_fit();
        self.children.shrink_to_fit();
        self.nodes.shrink_to_fit();
        self.params.shrink_to_fit();
        self.nets.shrink_to_fit();
        self.param_origins.shrink_to_fit();
        self.live_defaults.shrink_to_fit();
    }
}

/// Where the value of one param of an instance came from (§21 rule 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamOrigin {
    /// The param's default.
    Default,
    /// The block of the alias at this path, the alias of the chain nearest the placement that binds the param.
    Alias(String),
    /// The placement's own block.
    Placement,
}

impl ParamOrigin {
    /// Whether `origins` is shown in the printed and the serialized IR: when an alias bound a param of the instance.
    pub fn is_shown(origins: &[ParamOrigin]) -> bool {
        origins.iter().any(|origin| matches!(origin, ParamOrigin::Alias(_)))
    }

    /// The negation of [`ParamOrigin::is_shown`], the form serde's `skip_serializing_if` takes.
    fn is_hidden(origins: &Vec<ParamOrigin>) -> bool {
        !ParamOrigin::is_shown(origins)
    }
}

impl std::fmt::Display for ParamOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParamOrigin::Default => write!(f, "default"),
            ParamOrigin::Alias(path) => write!(f, "alias {path}"),
            ParamOrigin::Placement => write!(f, "placement"),
        }
    }
}

/// What an instance binds to one node of its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRef {
    /// A node in the design's node arena.
    Node(NodeId),
    /// The reference node at zero potential.
    Ground,
}

/// An analog node declared by an instance of the design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeData {
    pub(crate) path: String,
    pub(crate) nature: NatureId,
    pub(crate) declared_by: InstanceId,
    pub(crate) initial_value: Option<IrReal>,
    pub(crate) origin: IrOrigin,
}

impl NodeData {
    /// Releases the spare capacity of the path once the design is built (a path written by `format!` holds more).
    pub(crate) fn release_spare_capacity(&mut self) {
        self.path.shrink_to_fit();
    }
}

/// A discrete net of the design: the carriers bound to it hold one value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetData {
    pub(crate) path: String,
    pub(crate) value_type: ValueType,
    pub(crate) declared_by: InstanceId,
    pub(crate) initial_value: Option<TypeConstant>,
    pub(crate) origin: IrOrigin,
    /// What the net is made of when it is a resolved net: its drives and its resolver instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) resolution: Option<IrResolution>,
}

impl NetData {
    /// Releases the spare capacity of the path once the design is built (a path written by `format!` holds more).
    pub(crate) fn release_spare_capacity(&mut self) {
        self.path.shrink_to_fit();
    }
}

/// The holder of one drive of a resolved net: a carrier of an instance. An instance whose two resolved carriers sit on one
/// net holds two drives, one per carrier (§5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    /// The instance whose body writes the carrier.
    pub instance: InstanceId,
    /// The carrier's index in the instance's body.
    pub carrier: u32,
}

/// What a resolved net is made of below the POM: one drive net per drive, the resolver instance that combines them and
/// the nets each holder reads `others()` through. The value net is the net that holds this record; its type is
/// the nature's `V`, each drive net's is `driven`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrResolution {
    /// The generated resolver instance (`<net path>$resolve`).
    pub resolver: InstanceId,
    /// The driven type `X` every drive of the net holds (§5.2.15).
    pub driven: ValueType,
    /// One drive net per drive, in instance-path order, the host's first (§4 rule 2).
    pub drives: Vec<IrNetId>,
    /// The carrier holding each drive, index for index with `drives` (`None`: the host).
    pub holders: Vec<Option<Holder>>,
    /// The others net of each holder that reads `others()`, by drive index.
    pub others: Vec<(u32, IrNetId)>,
}
