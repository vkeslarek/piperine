//! `IrBuilder`: the only writer of an [`Ir`]. Ids are handed out in call order, which makes
//! equal call sequences give equal IRs.

use std::collections::{BTreeMap, BTreeSet};

mod error;
pub(crate) mod fault_free;

pub use error::BuildError;

use crate::real::IrReal;
use crate::dependencies::DependenciesMemo;
use crate::differentiate::GivenFunctions;
use crate::differentiate::{BodyPartials, Differentiation, LaneKey};
use crate::model::reading::memo::Memo;
use crate::ids::{AggregateId, WideId, BodyId, ExpressionId, FunctionId, InstanceId, NatureId, IrNetId, NodeId, StatementId, IrTypeId};
use crate::model::{ExternalBody, ObservableIndex, UnlistedObservable, UnlistedPlacement, ParamOrigin, AggregateData, WideData, CarrierWindow, ElementNames, EmptyArray, NodeAlias, NodeArray,
    BodyData, BodyNode, Branch, Carrier, Child, ChildValue, TypeConstant, HistorySite, HistorySiteId, HistorySites, Drive, Event, NoiseSource, Observable, SessionParameter, TraceSite, PartialDerivative, WholeDerivative, Expression, ExpressionData, FunctionData, GenericInstance, Hoisted, InstanceData, Inflow, Ir, Merge, Reach, FrozenParam, LiveDefault, InstanceRead,
    Local, IrNatureData, NetData, NodeData, NodeRef, IrOrigin, BodyParam, IrQuantity, DigitalReaction, ReprForm, IrResolution, AnalogSite, Statement, Stream, Terminal, TypeData, TypeNames, ValueType,
};

/// The parts of a body, in the order a handle lists them.
#[derive(Debug, Clone, PartialEq)]
pub struct BodySpec {
    /// The body's IR name.
    pub name: String,
    /// The source location of the body.
    pub origin: IrOrigin,
    /// The body's parameters, in order.
    pub params: Vec<BodyParam>,
    /// The body's node slots.
    pub nodes: Vec<BodyNode>,
    /// The body's analog branches.
    pub branches: Vec<Branch>,
    /// The body's analog limit sites.
    pub limits: Vec<AnalogSite>,
    /// The body's analog stimulus sites.
    pub stimuli: Vec<AnalogSite>,
    /// The locals available to the body's statements.
    pub locals: Vec<Local>,
    /// The analog statements, if the body has an analog block.
    pub analog: Option<Vec<StatementId>>,
    /// The child placements in the body.
    pub children: Vec<Child>,
}

/// The parts used to add a function to the IR.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildFunctionSpec {
    /// The function's IR name.
    pub name: String,
    /// The source location of the function.
    pub origin: IrOrigin,
    /// The function parameters, in argument order.
    pub params: Vec<Local>,
    /// The type returned by the function body.
    pub return_type: ValueType,
    /// The function's local slots, including its parameters.
    pub locals: Vec<Local>,
    /// The expression evaluated as the function body.
    pub body: ExpressionId,
}

/// The parts used to add an analog node to the design.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeSpec {
    /// The node's hierarchical path.
    pub path: String,
    /// The nature governing the node's quantities.
    pub nature: NatureId,
    /// The instance that declares the node.
    pub declared_by: InstanceId,
    /// The optional initial potential of the node.
    pub initial_value: Option<IrReal>,
    /// The source location of the node.
    pub origin: IrOrigin,
}

/// A discrete net of the design, the twin of `NodeSpec`.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildNetSpec {
    /// The net's hierarchical path.
    pub path: String,
    /// The type of the value held by the net.
    pub value_type: ValueType,
    /// The instance that declares the net.
    pub declared_by: InstanceId,
    /// The optional initial value of the net.
    pub initial_value: Option<TypeConstant>,
    /// The source location of the net.
    pub origin: IrOrigin,
}

/// An instance, added after its parent (pre-order); the builder links it into the parent's
/// children.
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceSpec {
    /// The instance's hierarchical path.
    pub path: String,
    /// The instance's name within its parent.
    pub name: String,
    /// The body instantiated at this placement.
    pub body: BodyId,
    /// The enclosing instance, or none for the top instance.
    pub parent: Option<InstanceId>,
    /// The design node bound to each body node slot.
    pub nodes: Vec<NodeRef>,
    /// The parameter values in body order.
    pub params: Vec<TypeConstant>,
    /// The source location of the placement.
    pub origin: IrOrigin,
}

/// The nodes merged into others so far: a merged node and the node (or ground) it became.
/// Merging is a union of two classes of nodes; the class's one survivor is the root `resolve`
/// returns.
#[derive(Debug, Default)]
struct NodeUnion {
    merged_into: BTreeMap<NodeId, NodeRef>,
}

impl NodeUnion {
    /// The survivor of `node`'s class: `node` itself while nothing merged it away.
    fn resolve(&self, node: NodeRef) -> NodeRef {
        let mut at = node;
        while let NodeRef::Node(id) = at {
            match self.merged_into.get(&id) {
                Some(next) => at = *next,
                None => break,
            }
        }
        at
    }

    /// Makes `kept` and `merged` one node. `kept`'s survivor stays unless it is the node
    /// `merged` stands for, and ground always survives a node (a node merged into ground is
    /// gone).
    fn join(&mut self, kept: NodeRef, merged: NodeId) {
        let (kept, merged) = (self.resolve(kept), self.resolve(NodeRef::Node(merged)));
        match (kept, merged) {
            (kept, merged) if kept == merged => {}
            (NodeRef::Node(a), NodeRef::Node(b)) => {
                self.merged_into.insert(b, NodeRef::Node(a));
            }
            (NodeRef::Node(a), NodeRef::Ground) => {
                self.merged_into.insert(a, NodeRef::Ground);
            }
            (NodeRef::Ground, NodeRef::Node(b)) => {
                self.merged_into.insert(b, NodeRef::Ground);
            }
            (NodeRef::Ground, NodeRef::Ground) => {}
        }
    }
}

/// Accumulates IR arenas and bindings before producing a finished design.
#[derive(Debug, Default)]
pub struct IrBuilder {
    natures: Vec<IrNatureData>,
    bodies: Vec<BodyData>,
    functions: Vec<FunctionData>,
    expressions: Vec<ExpressionData>,
    statements: Vec<Statement>,
    instances: Vec<InstanceData>,
    nodes: Vec<NodeData>,
    nets: Vec<NetData>,
    /// The paths of the merged nodes, set when `finish` applies the merges.
    aliases: Vec<NodeAlias>,
    /// The source structs and enums, by `IrTypeId`.
    types: Vec<TypeData>,
    /// The composite constants, by `AggregateId`.
    aggregates: Vec<AggregateData>,
    /// The constants of integer types wider than 64 bits, by `WideId`.
    wides: Vec<WideData>,
    texts: Vec<String>,
    /// The merges `merge_nodes` asked for, applied by `finish`.
    union: NodeUnion,
    /// The tangent function of each function the differentiation made or is making, one for each set of functions the function is known
    /// to be given.
    tangents: BTreeMap<(FunctionId, GivenFunctions), FunctionId>,
    /// The function of the written partials of each function and pattern of its arguments.
    lane_functions: BTreeMap<LaneKey, FunctionId>,
    /// The function that gives the zero tangent of each enum that holds a value of itself.
    zero_tangents: BTreeMap<IrTypeId, FunctionId>,
    /// Where each name stands among the named `let`s of each body that lists one.
    observable_indexes: BTreeMap<BodyId, ObservableIndex>,
}

impl IrBuilder {
    /// Returns an empty builder with no IR items or bindings.
    pub fn new() -> Self {
        IrBuilder::default()
    }

    /// Adds a source struct or enum to the type arena; `ValueType::Struct`/`Enum` name it by the id.
    pub fn type_data(&mut self, data: TypeData) -> IrTypeId {
        self.types.push(data);
        IrTypeId((self.types.len() - 1) as u32)
    }

    /// The struct or enum `id` names, as added; `None` for an id this builder never handed out.
    pub(crate) fn type_entry(&self, id: IrTypeId) -> Option<&TypeData> {
        self.types.get(id.index())
    }

    /// The composite constant `id` names, as added.
    pub fn aggregate_at(&self, id: AggregateId) -> &AggregateData {
        &self.aggregates[id.index()]
    }

    /// Adds a composite constant; `Constant::Aggregate` names it by the id.
    pub fn aggregate(&mut self, data: AggregateData) -> AggregateId {
        self.aggregates.push(data);
        AggregateId((self.aggregates.len() - 1) as u32)
    }

    /// Adds a constant of an integer type wider than 64 bits; `Constant::Wide` and `Expression::Wide` name it by the id.
    pub fn wide(&mut self, data: WideData) -> WideId {
        self.wides.push(data);
        WideId((self.wides.len() - 1) as u32)
    }

    /// The index of `text` in the design's text table, adding it when it is not there: the value a `str` chosen at
    /// run time holds (`ValueType::Text`). Index 0 is the empty text, which the first call adds.
    pub fn text(&mut self, text: &str) -> u32 {
        if self.texts.is_empty() {
            self.texts.push(String::new());
        }
        let at = match self.texts.iter().position(|held| held == text) {
            Some(at) => at,
            None => {
                self.texts.push(text.to_string());
                self.texts.len() - 1
            }
        };
        at as u32
    }

    /// Adds a nature with its potential and optional flow quantity and returns its id.
    pub fn nature(&mut self, name: &str, potential: IrQuantity, flow: Option<IrQuantity>) -> NatureId {
        self.natures.push(IrNatureData { name: name.to_string(), potential, flow });
        NatureId(self.natures.len() as u32 - 1)
    }

    /// Whether the nature `nature` is conservative: it has a flow.
    pub fn nature_has_flow(&self, nature: NatureId) -> bool {
        self.natures.get(nature.0 as usize).is_some_and(|data| data.flow.is_some())
    }

    /// The `ABSTOL` of the potential of `nature`; `None` for a nature that is not here.
    pub fn potential_tolerance(&self, nature: NatureId) -> Option<IrReal> {
        self.natures.get(nature.0 as usize).map(|data| data.potential.abstol)
    }

    /// The nature already added under `name`, if any.
    /// Kept for the IR builders of the test support, which look a nature up by name.
    pub fn find_nature(&self, name: &str) -> Option<NatureId> {
        let at = self.natures.iter().position(|n| n.name == name)?;
        Some(NatureId(at as u32))
    }

    /// Adds a body from its initial parts and returns its id.
    pub fn body(&mut self, spec: BodySpec) -> BodyId {
        self.bodies.push(BodyData {
            name: spec.name,
            origin: spec.origin,
            params: spec.params,
            nodes: spec.nodes,
            branches: spec.branches,
            limits: spec.limits,
            stimuli: spec.stimuli,
            locals: spec.locals,
            analog: spec.analog,
            children: spec.children,
            instance: None,
            carriers: Vec::new(),
            node_arrays: Vec::new(),
            empty_arrays: Vec::new(),
            element_names: Vec::new(),
            kept_initial_values: BTreeSet::new(),
            child_windows: Vec::new(),
            drives: Vec::new(),
            drive_locals: Vec::new(),
            events: Vec::new(),
            reactions: Vec::new(),
            streams: Vec::new(),
            history_sites: HistorySites::default(),
            noise_sources: Vec::new(),
            session_parameters: Vec::new(),
            traces: Vec::new(),
            partial_derivatives: Vec::new(),
            partials: None,
            whole_derivatives: Vec::new(),
            observables: Vec::new(),
            observation: Vec::new(),
            unlisted_observables: Vec::new(),
            hoisted: Vec::new(),
            merges: Vec::new(),
            reaches: Vec::new(),
            frozen_params: Vec::new(),
            initial_params: Vec::new(),
            live_defaults: Vec::new(),
            instance_reads: Vec::new(),
            inflows: Vec::new(),
            child_params: Vec::new(),
            child_carriers: Vec::new(),
            external: None,
            dependencies: DependenciesMemo::default(),
        });
        BodyId(self.bodies.len() as u32 - 1)
    }

    /// The body `id` added before; an id this builder never handed out is a [`BuildError`].
    fn body_data(&mut self, id: BodyId) -> Result<&mut BodyData, BuildError> {
        let count = self.bodies.len();
        self.bodies.get_mut(id.index()).ok_or(BuildError::BodyOutOfRange { body: id, count })
    }

    /// Adds a carrier to `body`, after the ones added before: returns its index, the identity
    /// `Expression::Carrier` and `Drive` read it by.
    pub fn carrier(&mut self, body: BodyId, carrier: Carrier) -> Result<u32, BuildError> {
        let carriers = &mut self.body_data(body)?.carriers;
        carriers.push(carrier);
        Ok(carriers.len() as u32 - 1)
    }

    /// Adds a definition to `body`, in source order: returns its index.
    pub fn drive(&mut self, body: BodyId, drive: Drive) -> Result<u32, BuildError> {
        let drives = &mut self.body_data(body)?.drives;
        drives.push(drive);
        Ok(drives.len() as u32 - 1)
    }

    /// Gives the drives of `body` a table of locals of their own, in place of the body's.
    pub fn drive_locals(&mut self, body: BodyId, locals: Vec<Local>) -> Result<(), BuildError> {
        self.body_data(body)?.drive_locals = locals;
        Ok(())
    }

    /// Adds an event to `body` and returns its index for reactions to reference.
    pub fn event(&mut self, body: BodyId, event: Event) -> Result<u32, BuildError> {
        let events = &mut self.body_data(body)?.events;
        events.push(event);
        Ok(events.len() as u32 - 1)
    }

    /// Adds a reaction to `body`, in source order: returns its index.
    pub fn reaction(&mut self, body: BodyId, reaction: DigitalReaction) -> Result<u32, BuildError> {
        let reactions = &mut self.body_data(body)?.reactions;
        reactions.push(reaction);
        Ok(reactions.len() as u32 - 1)
    }

    /// Sets the value `value` of param `param` of child `child` (an index into the body's
    /// children), beside the child (contract D4: `Child` itself is built literally and gains no
    /// field). A param set twice keeps both entries; `Ir::check` names that.
    pub fn child_param(&mut self, body: BodyId, child: u32, param: u32, value: ChildValue) -> Result<(), BuildError> {
        let lists = &mut self.body_data(body)?.child_params;
        if lists.len() <= child as usize {
            lists.resize(child as usize + 1, Vec::new());
        }
        lists[child as usize].push((param, value));
        Ok(())
    }

    /// Adds `read` to the instance reads of `body`, once: the param index an expression reads it by.
    pub fn instance_read(&mut self, body: BodyId, read: InstanceRead) -> Result<u32, BuildError> {
        let reads = &mut self.body_data(body)?.instance_reads;
        let place = reads.iter().position(|held| *held == read).unwrap_or_else(|| {
            reads.push(read);
            reads.len() - 1
        });
        Ok(InstanceRead::FIRST + place as u32)
    }

    /// Names `count` consecutive nodes of `body` as one array of nodes (`signal bl: [Electrical; 4]`): returns its
    /// index. The nodes themselves are `BodyNode`s named `name[0]` and on, added with the body.
    pub fn node_array(&mut self, body: BodyId, array: NodeArray) -> Result<u32, BuildError> {
        let arrays = &mut self.body_data(body)?.node_arrays;
        arrays.push(array);
        Ok(arrays.len() as u32 - 1)
    }

    /// Records the array `array` of `body` declared with no element: no carrier and no node stand for it.
    pub fn empty_array(&mut self, body: BodyId, array: EmptyArray) -> Result<(), BuildError> {
        self.body_data(body)?.empty_arrays.push(array);
        Ok(())
    }

    /// Records how the elements of an array of carriers of `body` are named, when its element `k` is not `name[k]`.
    pub fn element_names(&mut self, body: BodyId, names: ElementNames) -> Result<(), BuildError> {
        self.body_data(body)?.element_names.push(names);
        Ok(())
    }

    /// Keeps the partials written of the `analog` block of `body`; an id this builder never handed out keeps none.
    pub(crate) fn keep_partials(&mut self, body: BodyId, partials: BodyPartials) {
        if let Ok(data) = self.body_data(body) {
            data.partials = Some(partials);
        }
    }

    /// The parts of body `body` added before, for the pass that writes its partials.
    pub(crate) fn body_parts(&self, body: BodyId) -> Option<&BodyData> {
        self.bodies.get(body.index())
    }

    /// The design `ir` with the partials of every `analog` block written (`Differentiation::of_partials`), for what prints
    /// devices: elaboration writes none, so a check pays nothing for them. The table only appends to the arenas, so every
    /// id of `ir` names what it named. A block that has its partials keeps them.
    pub fn with_partials(ir: Ir) -> Ir {
        let top = ir.top;
        let mut builder = IrBuilder {
            natures: ir.natures,
            bodies: ir.bodies,
            functions: ir.functions,
            expressions: ir.expressions,
            statements: ir.statements,
            instances: ir.instances,
            nodes: ir.nodes,
            nets: ir.nets,
            aliases: ir.aliases,
            types: ir.types,
            aggregates: ir.aggregates,
            wides: ir.wides,
            texts: ir.texts,
            ..IrBuilder::default()
        };
        for index in 0..builder.bodies.len() {
            if builder.bodies[index].partials.is_none() {
                Differentiation::of_partials(&mut builder, BodyId(index as u32));
            }
        }
        builder.finish(top)
    }

    /// Records that the initial value of carrier `carrier` of `body` holds whoever drives it (`Body::keeps_initial_value`).
    pub fn keep_initial_value(&mut self, body: BodyId, carrier: u32) -> Result<(), BuildError> {
        self.body_data(body)?.kept_initial_values.insert(carrier);
        Ok(())
    }

    /// Records the part of an array of carriers each carrier port of child `child` of `body` is given, parallel to
    /// `bind_child_carriers`: `None` for a port bound whole or to a scalar carrier. Replaces what was set before.
    pub fn bind_child_windows(&mut self, body: BodyId, child: u32, windows: Vec<Option<CarrierWindow>>) -> Result<(), BuildError> {
        let lists = &mut self.body_data(body)?.child_windows;
        if lists.len() <= child as usize {
            lists.resize(child as usize + 1, Vec::new());
        }
        lists[child as usize] = windows;
        Ok(())
    }

    /// Records what child `child` of `body` (an index into its children) binds at each carrier
    /// port of its body, in the port order: the parent's carrier, or `None` for an open port. The
    /// authored tree shows what a placement connects, carriers as well as nodes (`Child` itself
    /// gains no field, contract D4). Replaces what was set before.
    pub fn bind_child_carriers(&mut self, body: BodyId, child: u32, carriers: Vec<Option<u32>>) -> Result<(), BuildError> {
        let lists = &mut self.body_data(body)?.child_carriers;
        if lists.len() <= child as usize {
            lists.resize(child as usize + 1, Vec::new());
        }
        lists[child as usize] = carriers;
        Ok(())
    }

    /// Replaces the node slots of child number `child` of `body`: the terminals it connects, then one
    /// slot per node of the child's own that is no port. A child's own nodes are known once its body
    /// is built, which is after its parent's. An absent child index leaves the body unchanged.
    pub fn set_child_nodes(&mut self, body: BodyId, child: u32, nodes: Vec<Terminal>) -> Result<(), BuildError> {
        if let Some(slot) = self.body_data(body)?.children.get_mut(child as usize) {
            slot.nodes = nodes;
        }
        Ok(())
    }

    /// Adds a history site to `body`: returns its identity, which `Expression::History` reads it by.
    pub fn history(&mut self, body: BodyId, site: HistorySite) -> Result<HistorySiteId, BuildError> {
        Ok(self.body_data(body)?.history_sites.add(site))
    }

    /// Adds a noise source to `body`: returns its index, the identity `Expression::Noise` reads it by.
    pub fn noise_source(&mut self, body: BodyId, source: NoiseSource) -> Result<u32, BuildError> {
        let sources = &mut self.body_data(body)?.noise_sources;
        sources.push(source);
        Ok(sources.len() as u32 - 1)
    }

    /// Adds a session parameter to `body`: returns its index, the identity `Expression::SessionParameter`
    /// reads it by.
    pub fn session_parameter(&mut self, body: BodyId, parameter: SessionParameter) -> Result<u32, BuildError> {
        let parameters = &mut self.body_data(body)?.session_parameters;
        parameters.push(parameter);
        Ok(parameters.len() as u32 - 1)
    }

    /// Records an instance of a module with a result that `body` places, whose items joined it: returns its index.
    pub fn hoisted(&mut self, body: BodyId, hoisted: Hoisted) -> Result<u32, BuildError> {
        let list = &mut self.body_data(body)?.hoisted;
        list.push(hoisted);
        Ok(list.len() as u32 - 1)
    }

    /// Records that `body` dropped a fixed zero-potential branch as a node merge: returns its
    /// index. Placement then calls `merge_nodes` for each instance of the body.
    pub fn merge(&mut self, body: BodyId, merge: Merge) -> Result<u32, BuildError> {
        let list = &mut self.body_data(body)?.merges;
        list.push(merge);
        Ok(list.len() as u32 - 1)
    }

    /// Records that `body` reads a `pub` node or carrier of one of its children (`inst.name`):
    /// returns its index.
    pub fn reach(&mut self, body: BodyId, reach: Reach) -> Result<u32, BuildError> {
        let list = &mut self.body_data(body)?.reaches;
        list.push(reach);
        Ok(list.len() as u32 - 1)
    }

    /// Records that a read of `body` took the value of a child's param at elaboration.
    pub fn frozen_param(&mut self, body: BodyId, frozen: FrozenParam) -> Result<(), BuildError> {
        self.body_data(body)?.frozen_params.push(frozen);
        Ok(())
    }

    /// Records that an initial value of `body` took the value of its param `param` at elaboration.
    pub fn initial_param(&mut self, body: BodyId, param: String) -> Result<(), BuildError> {
        self.body_data(body)?.initial_params.push(param);
        Ok(())
    }

    /// Records that `body` recomputes the default of one of its params (§8.1.16), after the ones recorded before: the caller
    /// adds them in the order of their params.
    pub fn live_default(&mut self, body: BodyId, default: LiveDefault) -> Result<(), BuildError> {
        self.body_data(body)?.live_defaults.push(default);
        Ok(())
    }

    /// Records the ammeter of a `p.inflow()` of `body`: returns its index.
    pub fn inflow(&mut self, body: BodyId, inflow: Inflow) -> Result<u32, BuildError> {
        let list = &mut self.body_data(body)?.inflows;
        list.push(inflow);
        Ok(list.len() as u32 - 1)
    }

    /// Lists the named `let` `observable` of `body` for the host (§21 rule 5). A name listed again in its scope takes
    /// the new expression, the last binding; an `analog` `let` named as a param, a port, a signal, an array or a body `let`
    /// of the module is not listed (D-14). Returns whether the name is listed.
    pub fn observable(&mut self, body: BodyId, observable: Observable) -> Result<bool, BuildError> {
        let count = self.bodies.len();
        let data = self.bodies.get_mut(body.index()).ok_or(BuildError::BodyOutOfRange { body, count })?;
        let index = self.observable_indexes.entry(body).or_default();
        index.reserve(data);
        Ok(index.list(&mut data.observables, observable))
    }

    /// Gives `body` the statements its observables read, run after its `analog` block at an accepted solution (`Body::observation`).
    pub fn observation(&mut self, body: BodyId, statements: Vec<StatementId>) -> Result<(), BuildError> {
        self.body_data(body)?.observation = statements;
        Ok(())
    }

    /// How many listed named `let`s the listings of [`observable`](Self::observable) read, over every body: the work they did.
    pub fn observable_entries_read(&self) -> usize {
        self.observable_indexes.values().map(ObservableIndex::entries_read).sum()
    }

    /// Records that the named `let` `name` of `body` is not listed as an operating-point variable, because its value makes `placement`.
    pub fn unlisted_observable(&mut self, body: BodyId, name: String, placement: UnlistedPlacement, origin: IrOrigin) -> Result<(), BuildError> {
        self.body_data(body)?.unlisted_observables.push(UnlistedObservable { name, placement, origin });
        Ok(())
    }

    /// Records a `ddx` of `body`: returns its index.
    pub fn partial_derivative(&mut self, body: BodyId, partial: PartialDerivative) -> Result<u32, BuildError> {
        let list = &mut self.body_data(body)?.partial_derivatives;
        list.push(partial);
        Ok(list.len() as u32 - 1)
    }

    /// Records a `ddt` of `body` that is a whole addend of a contribution: returns its index.
    pub fn whole_derivative(&mut self, body: BodyId, whole: WholeDerivative) -> Result<u32, BuildError> {
        let list = &mut self.body_data(body)?.whole_derivatives;
        list.push(whole);
        Ok(list.len() as u32 - 1)
    }

    /// Adds a trace site to `body`: returns its index, the identity `Statement::Trace` names it by.
    pub fn trace(&mut self, body: BodyId, trace: TraceSite) -> Result<u32, BuildError> {
        let traces = &mut self.body_data(body)?.traces;
        traces.push(trace);
        Ok(traces.len() as u32 - 1)
    }

    /// Adds a record stream to `body`: returns its index, the identity `Statement::Emit` names it by.
    pub fn stream(&mut self, body: BodyId, stream: Stream) -> Result<u32, BuildError> {
        let streams = &mut self.body_data(body)?.streams;
        streams.push(stream);
        Ok(streams.len() as u32 - 1)
    }

    /// Adds a function from its initial parts and returns its id.
    pub fn function(&mut self, spec: BuildFunctionSpec) -> FunctionId {
        self.functions.push(FunctionData {
            name: spec.name,
            origin: spec.origin,
            params: spec.params,
            return_type: spec.return_type,
            locals: spec.locals,
            body: spec.body,
            instance: None,
            tangent_of: None,
        });
        FunctionId(self.functions.len() as u32 - 1)
    }

    /// `value_type` as the source writes it, a struct or an enum by its name.
    pub fn written(&self, value_type: &ValueType) -> String {
        TypeNames::of(&self.types).written(value_type)
    }

    /// How many structs and enums the type arena holds: the id the next one takes.
    pub fn type_count(&self) -> usize {
        self.types.len()
    }

    /// How many functions the builder holds: the id the next one takes, a tangent function's included.
    pub fn function_count(&self) -> usize {
        self.functions.len()
    }

    /// Records that `body` lowers `instance` of a generic module; the body's name must be the instance's, then
    /// its key params' suffix (`Ir::check`). Set after `body` so that a module as written needs no extra field in its
    /// `BodySpec`.
    pub fn mark_body_instance(&mut self, body: BodyId, instance: GenericInstance) -> Result<(), BuildError> {
        self.body_data(body)?.instance = Some(instance);
        Ok(())
    }

    /// Records that `body` stands for the foreign device `external` (`extern "cosim" module`): set after `body`, so a body
    /// lowered from MSL needs no extra field in its `BodySpec`. `Ir::check` holds the body to ports and listed params.
    pub fn external(&mut self, body: BodyId, external: ExternalBody) -> Result<(), BuildError> {
        self.body_data(body)?.external = Some(external);
        Ok(())
    }

    /// Records that `function` is `instance` of a generic item; the function's name must
    /// be the instance's (`Ir::check`). Set after `function` so that a function as written needs
    /// no extra field in its `BuildFunctionSpec`.
    pub fn mark_instance(&mut self, function: FunctionId, instance: GenericInstance) {
        self.functions[function.index()].instance = Some(instance);
    }

    /// Every constant a pin of the design starts from: the defaults of the params of the bodies, the values the placements, the
    /// operators and the instances give them, and the initial values of the carriers and the nets. The elaborator writes the
    /// constants of a type whose `Repr` the author wrote in place, as the levels `encode` gives.
    pub fn pin_constants(&mut self) -> Vec<&mut TypeConstant> {
        let mut found: Vec<&mut TypeConstant> = Vec::new();
        for body in &mut self.bodies {
            found.extend(body.params.iter_mut().filter_map(|param| param.default.as_mut()));
            found.extend(body.children.iter_mut().flat_map(|child| &mut child.params).map(|(_, value)| value));
            found.extend(body.child_params.iter_mut().flatten().filter_map(|(_, value)| match value {
                ChildValue::Const(value) => Some(value),
                ChildValue::Expression(_) => None,
            }));
            found.extend(body.hoisted.iter_mut().flat_map(|operator| &mut operator.params).filter_map(|param| param.value.as_mut()));
            found.extend(body.carriers.iter_mut().filter_map(|carrier| carrier.initial_value.as_mut()));
        }
        found.extend(self.instances.iter_mut().flat_map(|instance| &mut instance.params));
        found.extend(self.nets.iter_mut().filter_map(|net| net.initial_value.as_mut()));
        found
    }

    /// Sets how `value_type` crosses the device ABI. Set after the type and its `encode` and `decode`
    /// functions exist: a hand-written `Repr` names functions that mention the type.
    pub fn set_repr(&mut self, value_type: IrTypeId, repr: ReprForm) {
        self.types[value_type.index()].repr = repr;
    }

    /// Drops each derive of an instance of a generic struct or enum that does not hold at the instance's arguments, until every
    /// one holds: a derive of a generic item states the trait where its parts have it (H.8 rule 6), so `Option<f64>`, an
    /// instance of `#[derive(Eq, ..)] enum Option<T>`, has no `Eq`; and `Option<P>` has no `Repr` when `P` has none. Called
    /// once every arena entry exists.
    pub fn settle_instance_derives(&mut self) {
        while let Some((index, which)) = crate::model::check::traits::TraitReach::new(&self.types).failing_instance_derive() {
            which.clear(&mut self.types[index].derives);
        }
        while let Some(index) = crate::model::check::traits::TraitReach::new(&self.types).failing_instance_repr() {
            self.types[index].derives.repr = false;
        }
    }

    /// The function already added under `name`, if any.
    /// Kept for the IR builders of the test support, which look a function up by name.
    pub fn find_function(&self, name: &str) -> Option<FunctionId> {
        let at = self.functions.iter().position(|f| f.name == name)?;
        Some(FunctionId(at as u32))
    }

    /// Adds a typed expression with its source location and returns its id.
    pub fn expression(&mut self, kind: Expression, value_type: ValueType, origin: IrOrigin) -> ExpressionId {
        self.expressions.push(ExpressionData { kind, value_type, origin });
        ExpressionId(self.expressions.len() as u32 - 1)
    }

    /// Gives expression `id`, added before, the form `kind`, its type and origin kept: a value standing where the code that
    /// computes it is not yet known (the elaborator patches a placeholder this way). `false` for an id this builder never
    /// handed out, with nothing changed.
    pub fn replace_expression(&mut self, id: ExpressionId, kind: Expression) -> bool {
        match self.expressions.get_mut(id.index()) {
            Some(data) => {
                data.kind = kind;
                true
            }
            None => false,
        }
    }

    /// Gives expression `id`, added before, the type `value_type`: a value the tangent pass gave one part more. `false` for an id this
    /// builder never handed out.
    pub(crate) fn retype_expression(&mut self, id: ExpressionId, value_type: ValueType) -> bool {
        match self.expressions.get_mut(id.index()) {
            Some(data) => {
                data.value_type = value_type;
                true
            }
            None => false,
        }
    }

    /// The form of expression `id` added before, for a pass that classifies what it just built
    /// (the elaborator reads the conditions of a contribution this way); `None` for an id this
    /// builder never handed out.
    pub fn expression_kind(&self, id: ExpressionId) -> Option<&Expression> {
        self.expressions.get(id.index()).map(|e| &e.kind)
    }

    /// The data of expression `id` added before; `None` for an id this builder never handed out.
    pub(crate) fn expression_data(&self, id: ExpressionId) -> Option<&ExpressionData> {
        self.expressions.get(id.index())
    }

    /// How many expressions the builder holds: the id the next one takes. A pass that builds
    /// expressions outside the elaborator's own `emit` reads this to find what it adds.
    pub fn expression_count(&self) -> usize {
        self.expressions.len()
    }

    /// How many statements were added so far.
    pub fn statement_count(&self) -> usize {
        self.statements.len()
    }

    /// The type of expression `id` added before; `None` for an id this builder never handed out.
    pub fn expression_type(&self, id: ExpressionId) -> Option<&ValueType> {
        self.expressions.get(id.index()).map(|e| &e.value_type)
    }

    /// The origin of expression `id` added before; `None` for an id this builder never handed out.
    pub fn expression_origin(&self, id: ExpressionId) -> Option<&IrOrigin> {
        self.expressions.get(id.index()).map(|e| &e.origin)
    }

    /// The statement `id` added before, for a pass that walks what it just built (the elaborator reads what a drive
    /// reads this way); `None` for an id this builder never handed out.
    pub fn statement_kind(&self, id: StatementId) -> Option<&Statement> {
        self.statements.get(id.index())
    }

    /// The function `id` added before; `None` for an id this builder never handed out.
    pub(crate) fn function_data(&self, id: FunctionId) -> Option<&FunctionData> {
        self.functions.get(id.index())
    }

    /// The body of the function `id` added before; `None` for an id this builder never handed out.
    pub fn function_code(&self, id: FunctionId) -> Option<ExpressionId> {
        self.function_data(id).map(|function| function.body)
    }

    /// The tangent function of `function` the differentiation made or is making (`None` when none is made), for calls that are not known
    /// to give it a function.
    pub fn tangent_function(&self, function: FunctionId) -> Option<FunctionId> {
        self.tangent_function_given(&(function, GivenFunctions::new()))
    }

    /// The tangent function made for the calls that give the function of `call` the functions beside it.
    pub(crate) fn tangent_function_given(&self, call: &(FunctionId, GivenFunctions)) -> Option<FunctionId> {
        self.tangents.get(call).copied()
    }

    /// The name of the next tangent function of `function`, which is named `name`: each set of given functions has one of its own, and the
    /// name of a function is the function's alone.
    pub(crate) fn tangent_name(&self, function: FunctionId, name: &str) -> String {
        match self.tangents.keys().filter(|(made, _)| *made == function).count() {
            0 => format!("{name}$tangent"),
            made => format!("{name}$tangent${made}"),
        }
    }

    /// Begins the tangent function of the function of `call`, for the functions beside it, before its body is written, so
    /// that a call of it inside its own body (a recursive function, or two that call each other) has a function to target:
    /// it is `spec` with a placeholder body, which [`IrBuilder::define_tangent`] replaces. Returns its id.
    pub(crate) fn begin_tangent(&mut self, call: (FunctionId, GivenFunctions), spec: BuildFunctionSpec) -> FunctionId {
        let reserved = self.function(spec);
        self.functions[reserved.index()].tangent_of = Some(call.0);
        self.tangents.insert(call, reserved);
        reserved
    }

    /// The function of the written partials made for `key`.
    pub(crate) fn lane_function(&self, key: &LaneKey) -> Option<FunctionId> {
        self.lane_functions.get(key).copied()
    }

    /// The name of the next function of the written partials of `function`, which is named `name`.
    pub(crate) fn lane_name(&self, function: FunctionId, name: &str) -> String {
        format!("{name}$partials{}", self.lane_functions.keys().filter(|(made, _)| *made == function).count())
    }

    /// Reserves the function of the written partials of `key`, before its body is written: `spec` with a placeholder
    /// body, which [`IrBuilder::define_tangent`] replaces.
    pub(crate) fn begin_lane_function(&mut self, key: LaneKey, spec: BuildFunctionSpec) -> FunctionId {
        let reserved = self.function(spec);
        self.lane_functions.insert(key, reserved);
        reserved
    }

    /// The function that gives the zero tangent of the enum `value` (`None` when none is made).
    pub(crate) fn zero_tangent(&self, value: IrTypeId) -> Option<FunctionId> {
        self.zero_tangents.get(&value).copied()
    }

    /// Whether `function` gives the zero tangent of an enum: every `f64` in what it returns is 0, whatever it is given.
    pub(crate) fn gives_a_zero_tangent(&self, function: FunctionId) -> bool {
        self.zero_tangents.values().any(|zero| *zero == function)
    }

    /// Begins the zero-tangent function of the enum `value` before its body is written, so that the body calls it on the
    /// value of itself it holds: `spec` with a placeholder body, which [`IrBuilder::define_tangent`] replaces.
    pub(crate) fn begin_zero_tangent(&mut self, value: IrTypeId, spec: BuildFunctionSpec) -> FunctionId {
        let reserved = self.function(spec);
        self.zero_tangents.insert(value, reserved);
        reserved
    }

    /// Gives the reserved tangent function `tangent` its locals and its body.
    pub(crate) fn define_tangent(&mut self, tangent: FunctionId, locals: Vec<Local>, body: ExpressionId) {
        let data = &mut self.functions[tangent.index()];
        data.locals = locals;
        data.body = body;
    }

    /// Drops the tangent function of `call` whose making failed: the reservation is forgotten, and the design is
    /// not built from a differentiation that failed.
    pub(crate) fn abandon_tangent(&mut self, call: &(FunctionId, GivenFunctions)) {
        self.tangents.remove(call);
    }

    /// Adds a statement to the IR and returns its id.
    pub fn statement(&mut self, statement: Statement) -> StatementId {
        self.statements.push(statement);
        StatementId(self.statements.len() as u32 - 1)
    }

    /// Adds a design node from its specification and returns its id.
    pub fn node(&mut self, spec: NodeSpec) -> NodeId {
        self.nodes.push(NodeData {
            path: spec.path,
            nature: spec.nature,
            declared_by: spec.declared_by,
            initial_value: spec.initial_value,
            origin: spec.origin,
        });
        NodeId(self.nodes.len() as u32 - 1)
    }

    /// The id the next `instance` call returns, for nodes that name their declaring instance
    /// before it is added.
    pub fn next_instance_id(&self) -> InstanceId {
        InstanceId(self.instances.len() as u32)
    }

    /// Adds an instance and returns its id, linking it to its parent when the parent exists.
    pub fn instance(&mut self, spec: InstanceSpec) -> InstanceId {
        let id = InstanceId(self.instances.len() as u32);
        if let Some(parent) = spec.parent {
            if let Some(data) = self.instances.get_mut(parent.index()) {
                data.children.push(id);
            }
        }
        self.instances.push(InstanceData {
            path: spec.path,
            name: spec.name,
            body: spec.body,
            parent: spec.parent,
            children: Vec::new(),
            nodes: spec.nodes,
            params: spec.params,
            origin: spec.origin,
            nets: Vec::new(),
            param_origins: Vec::new(),
            live_defaults: Vec::new(),
            alias: None,
        });
        id
    }

    /// Records where each param of `instance` placed through an alias came from, one per param in its body's order
    /// (`InstanceData::param_origins`). An id this builder never handed out is a [`BuildError`].
    pub fn set_param_origins(&mut self, instance: InstanceId, origins: Vec<ParamOrigin>) -> Result<(), BuildError> {
        let data = self.instance_data(instance)?;
        data.param_origins = origins;
        Ok(())
    }

    /// Records the params of `instance` that hold their default, by index and ascending (`InstanceData::live_defaults`). An id
    /// this builder never handed out is a [`BuildError`].
    pub fn set_live_defaults(&mut self, instance: InstanceId, params: Vec<u32>) -> Result<(), BuildError> {
        let data = self.instance_data(instance)?;
        data.live_defaults = params;
        Ok(())
    }

    /// Records the path of the alias `instance` was written through (`InstanceData::alias`). An id this builder never handed out
    /// is a [`BuildError`].
    pub fn set_alias(&mut self, instance: InstanceId, alias: String) -> Result<(), BuildError> {
        let data = self.instance_data(instance)?;
        data.alias = Some(alias);
        Ok(())
    }

    /// Adds a discrete net from its specification and returns its id.
    pub fn net(&mut self, spec: BuildNetSpec) -> IrNetId {
        self.nets.push(NetData { path: spec.path, value_type: spec.value_type, declared_by: spec.declared_by, initial_value: spec.initial_value, origin: spec.origin, resolution: None });
        IrNetId(self.nets.len() as u32 - 1)
    }

    /// Records that `net` is a resolved net made of `resolution`. An id this builder never handed out is a [`BuildError`].
    pub fn resolve_net(&mut self, net: IrNetId, resolution: IrResolution) -> Result<(), BuildError> {
        let count = self.nets.len();
        let data = self.nets.get_mut(net.index()).ok_or(BuildError::NetOutOfRange { net, count })?;
        data.resolution = Some(resolution);
        Ok(())
    }

    /// Binds the carriers of `instance`'s body, in their order, to `nets`. An id this builder
    /// never handed out is a [`BuildError`].
    pub fn bind_nets(&mut self, instance: InstanceId, nets: Vec<IrNetId>) -> Result<(), BuildError> {
        let data = self.instance_data(instance)?;
        data.nets = nets;
        Ok(())
    }

    /// Makes `merged` the same node as `kept`, in every instance (a fixed zero-potential branch
    /// between them: `Body::merges`). `kept` may be ground, and then `merged` is gone. Nothing
    /// changes until `finish`, which rewrites every instance's node refs and compacts the node
    /// arena, so ids handed out before stay valid while the builder is in use.
    pub fn merge_nodes(&mut self, kept: NodeRef, merged: NodeId) {
        self.union.join(kept, merged);
    }

    /// Binds slot `slot` (a node of role `Reached`) of `instance` to `node`, once the child it
    /// reaches into has been placed and has its own nodes. An id or a slot this builder never
    /// handed out is a [`BuildError`].
    pub fn bind_reached_node(&mut self, instance: InstanceId, slot: u32, node: NodeRef) -> Result<(), BuildError> {
        let data = self.instance_data(instance)?;
        let count = data.nodes.len();
        let bound = data.nodes.get_mut(slot as usize).ok_or_else(|| BuildError::NodeSlotOutOfRange { instance: data.path.clone(), slot, count })?;
        *bound = node;
        Ok(())
    }

    /// Binds carrier `carrier` (of role `Reached`) of `instance` to `net`, once the child it reads
    /// is placed. The instance's nets are bound first (`bind_nets`), with any net at this slot; it
    /// is replaced here. An id or a slot this builder never handed out is a [`BuildError`].
    pub fn bind_reached_net(&mut self, instance: InstanceId, carrier: u32, net: IrNetId) -> Result<(), BuildError> {
        let data = self.instance_data(instance)?;
        let count = data.nets.len();
        let bound = data.nets.get_mut(carrier as usize).ok_or_else(|| BuildError::CarrierSlotOutOfRange { instance: data.path.clone(), carrier, count })?;
        *bound = net;
        Ok(())
    }

    /// The instance `id` added before, or the error naming an id this builder never handed out.
    fn instance_data(&mut self, id: InstanceId) -> Result<&mut InstanceData, BuildError> {
        let count = self.instances.len();
        self.instances.get_mut(id.index()).ok_or(BuildError::InstanceOutOfRange { instance: id, count })
    }

    /// Applies the node merges: drops every merged node from the arena, renumbers the survivors
    /// in order and rewrites every instance's refs through the union.
    fn apply_merges(&mut self) {
        if self.union.merged_into.is_empty() {
            return;
        }
        let mut renumbered: Vec<Option<NodeId>> = Vec::with_capacity(self.nodes.len());
        let mut kept: Vec<NodeData> = Vec::new();
        let mut merged_away: Vec<(String, NodeId)> = Vec::new();
        for (at, node) in std::mem::take(&mut self.nodes).into_iter().enumerate() {
            if self.union.merged_into.contains_key(&NodeId(at as u32)) {
                merged_away.push((node.path.clone(), NodeId(at as u32)));
                renumbered.push(None);
            } else {
                renumbered.push(Some(NodeId(kept.len() as u32)));
                kept.push(node);
            }
        }
        self.nodes = kept;
        self.aliases = merged_away
            .into_iter()
            .map(|(path, node)| NodeAlias {
                path,
                node: match self.union.resolve(NodeRef::Node(node)) {
                    NodeRef::Node(id) => renumbered.get(id.index()).copied().flatten().map_or(NodeRef::Ground, NodeRef::Node),
                    NodeRef::Ground => NodeRef::Ground,
                },
            })
            .collect();
        for instance in &mut self.instances {
            for slot in &mut instance.nodes {
                *slot = match self.union.resolve(*slot) {
                    NodeRef::Node(id) => renumbered.get(id.index()).copied().flatten().map_or(NodeRef::Ground, NodeRef::Node),
                    NodeRef::Ground => NodeRef::Ground,
                };
            }
        }
    }

    /// Releases the capacity the arenas grew past their length while the design was built: an arena grows by doubling
    /// as it is written and is read, never written, once the builder finishes, so the spare capacity would be held for
    /// the whole run (about a quarter of the bytes of a large design).
    fn release_spare_capacity(&mut self) {
        self.natures.shrink_to_fit();
        self.bodies.iter_mut().for_each(BodyData::release_spare_capacity);
        self.bodies.shrink_to_fit();
        self.functions.shrink_to_fit();
        self.expressions.shrink_to_fit();
        self.statements.shrink_to_fit();
        self.instances.iter_mut().for_each(InstanceData::release_spare_capacity);
        self.instances.shrink_to_fit();
        self.nodes.iter_mut().for_each(NodeData::release_spare_capacity);
        self.nodes.shrink_to_fit();
        self.nets.iter_mut().for_each(NetData::release_spare_capacity);
        self.nets.shrink_to_fit();
        self.aliases.iter_mut().for_each(NodeAlias::release_spare_capacity);
        self.aliases.shrink_to_fit();
    }

    /// Consumes the builder: the `Ir` has no writer left.
    pub fn finish(mut self, top: InstanceId) -> Ir {
        self.apply_merges();
        self.release_spare_capacity();
        Ir {
            natures: self.natures,
            bodies: self.bodies,
            functions: self.functions,
            expressions: self.expressions,
            statements: self.statements,
            instances: self.instances,
            nodes: self.nodes,
            top,
            nets: self.nets,
            aliases: self.aliases,
            types: self.types,
            aggregates: self.aggregates,
            wides: self.wides,
            texts: self.texts,
            carrier_uses: Memo::default(),
            paths: Memo::default(),
            broken: Memo::default(),
            written: Memo::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-body design in a builder, and the origin its parts share.
    struct SampleBuilder;

    impl SampleBuilder {
        /// The origin every node of these tests is written at.
        fn origin() -> IrOrigin {
            IrOrigin { file: "build.rs".into(), line: 1, column: 1 }
        }

        /// A builder holding one body, one instance of it (with one node slot and no nets) and one net.
        fn builder() -> (IrBuilder, InstanceId, IrNetId) {
            let mut builder = IrBuilder::new();
            let body = builder.body(BodySpec {
                name: "Top".into(),
                origin: SampleBuilder::origin(),
                params: vec![],
                nodes: vec![],
                branches: vec![],
                limits: vec![],
                stimuli: vec![],
                locals: vec![],
                analog: None,
                children: vec![],
            });
            let instance = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![NodeRef::Ground], params: vec![], origin: SampleBuilder::origin() });
            let net = builder.net(BuildNetSpec { path: "Top.n".into(), value_type: ValueType::F64, declared_by: instance, initial_value: None, origin: SampleBuilder::origin() });
            (builder, instance, net)
        }
    }

    #[test]
    fn a_builder_call_with_an_id_it_never_handed_out_names_the_id_and_the_count() {
        let (mut builder, instance, net) = SampleBuilder::builder();
        let resolution = IrResolution { resolver: instance, driven: ValueType::F64, drives: vec![], holders: vec![], others: vec![] };
        let stale_net = IrNetId(7);
        let stale_instance = InstanceId(9);

        let net_error = builder.resolve_net(stale_net, resolution).unwrap_err();
        let instance_error = builder.bind_nets(stale_instance, vec![net]).unwrap_err();
        let node_error = builder.bind_reached_node(instance, 3, NodeRef::Ground).unwrap_err();
        let carrier_error = builder.bind_reached_net(instance, 2, net).unwrap_err();

        assert_eq!(net_error, BuildError::NetOutOfRange { net: stale_net, count: 1 });
        assert_eq!(net_error.to_string(), "net id 7 out of range (1 nets)");
        assert_eq!(instance_error, BuildError::InstanceOutOfRange { instance: stale_instance, count: 1 });
        assert_eq!(instance_error.to_string(), "instance id 9 out of range (1 instances)");
        assert_eq!(node_error.to_string(), "instance Top: node slot 3 out of range (1 nodes)");
        assert_eq!(carrier_error.to_string(), "instance Top: carrier 2 out of range (0 nets bound)");
    }
}
