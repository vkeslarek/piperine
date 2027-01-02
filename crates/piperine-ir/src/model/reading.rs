//! Reading: `Copy` handles that pair a borrow of the [`Ir`] with an id.

pub(crate) mod carrier_uses;
pub(crate) mod parameter_reads;
pub(crate) mod dependencies;
pub(crate) mod fault_reach;
pub(crate) mod net_windows;
pub(crate) mod memo;
pub(crate) mod path_index;
mod reached_functions;
mod variant_reads;
mod source_branches;
mod terminal_current;

pub use crate::build::fault_free::FaultFree;

use crate::differentiate::BodyPartials;
use std::collections::HashSet;

use crate::real::IrReal;
use crate::ids::{BodyId, ExpressionId, FunctionId, InstanceId, NatureId, IrNetId, NodeId, StatementId, IrTypeId, AggregateId, WideId};
use crate::model::{ParamOrigin, TypeVariantData, UnlistedObservable, 
    CarrierWindow, ElementNames, EmptyArray, NodeArray,
    BodyData, BodyNode, Branch, ExternalBody, Carrier, CarrierRole, Child, ChildValue, TypeConstant, HistorySites, Drive, NoiseSource, Observable, SessionParameter, TraceSite, PartialDerivative, WholeDerivative, EmitField, Event, Expression, FunctionData, GenericInstance, Hoisted, InstanceData, FrozenParam, Inflow, InstanceRead, Ir, LiveDefault, Local, Merge, Reach,
    IrNatureData, TypeNames, NetData, NodeData, NodeRef, NodeRole, IrOrigin, BodyParam, IrQuantity, DigitalReaction, IrResolution, AnalogSite, Statement, Stream, ReprForm, TypeData, ModelTypeKind, ValueType, AggregateData, WideData,
};
use crate::model::reading::carrier_uses::CarrierUses;
use crate::model::reading::path_index::PathIndex;
use crate::contributions::{IrContribution, Contributions};
use crate::statements::Statements;

impl Ir {
    /// How many passes over the bodies built the design's table of carrier uses (`Body::is_reached`,
    /// `Body::is_bound_by_child`, `Body::is_element_driven`): 0 before the first question, 1 after any number of them.
    pub fn carrier_use_passes(&self) -> u64 {
        self.carrier_uses.passes()
    }

    /// A source struct or enum of the type arena.
    pub fn type_data(&self, id: IrTypeId) -> &TypeData {
        &self.types[id.index()]
    }

    /// A composite constant.
    pub fn aggregate(&self, id: AggregateId) -> &AggregateData {
        &self.aggregates[id.index()]
    }

    /// A constant of an integer type wider than 64 bits.
    pub fn wide(&self, id: WideId) -> &WideData {
        &self.wides[id.index()]
    }

    /// The texts a value of type `str` indexes, the empty text first (`ValueType::Text`).
    pub fn texts(&self) -> &[String] {
        &self.texts
    }

    /// The text a value of type `str` holding `index` stands for; `None` for an index past the table. Index 0 is the
    /// empty text in a design that wrote none.
    pub fn text(&self, index: u32) -> Option<&str> {
        self.texts.get(index as usize).map(String::as_str).or((index == 0).then_some(""))
    }

    /// Whether the enum `id` has no `Repr`, neither derived nor written by hand: it is never on a net, and in a record
    /// its variants' fields do not overlap (ABI §1.7).
    pub fn lays_variants_apart(&self, id: IrTypeId) -> bool {
        let data = self.type_data(id);
        matches!(data.kind, ModelTypeKind::Enum { .. }) && !data.derives.repr && data.repr.is_derived()
    }

    /// Whether a value of `value_type` holds a `str` chosen at run time, directly or through a part.
    pub fn holds_text(&self, value_type: &ValueType) -> bool {
        let mut pending = vec![value_type];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(at) = pending.pop() {
            match at {
                ValueType::Text => return true,
                ValueType::Tuple(parts) => pending.extend(parts),
                ValueType::Array(element, _) => pending.push(element),
                ValueType::Struct(id) | ValueType::Enum(id) if seen.insert(id.index()) => match self.types.get(id.index()).map(|data| &data.kind) {
                    Some(ModelTypeKind::Struct { fields, .. }) => pending.extend(fields.iter().map(|(_, field)| field)),
                    Some(ModelTypeKind::Enum { variants, .. }) => pending.extend(variants.iter().flat_map(|variant| variant.fields.iter().map(|(_, field)| field))),
                    None => {}
                },
                _ => {}
            }
        }
        false
    }

    /// The constants of integer types wider than 64 bits, in id order.
    pub fn wides(&self) -> &[WideData] {
        &self.wides
    }

    /// The composite constants, in id order.
    pub fn aggregates(&self) -> &[AggregateData] {
        &self.aggregates
    }

    /// The levels of the `Repr` the author of the struct or enum `value_type` wrote by hand (§2 rule 2); `None` for every other
    /// type, a derived layout included.
    pub fn hand_written_levels(&self, value_type: &ValueType) -> Option<u32> {
        let (ValueType::Struct(id) | ValueType::Enum(id)) = value_type else { return None };
        match self.types.get(id.index())?.repr {
            ReprForm::HandWritten { width, .. } => Some(width),
            ReprForm::Derived => None,
        }
    }

    /// The value type a pin carries: an enum with a handwritten representation of at most 64 bits
    /// uses that width; otherwise a fieldless enum with a tag of 1 to 64 levels uses its tag.
    /// All remaining types remain unchanged.
    pub fn carried(&self, value_type: &ValueType) -> ValueType {
        match value_type {
            // an enum whose `Repr` the author wrote is its levels word (GN-05)
            ValueType::Enum(id) if matches!(self.types[id.index()].repr, ReprForm::HandWritten { width, .. } if width <= 64) => match self.types[id.index()].repr {
                ReprForm::HandWritten { width, .. } => ValueType::UnsignedInteger(width),
                ReprForm::Derived => value_type.clone(),
            },
            ValueType::Enum(id) => match &self.types[id.index()].kind {
                ModelTypeKind::Enum { tag_levels, variants } if (1..=64).contains(tag_levels) && variants.iter().all(|v| v.fields.is_empty()) => ValueType::UnsignedInteger(*tag_levels),
                _ => value_type.clone(),
            },
            other => other.clone(),
        }
    }

    /// `value_type` as the source writes it (`TypeNames::written`).
    pub fn written(&self, value_type: &ValueType) -> String {
        TypeNames::of(&self.types).written(value_type)
    }

    /// Whether a value of `value_type` is a whole of parts a param or a pin holds as bytes: a tuple, an array, a struct, an `Option`
    /// or an enum some variant of which has fields. A unit enum is its tag and is not one, unless its tag has more than 64
    /// levels: no scalar leaf holds it, so it is held as bytes too.
    pub fn is_composite_value(&self, value_type: &ValueType) -> bool {
        match value_type {
            ValueType::Enum(id) => matches!(&self.types[id.index()].kind, ModelTypeKind::Enum { tag_levels, variants } if *tag_levels > 64 || variants.iter().any(|variant| !variant.fields.is_empty())),
            other => other.is_composite(),
        }
    }

    /// The tag a pin carries for a constant of the enum type `value_type`: the pattern of its discriminant (§1.3.7).
    pub fn tag_pattern(&self, value_type: &ValueType, value: TypeConstant) -> Option<i128> {
        let (ValueType::Enum(id), TypeConstant::Aggregate(aggregate)) = (value_type, value) else { return None };
        let variant = self.aggregates.get(aggregate.index())?.variant?;
        match &self.types.get(id.index())?.kind {
            ModelTypeKind::Enum { tag_levels, variants } => variants.get(variant as usize).map(|v| TypeVariantData::pattern_of(v.discriminant, *tag_levels) as i128),
            ModelTypeKind::Struct { .. } => None,
        }
    }

    /// The type arena, in id order.
    pub fn types(&self) -> &[TypeData] {
        &self.types
    }

    /// The kind of an expression. An id out of range panics; `Ir::check` is the gate that makes
    /// that unreachable.
    pub fn expression(&self, id: ExpressionId) -> &Expression {
        &self.expressions[id.index()].kind
    }

    /// The value type assigned to an expression.
    pub fn expression_type(&self, id: ExpressionId) -> &ValueType {
        &self.expressions[id.index()].value_type
    }

    /// The source origin associated with an expression.
    pub fn expression_origin(&self, id: ExpressionId) -> &IrOrigin {
        &self.expressions[id.index()].origin
    }

    /// Every expression of the design, in the order they were added.
    pub fn expressions(&self) -> impl Iterator<Item = &Expression> {
        self.expressions.iter().map(|data| &data.kind)
    }

    /// The type of every expression, in id order.
    pub fn expression_types(&self) -> impl Iterator<Item = &ValueType> {
        self.expressions.iter().map(|data| &data.value_type)
    }

    /// The statement stored at this id.
    pub fn statement(&self, id: StatementId) -> &Statement {
        &self.statements[id.index()]
    }

    /// A handle to the body identified in this design.
    pub fn body(&self, id: BodyId) -> Body<'_> {
        Body { ir: self, id }
    }

    /// Every body, in the order they were added.
    pub fn bodies(&self) -> impl Iterator<Item = Body<'_>> {
        (0..self.bodies.len() as u32).map(|i| Body { ir: self, id: BodyId(i) })
    }

    /// A handle to the function identified in this design.
    pub fn function(&self, id: FunctionId) -> FunctionHandle<'_> {
        FunctionHandle { ir: self, id }
    }

    /// Every function, in the order they were added.
    pub fn functions(&self) -> impl Iterator<Item = FunctionHandle<'_>> {
        (0..self.functions.len() as u32).map(|i| FunctionHandle { ir: self, id: FunctionId(i) })
    }

    /// The instance the design is rooted at.
    pub fn top(&self) -> InstanceHandle<'_> {
        InstanceHandle { ir: self, id: self.top }
    }

    /// A handle to the placed instance identified in this design.
    pub fn instance(&self, id: InstanceId) -> InstanceHandle<'_> {
        InstanceHandle { ir: self, id }
    }

    /// Every instance, in pre-order of the hierarchy.
    pub fn instances(&self) -> impl Iterator<Item = InstanceHandle<'_>> {
        (0..self.instances.len() as u32).map(|i| InstanceHandle { ir: self, id: InstanceId(i) })
    }

    /// A handle to the design node identified by this id.
    pub fn node(&self, id: NodeId) -> Node<'_> {
        Node { ir: self, id }
    }

    /// Every node of the design, in the order they were added.
    pub fn nodes(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.nodes.len() as u32).map(|i| Node { ir: self, id: NodeId(i) })
    }

    /// The instance with this path, or nothing.
    pub fn instance_at(&self, path: &str) -> Option<InstanceHandle<'_>> {
        let at = *self.paths.of(|| PathIndex::of(self)).instances.get(path)?;
        Some(InstanceHandle { ir: self, id: InstanceId(at) })
    }

    /// Decodes one record the solver delivered: `pin` is its path (`<instance path>.<stream>`,
    /// ABI §4.2) and `reaction`/`statement` the site the record carries. Gives the instance
    /// whose body made it (the placer of an operator, `Stream::operator`) and the stream and text fields of its `emit`; `None` when no instance has
    /// that path, the statement is no emit, or the emit writes another stream. The one decoder a
    /// host needs: it reads nothing but the record, so it holds whatever order the records of
    /// one microstep arrive in.
    pub fn record_at(&self, pin: &str, reaction: u32, statement: u32) -> Option<(InstanceHandle<'_>, RecordSite<'_>)> {
        pin.rmatch_indices('.').find_map(|(dot, _)| {
            let instance = self.instance_at(&pin[..dot])?;
            let site = instance.body().record_site(reaction, statement)?;
            (site.stream == &pin[dot + 1..]).then_some((instance, site))
        })
    }

    /// The node with this path, or nothing. The path of a node a merge removed (a fixed
    /// zero-potential branch joined it to another) is the surviving node it stands for now.
    pub fn node_at(&self, path: &str) -> Option<Node<'_>> {
        let named = self.paths.of(|| PathIndex::of(self)).nodes.get(path).map(|at| Node { ir: self, id: NodeId(*at) });
        named.or_else(|| match self.alias_at(path)? {
            NodeRef::Node(id) => Some(Node { ir: self, id }),
            NodeRef::Ground => None,
        })
    }

    /// Whether `path` names a node that a merge joined to ground: it has no node of its own, and its
    /// potential is zero.
    pub fn is_ground_alias(&self, path: &str) -> bool {
        self.alias_at(path) == Some(NodeRef::Ground)
    }

    /// What the merged-away node `path` stands for now.
    fn alias_at(&self, path: &str) -> Option<NodeRef> {
        self.paths.of(|| PathIndex::of(self)).aliases.get(path).map(|at| self.aliases[*at].node)
    }

    /// A handle to the discrete net identified in this design.
    pub fn net(&self, id: IrNetId) -> NetHandle<'_> {
        NetHandle { ir: self, id }
    }

    /// Every discrete net of the design, in the order they were added.
    pub fn nets(&self) -> impl Iterator<Item = NetHandle<'_>> {
        (0..self.nets.len() as u32).map(|i| NetHandle { ir: self, id: IrNetId(i) })
    }

    /// The net with this path, or nothing.
    pub fn net_at(&self, path: &str) -> Option<NetHandle<'_>> {
        let at = *self.paths.of(|| PathIndex::of(self)).nets.get(path)?;
        Some(NetHandle { ir: self, id: IrNetId(at) })
    }

    /// A handle to the nature identified in this design.
    pub fn nature(&self, id: NatureId) -> NatureHandle<'_> {
        NatureHandle { ir: self, id }
    }

    /// Every nature, in the order they were added.
    pub fn natures(&self) -> impl Iterator<Item = NatureHandle<'_>> {
        (0..self.natures.len() as u32).map(|i| NatureHandle { ir: self, id: NatureId(i) })
    }
}

/// One module variant.
#[derive(Debug, Clone, Copy)]
pub struct Body<'a> {
    /// The design that owns the body.
    ir: &'a Ir,
    /// The body's index in the design.
    id: BodyId,
}

impl<'a> Body<'a> {
    /// The body data held in the design arena.
    fn data(&self) -> &'a BodyData {
        &self.ir.bodies[self.id.index()]
    }

    /// The body's identifier in the design.
    pub fn id(&self) -> BodyId {
        self.id
    }

    /// The design that owns this body.
    pub fn ir(&self) -> &'a Ir {
        self.ir
    }

    /// The name of this module variant.
    pub fn name(&self) -> &'a str {
        &self.data().name
    }

    /// The source origin of this module variant.
    pub fn origin(&self) -> &'a IrOrigin {
        &self.data().origin
    }

    /// The instance of a generic module this body lowers, `None` for a module as written.
    pub fn instance(&self) -> Option<&'a GenericInstance> {
        self.data().instance.as_ref()
    }

    /// The foreign device this body stands for (`extern "cosim" module`), `None` for a body lowered from MSL.
    pub fn external(&self) -> Option<&'a ExternalBody> {
        self.data().external.as_ref()
    }

    /// The parameters declared by this body.
    pub fn params(&self) -> &'a [BodyParam] {
        &self.data().params
    }

    /// The `where` text of param `param` (its index in `params`), as the printer writes it;
    /// `None` for a param with no `where`.
    pub fn param_check_text(&self, param: usize) -> Option<String> {
        self.ir.param_check_text(self.data(), param)
    }

    /// Ports first, then signals.
    pub fn nodes(&self) -> &'a [BodyNode] {
        &self.data().nodes
    }

    /// The branches declared by this body.
    pub fn branches(&self) -> &'a [Branch] {
        &self.data().branches
    }

    /// The branches the `analog` blocks of the body's own module write, each with its index. A branch of an operator placed in the
    /// body is that instance's (§8.3), and one that measures an `inflow()` is no branch of the source (§6 rule 5).
    pub fn own_branches(&self) -> Vec<(usize, &'a Branch)> {
        let placed = self.hoisted().iter().flat_map(|operator| operator.branches.iter().chain(&operator.inflows));
        let others: HashSet<u32> = placed.copied().chain(self.inflows().iter().map(|inflow| inflow.branch)).collect();
        self.branches().iter().enumerate().filter(|(index, _)| !others.contains(&(*index as u32))).collect()
    }

    /// The body's analog limit sites, in index order.
    pub fn limits(&self) -> &'a [AnalogSite] {
        &self.data().limits
    }

    /// The body's analog stimulus sites, in index order.
    pub fn stimuli(&self) -> &'a [AnalogSite] {
        &self.data().stimuli
    }

    /// The local values declared by this body.
    pub fn locals(&self) -> &'a [Local] {
        &self.data().locals
    }

    /// The statements of the `analog` block; `None` when the body has none.
    pub fn analog(&self) -> Option<&'a [StatementId]> {
        self.data().analog.as_deref()
    }

    /// The statements run after the `analog` block, at an accepted solution only, for the observables of the body; empty when
    /// none needs one.
    pub fn observation(&self) -> &'a [StatementId] {
        &self.data().observation
    }

    /// Every contribution of the `analog` block, nested ones included, each with the conditions
    /// that enclose it, in source order. Empty for a body with no `analog` block.
    pub fn contributions(&self) -> Vec<IrContribution<'a>> {
        Contributions::new(self.ir).of(self.analog().unwrap_or_default())
    }

    /// The instances of modules with a result this body places, whose items joined it (`operators.rs`), in the order it placed them.
    pub fn hoisted(&self) -> &'a [Hoisted] {
        &self.data().hoisted
    }

    /// The branches dropped as a node merge: each is one node in every instance.
    pub fn merges(&self) -> &'a [Merge] {
        &self.data().merges
    }

    /// The `pub` nodes and carriers of children this body reads (`inst.name`).
    pub fn reaches(&self) -> &'a [Reach] {
        &self.data().reaches
    }

    /// The params of children whose value a read of this body took at elaboration.
    pub fn frozen_params(&self) -> &'a [FrozenParam] {
        &self.data().frozen_params
    }

    /// The params of placed instances that child params and live defaults read (`InstanceRead`).
    pub fn instance_reads(&self) -> &'a [InstanceRead] {
        &self.data().instance_reads
    }

    /// The name and the type of what the param index `index` reads in a child param or a live default: a param of the body, or
    /// `instance.param` of one of its instance reads.
    pub fn derived_param(&self, index: u32) -> Option<(String, ValueType)> {
        match InstanceRead::place(index) {
            None => self.data().params.get(index as usize).map(|param| (param.name.clone(), param.value_type.clone())),
            Some(place) => self.data().instance_reads.get(place).map(|read| (format!("{}.{}", read.instance, read.name), read.value_type.clone())),
        }
    }

    /// The names of the params an initial value of this body reads and that are not structural.
    pub fn initial_params(&self) -> &'a [String] {
        &self.data().initial_params
    }

    /// The defaults the body recomputes, in the order of their params (§8.1.16).
    pub fn live_defaults(&self) -> &'a [LiveDefault] {
        &self.data().live_defaults
    }

    /// The default of param `param` the body recomputes; `None` for a param with no default or one folded at elaboration.
    pub fn live_default(&self, param: u32) -> Option<&'a LiveDefault> {
        self.data().live_defaults.iter().find(|default| default.param == param)
    }

    /// The `p.inflow()` ammeters, one per port.
    pub fn inflows(&self) -> &'a [Inflow] {
        &self.data().inflows
    }

    /// The history sites: each `ddt` that is no whole addend, `delay`, `convolve` and `last_accepted` (`Expression::History`).
    pub fn history_sites(&self) -> &'a HistorySites {
        &self.data().history_sites
    }

    /// The noise sources, by index (`Expression::Noise`).
    pub fn noise_sources(&self) -> &'a [NoiseSource] {
        &self.data().noise_sources
    }

    /// The session parameters the body reads, by index (`Expression::SessionParameter`).
    pub fn session_parameters(&self) -> &'a [SessionParameter] {
        &self.data().session_parameters
    }

    /// The named `let`s of the body the host reads by path, one per name (§21 rule 5).
    pub fn observables(&self) -> &'a [Observable] {
        &self.data().observables
    }

    /// The named `let`s of the body whose value places a primitive and so is not listed (`Observable`): a host that names one is refused by name.
    pub fn unlisted_observables(&self) -> &'a [UnlistedObservable] {
        &self.data().unlisted_observables
    }

    /// The `ddx` calls the elaborator differentiated, by index.
    pub fn partial_derivatives(&self) -> &'a [PartialDerivative] {
        &self.data().partial_derivatives
    }

    /// The partials written of the `analog` block, `None` where none are kept.
    pub fn partials(&self) -> Option<&'a BodyPartials> {
        self.data().partials.as_ref()
    }

    /// The `ddt`s that are whole addends of a contribution, by index.
    pub fn whole_derivatives(&self) -> &'a [WholeDerivative] {
        &self.data().whole_derivatives
    }

    /// The text fields of trace site `site`, as `(name, text)`, in source order: what the site's
    /// `emit` wrote that never crosses the ABI. Empty for a site the body does not have.
    pub fn trace_texts(&self, site: u32) -> Vec<(&'a str, &'a str)> {
        let ir = self.ir;
        let analog = self.data().analog.as_deref().unwrap_or(&[]);
        Statements::of(ir, analog)
            .into_iter()
            .find_map(|id| match ir.statement(id) {
                Statement::Trace { site: s, fields } if *s == site => Some(
                    fields
                        .iter()
                        .filter_map(|f| match f {
                            EmitField::Text { name, text } => Some((name.as_str(), text.as_str())),
                            EmitField::Value { .. } => None,
                        })
                        .collect(),
                ),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The trace sites, by index (`Statement::Trace`).
    pub fn traces(&self) -> &'a [TraceSite] {
        &self.data().traces
    }

    /// Whether one evaluation may write the record of a trace site more than once: a trace stands in a loop of the
    /// `analog` block.
    pub fn repeats_traces(&self) -> bool {
        !self.data().traces.is_empty() && Statements::repeat_a_trace(self.ir, self.data().analog.as_deref().unwrap_or(&[]))
    }

    /// The authored placements, in source order.
    pub fn children(&self) -> &'a [Child] {
        &self.data().children
    }

    /// The param values of child `child` (an index into `children`) that `Child::params` does
    /// not hold, in the order they were set: the expressions over this body's params (and the
    /// constants set beside them). Empty for a child with none, or out of range.
    pub fn child_params(&self, child: usize) -> &'a [(u32, ChildValue)] {
        self.data().child_params.get(child).map_or(&[], Vec::as_slice)
    }

    /// What child `child` (an index into `children`) binds at each carrier port of its body, in
    /// the port order (the `in` and `out` carriers, signals left out): the index of the parent's
    /// carrier, or `None` for an open port. Empty for a child with none recorded, or out of range.
    pub fn child_carriers(&self, child: usize) -> &'a [Option<u32>] {
        self.data().child_carriers.get(child).map_or(&[], Vec::as_slice)
    }

    /// Whether a parent body reads carrier `c` of this body as `inst.name` (a `Reach` into a child
    /// that places this body): the carrier is then met on a net, as a port is. Answered from the design's table of
    /// carrier uses, built in one pass over the bodies on the first question.
    pub fn is_reached(&self, c: u32) -> bool {
        self.ir.carrier_uses.of(|| CarrierUses::of(&self.ir.bodies)).is_reached(self.id.index(), c)
    }

    /// Whether a child of this body binds one of its carrier ports to carrier `c`: what a scan of every child's
    /// `child_carriers` finds, answered from the design's table of carrier uses.
    pub fn is_bound_by_child(&self, c: u32) -> bool {
        self.ir.carrier_uses.of(|| CarrierUses::of(&self.ir.bodies)).is_bound_by_child(self.id.index(), c)
    }

    /// Whether an undelayed definition of one element of the array carrier `c` writes it (a drive of `c` with an
    /// element and no `after`), answered from the design's table of carrier uses.
    pub fn is_element_driven(&self, c: u32) -> bool {
        self.ir.carrier_uses.of(|| CarrierUses::of(&self.ir.bodies)).is_element_driven(self.id.index(), c)
    }

    /// The discrete carriers, ports first, then signals.
    pub fn carriers(&self) -> &'a [Carrier] {
        &self.data().carriers
    }

    /// The arrays declared with no element: no carrier and no node stand for them.
    pub fn empty_arrays(&self) -> &'a [EmptyArray] {
        &self.data().empty_arrays
    }

    /// How the elements of the array of carriers `name` are named, when its element `k` is not `name[k]`.
    pub fn element_names(&self, name: &str) -> Option<&'a ElementNames> {
        self.data().element_names.iter().find(|names| names.name == name)
    }

    /// Whether the initial value of carrier `c` holds whoever drives it: it is the one a bundle's field writes (part II §7
    /// rule 10), so it comes before the one an `out` port that holds the drive gives (§5.2.6).
    pub fn keeps_initial_value(&self, c: u32) -> bool {
        self.data().kept_initial_values.contains(&c)
    }

    /// The arrays of nodes: each names consecutive entries of the body's nodes.
    pub fn node_arrays(&self) -> &'a [NodeArray] {
        &self.data().node_arrays
    }

    /// The part of an array of carriers each carrier port of child `child` is given, parallel to the child's carrier
    /// bindings; empty for a child with none, or out of range.
    pub fn child_windows(&self, child: usize) -> &'a [Option<CarrierWindow>] {
        self.data().child_windows.get(child).map_or(&[], Vec::as_slice)
    }

    /// The definitions of carriers, in source order.
    pub fn drives(&self) -> &'a [Drive] {
        &self.data().drives
    }

    /// The table of locals the value and the delay of a drive, and the argument, the tolerances and the guard of an event,
    /// index: their own, or the body's when none of them binds a local.
    pub fn drive_locals(&self) -> &'a [Local] {
        self.data().locals_of_drives()
    }

    /// The events the reactions wait on, by index.
    pub fn events(&self) -> &'a [Event] {
        &self.data().events
    }

    /// The reactions of the body's `digital` blocks, in source order.
    pub fn reactions(&self) -> &'a [DigitalReaction] {
        &self.data().reactions
    }

    /// The record streams the body's `emit` sites write, by index.
    pub fn streams(&self) -> &'a [Stream] {
        &self.data().streams
    }

    /// The commits, emits and traces reachable from reaction `reaction`, in traversal order,
    /// nested ones included. A reaction out of range has none.
    pub fn reaction_statements(&self, reaction: u32) -> Vec<StatementId> {
        match self.data().reactions.get(reaction as usize) {
            Some(r) => Statements::of(self.ir, &r.statements),
            None => Vec::new(),
        }
    }

    /// Every `emit` of the body, with the stream it writes (its index in `streams`) and its fields in source order: those of the
    /// reactions, then those of the `analog` block.
    pub fn emit_sites(&self) -> Vec<(u32, &'a [EmitField])> {
        let reactions = self.data().reactions.iter().flat_map(|reaction| Statements::of(self.ir, &reaction.statements));
        let analog = self.data().analog.iter().flat_map(|statements| Statements::of(self.ir, statements));
        reactions
            .chain(analog)
            .filter_map(|id| match &self.ir.statements[id.index()] {
                Statement::Emit { stream, fields } => Some((*stream, fields.as_slice())),
                Statement::Trace { site, fields } => self.data().traces.get(*site as usize).map(|trace| (trace.stream, fields.as_slice())),
                _ => None,
            })
            .collect()
    }

    /// Where a record delivered by the solver came from: the stream and the text fields of the
    /// emit that is statement `statement` of reaction `reaction`. `None` when that statement is a
    /// non-emit, or there is none (a host decodes a record from the instance, the reaction and the
    /// statement the solver's sink gives it).
    pub fn record_site(&self, reaction: u32, statement: u32) -> Option<RecordSite<'a>> {
        let id = *self.reaction_statements(reaction).get(statement as usize)?;
        let Statement::Emit { stream, fields } = self.ir.statement(id) else { return None };
        let texts = fields
            .iter()
            .filter_map(|f| match f {
                EmitField::Text { name, text } => Some((name.as_str(), text.as_str())),
                EmitField::Value { .. } => None,
            })
            .collect();
        Some(RecordSite { stream: self.data().streams.get(*stream as usize)?.name.as_str(), texts })
    }
}

/// The source of one record: the stream it belongs to and the text fields its site wrote, which
/// never cross the ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSite<'a> {
    /// The name of the stream written by the emit site.
    pub stream: &'a str,
    /// `(field, text)` in source order.
    pub texts: Vec<(&'a str, &'a str)>,
}

/// A nature.
#[derive(Debug, Clone, Copy)]
pub struct NatureHandle<'a> {
    /// The design that owns the nature.
    ir: &'a Ir,
    /// The nature's index in the design.
    id: NatureId,
}

impl<'a> NatureHandle<'a> {
    /// The nature data held in the design arena.
    fn data(&self) -> &'a IrNatureData {
        &self.ir.natures[self.id.index()]
    }

    /// The nature's identifier in the design.
    pub fn id(&self) -> NatureId {
        self.id
    }

    /// The name of the nature.
    pub fn name(&self) -> &'a str {
        &self.data().name
    }

    /// The potential quantity of this nature.
    pub fn potential(&self) -> &'a IrQuantity {
        &self.data().potential
    }

    /// The flow quantity of this nature, if it has one.
    pub fn flow(&self) -> Option<&'a IrQuantity> {
        self.data().flow.as_ref()
    }
}

/// A function.
#[derive(Debug, Clone, Copy)]
pub struct FunctionHandle<'a> {
    /// The design that owns the function.
    ir: &'a Ir,
    /// The function's index in the design.
    id: FunctionId,
}

impl<'a> FunctionHandle<'a> {
    /// The function data held in the design arena.
    fn data(&self) -> &'a FunctionData {
        &self.ir.functions[self.id.index()]
    }

    /// The function's identifier in the design.
    pub fn id(&self) -> FunctionId {
        self.id
    }

    /// The name of the function.
    pub fn name(&self) -> &'a str {
        &self.data().name
    }

    /// The source origin of the function.
    pub fn origin(&self) -> &'a IrOrigin {
        &self.data().origin
    }

    /// The function's parameters in declaration order.
    pub fn params(&self) -> &'a [Local] {
        &self.data().params
    }

    /// The value type returned by the function.
    pub fn return_type(&self) -> &'a ValueType {
        &self.data().return_type
    }

    /// The locals, parameters first.
    pub fn locals(&self) -> &'a [Local] {
        &self.data().locals
    }

    /// The expression that forms the function body.
    pub fn body(&self) -> ExpressionId {
        self.data().body
    }

    /// The function this one is the tangent function of, `None` for any other.
    pub fn tangent_of(&self) -> Option<FunctionId> {
        self.data().tangent_of
    }

    /// The generic item this function instantiates, `None` for a function as written.
    pub fn instance(&self) -> Option<&'a GenericInstance> {
        self.data().instance.as_ref()
    }
}

/// A placed instance of the elaborated design.
#[derive(Debug, Clone, Copy)]
pub struct InstanceHandle<'a> {
    /// The design that owns the instance.
    ir: &'a Ir,
    /// The instance's index in the design.
    id: InstanceId,
}

impl<'a> InstanceHandle<'a> {
    /// The instance data held in the design arena.
    fn data(&self) -> &'a InstanceData {
        &self.ir.instances[self.id.index()]
    }

    /// The instance's identifier in the design.
    pub fn id(&self) -> InstanceId {
        self.id
    }

    /// The hierarchical path of this instance.
    pub fn path(&self) -> &'a str {
        &self.data().path
    }

    /// The instance's local name within its parent.
    pub fn name(&self) -> &'a str {
        &self.data().name
    }

    /// The source origin of the instance.
    pub fn origin(&self) -> &'a IrOrigin {
        &self.data().origin
    }

    /// Where each param's value came from, in the body's param order, as the elaborator recorded it (§21 rule 11).
    pub fn param_origins(&self) -> &'a [ParamOrigin] {
        &self.data().param_origins
    }

    /// The indices of the params of the instance that hold their default, ascending: a host's write of what such a default reads
    /// recomputes it (§8.1.16).
    pub fn live_defaults(&self) -> &'a [u32] {
        &self.data().live_defaults
    }

    /// The path of the alias the instance was written through, when its head names one; `None` for an instance placed by its
    /// module's name.
    pub fn alias(&self) -> Option<&'a str> {
        self.data().alias.as_deref()
    }

    /// The module variant placed by this instance.
    pub fn body(&self) -> Body<'a> {
        Body { ir: self.ir, id: self.data().body }
    }

    /// The enclosing instance, or `None` at the design root.
    pub fn parent(&self) -> Option<InstanceHandle<'a>> {
        self.data().parent.map(|id| InstanceHandle { ir: self.ir, id })
    }

    /// The instances placed inside this one, in declaration order.
    pub fn children(&self) -> impl Iterator<Item = InstanceHandle<'a>> {
        let ir = self.ir;
        self.data().children.iter().map(move |&id| InstanceHandle { ir, id })
    }

    /// One binding per node of the body, in the body's order.
    pub fn bindings(&self) -> &'a [NodeRef] {
        &self.data().nodes
    }

    /// What node `i` of the body is bound to.
    pub fn binding(&self, i: usize) -> Option<NodeRef> {
        self.data().nodes.get(i).copied()
    }

    /// The design node bound to node `i` of the body; `None` for ground or an index out of range.
    pub fn node(&self, i: usize) -> Option<Node<'a>> {
        match self.binding(i)? {
            NodeRef::Node(id) => Some(Node { ir: self.ir, id }),
            NodeRef::Ground => None,
        }
    }

    /// One bound value per param of the body, defaults applied.
    pub fn params(&self) -> &'a [TypeConstant] {
        &self.data().params
    }

    /// The bound parameter at body index `i`, or `None` if out of range.
    pub fn param(&self, i: usize) -> Option<&'a TypeConstant> {
        self.data().params.get(i)
    }

    /// One net per carrier of the body, in the body's order.
    pub fn nets(&self) -> &'a [IrNetId] {
        &self.data().nets
    }

    /// The design net bound to carrier `i` of the body; `None` for an index out of range.
    pub fn net(&self, i: usize) -> Option<NetHandle<'a>> {
        self.data().nets.get(i).map(|&id| NetHandle { ir: self.ir, id })
    }
}

/// A node of the elaborated design.
#[derive(Debug, Clone, Copy)]
pub struct Node<'a> {
    /// The design that owns the node.
    ir: &'a Ir,
    /// The node's index in the design.
    id: NodeId,
}

impl<'a> Node<'a> {
    /// The node data held in the design arena.
    fn data(&self) -> &'a NodeData {
        &self.ir.nodes[self.id.index()]
    }

    /// The node's identifier in the design.
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// The hierarchical path of this node.
    pub fn path(&self) -> &'a str {
        &self.data().path
    }

    /// The nature of this node's potential and flow.
    pub fn nature(&self) -> NatureHandle<'a> {
        NatureHandle { ir: self.ir, id: self.data().nature }
    }

    /// The instance that declares this node.
    pub fn declared_by(&self) -> InstanceHandle<'a> {
        InstanceHandle { ir: self.ir, id: self.data().declared_by }
    }

    /// The node's initial potential, if one was specified.
    pub fn initial_value(&self) -> Option<IrReal> {
        self.data().initial_value
    }

    /// The source origin of the node.
    pub fn origin(&self) -> &'a IrOrigin {
        &self.data().origin
    }

    /// The instances this node is wired to through a port of their body, in pre-order. The
    /// instance that declares a signal binds it as a signal of its own body and is not listed.
    pub fn instances(&self) -> Vec<InstanceHandle<'a>> {
        let ir = self.ir;
        ir.instances()
            .filter(|inst| {
                let body = inst.body();
                inst.bindings().iter().enumerate().any(|(i, binding)| {
                    *binding == NodeRef::Node(self.id)
                        && body.nodes().get(i).is_some_and(|n| n.role == NodeRole::Port)
                })
            })
            .collect()
    }
}

/// A discrete net of the elaborated design.
#[derive(Debug, Clone, Copy)]
pub struct NetHandle<'a> {
    /// The design that owns the net.
    ir: &'a Ir,
    /// The net's index in the design.
    id: IrNetId,
}

impl<'a> NetHandle<'a> {
    /// The net data held in the design arena.
    fn data(&self) -> &'a NetData {
        &self.ir.nets[self.id.index()]
    }

    /// The net's identifier in the design.
    pub fn id(&self) -> IrNetId {
        self.id
    }

    /// The place, among the carriers of the body that declares this net, of the one the net is of.
    pub fn carrier_position(&self) -> Option<usize> {
        self.ir.paths.of(|| PathIndex::of(self.ir)).carriers.get(&(self.id.index() as u32)).copied()
    }

    /// The hierarchical path of this net.
    pub fn path(&self) -> &'a str {
        &self.data().path
    }

    /// The value type every carrier bound to it holds.
    pub fn value_type(&self) -> &'a ValueType {
        &self.data().value_type
    }

    /// The instance that declares this net.
    pub fn declared_by(&self) -> InstanceHandle<'a> {
        InstanceHandle { ir: self.ir, id: self.data().declared_by }
    }

    /// The net's initial value, if one was specified.
    pub fn initial_value(&self) -> Option<TypeConstant> {
        self.data().initial_value
    }

    /// The source origin of the net.
    pub fn origin(&self) -> &'a IrOrigin {
        &self.data().origin
    }

    /// What the net is made of when it is a resolved net: its drives and its resolver.
    pub fn resolution(&self) -> Option<&'a IrResolution> {
        self.data().resolution.as_ref()
    }

    /// The instances this net is wired to through a port carrier of their body, in pre-order. The
    /// instance that declares it binds it as a signal of its own body and is not listed.
    pub fn instances(&self) -> Vec<InstanceHandle<'a>> {
        let ir = self.ir;
        ir.instances()
            .filter(|inst| {
                let body = inst.body();
                inst.nets().iter().enumerate().any(|(i, net)| {
                    *net == self.id && body.carriers().get(i).is_some_and(|c| matches!(c.role, CarrierRole::In | CarrierRole::Out))
                })
            })
            .collect()
    }
}
