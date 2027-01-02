//! Structural params by the position table (Part III §8.1.2): a param is structural when it is read at a position of
//! Appendix B.2.1 marked †, or by the default of a later param that is itself fixed at elaboration (a structural one, or one of
//! an elaboration-value type, §8.1.19), and no other read makes one: the default of any other param is recomputed when the host
//! sets what it reads. The checker reads each expression recorded at such a row (the sites
//! of the judge and the template at the head of a placement), follows the names it reads through the `let`s that hold a value,
//! and keeps the params it meets. A param that alone selects the kind of a branch (§11 rule 3) is the one reader that is not a
//! position of this table, and elaboration marks it (`elaboration/structure/structural.rs`). Whether an optional input of a
//! core module is given (row 15 †) is read by the evaluator: the params its tag depends on (`evaluation/presence.rs`).

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BindingOrigin, BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, StructClass};

use super::bindings::BindingValues;
use super::inference::{StageTable, TemplateItems};
use super::instance_item_read::InstanceItemRead;
use crate::elaboration::{FunctionReads, GivenInput, ReadStep};
use super::structural_sites::OptionalInputs;
use crate::elaboration::ConstFault;
use crate::evaluation::{ElaborationTypes, InputTags};
use crate::types::{CheckedType, GenericSignature, Types};

/// What expressions read, through every `let` that holds a value.
#[derive(Default)]
struct PositionReads {
    /// The params whose value is read, of whatever module.
    params: BTreeSet<DeclarationId>,
    /// The params of which some read takes which variant of an enum they hold, and nothing the variant carries.
    variants: BTreeSet<DeclarationId>,
    /// The reads of an item of an instance.
    instance_items: Vec<BodyExpressionId>,
    /// The items those reads name, where the check knows them.
    items: BTreeSet<DeclarationId>,
    /// Whether an item of a template is read (`(M { g: gain }).g`, `cell.g` of a param of module type).
    reads_a_template: bool,
}

/// The params the † rows of T1 make structural, apart by the part of each that is read (§8.1.2).
#[derive(Debug, Default)]
pub(in crate::types) struct StructuralReads {
    /// The params whose value is read.
    pub(in crate::types) whole: BTreeSet<DeclarationId>,
    /// The params of which a variant is read; one that is in `whole` too is structural whole.
    pub(in crate::types) variants: BTreeSet<DeclarationId>,
}

impl StructuralReads {
    /// Adds the reads of `other`.
    pub(in crate::types) fn extend(&mut self, other: StructuralReads) {
        self.whole.extend(other.whole);
        self.variants.extend(other.variants);
    }

    /// Every param read, whatever the part.
    pub(in crate::types) fn all(&self) -> BTreeSet<DeclarationId> {
        self.whole.union(&self.variants).copied().collect()
    }

    /// The params of which no read takes more than the variant.
    pub(in crate::types) fn variant_alone(&self) -> BTreeSet<DeclarationId> {
        self.variants.difference(&self.whole).copied().collect()
    }
}

/// What the positions that need a constant read of the instances a module places (§8.2.8): elaboration gives each its value before
/// it lowers the body.
#[derive(Debug, Clone, Default)]
pub(in crate::types) struct InstanceReads {
    /// The params read through an instance, by name or through a `let` of its module.
    pub(in crate::types) params: BTreeSet<DeclarationId>,
    /// The reads written in each module.
    pub(in crate::types) reads: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
}

impl PositionReads {
    /// The params read, apart by the part.
    fn structural(self) -> StructuralReads {
        StructuralReads { whole: self.params, variants: self.variants }
    }
}

/// The reader of the † rows of T1.
pub(in crate::types) struct StructuralParams<'a, 'd> {
    /// The design the expressions are read in.
    design: &'d Design,
    /// The stage table, which knows what the value of a `const`, a function or a module reads.
    table: &'a StageTable,
    /// The value each binding stands for.
    bindings: &'a BindingValues,
    /// The items the reads through templates name.
    templates: TemplateItems<'a, 'd>,
    /// What each call of the design places.
    types: &'a crate::types::Types<'d>,
}

/// Whether a walk reads the block of a template literal (`M { g: gain }`). The block is row 8, which carries no †, so a param it binds a
/// value to at the head of a placement is not made structural there; elaboration folds it with the template a head reaches. A position
/// that folds the template itself (the default `cell: Cell = Cell { r: l }`, the condition `t.r > 1.0`) reads the block as the rest of
/// its value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TemplateBlocks {
    /// The block is read.
    Read,
    /// The block is no part of the position.
    Skipped,
}

impl<'a, 'd> StructuralParams<'a, 'd> {
    /// How many callers up a value input is followed to the argument that settles its tag.
    const CALLER_CHAIN: usize = 16;

    /// A reader over `table` and `bindings`, the design checked as `types`.
    pub(in crate::types) fn new(design: &'d Design, types: &'a crate::types::Types<'d>, table: &'a StageTable, bindings: &'a BindingValues) -> Self {
        StructuralParams { design, table, bindings, templates: TemplateItems::new(design, types, bindings), types }
    }

    /// The params read by `roots`, each an expression standing at a † row. One of `heads`, the templates at the head of a placement,
    /// reads what chooses the template and not what its block binds.
    pub(in crate::types) fn of_positions(&self, roots: &[BodyExpressionId], heads: &[BodyExpressionId]) -> StructuralReads {
        let heads: BTreeSet<BodyExpressionId> = heads.iter().copied().collect();
        let (choosing, folded): (Vec<BodyExpressionId>, Vec<BodyExpressionId>) = roots.iter().copied().partition(|root| heads.contains(root));
        let mut reads = self.walk(choosing, TemplateBlocks::Skipped).structural();
        reads.extend(self.of_folded(folded));
        reads
    }

    /// The params read by `roots`, each an expression elaboration folds whole, the block of a template in it included.
    pub(in crate::types) fn of_folded(&self, roots: Vec<BodyExpressionId>) -> StructuralReads {
        self.walk(roots, TemplateBlocks::Read).structural()
    }

    /// The params the defaults `defaults`, each with the param it belongs to, make structural (§8.1.2): the default of a param
    /// fixed at elaboration is folded then, so the params declared before it that it reads are fixed too, and what their defaults
    /// read in turn. A param is fixed when the check holds it structural, whole or by its variant, or when its type is of an
    /// elaboration value. A default that reads an item of a template is folded as well, whatever its param is: a template has a
    /// value at elaboration alone (§8.1.19).
    pub(in crate::types) fn of_fixed_defaults(&self, defaults: &BTreeMap<BodyExpressionId, DeclarationId>) -> StructuralReads {
        let by_owner: BTreeMap<DeclarationId, BodyExpressionId> = defaults.iter().map(|(default, owner)| (*owner, *default)).collect();
        let is_folded = |(owner, default): (&DeclarationId, &BodyExpressionId)| {
            let folded = self.types.is_structural_param(*owner) || self.holds_an_elaboration_value(self.types, *owner) || self.walk(vec![*default], TemplateBlocks::Read).reads_a_template;
            folded.then_some(*owner)
        };
        let mut pending: Vec<DeclarationId> = by_owner.iter().filter_map(is_folded).collect();
        let mut folded: BTreeSet<DeclarationId> = pending.iter().copied().collect();
        let (mut fixed, mut order) = (StructuralReads::default(), crate::pom::DeclarationOrder::default());
        // each default is folded once, however long the chain of params is
        while let Some(owner) = pending.pop() {
            let Some(default) = by_owner.get(&owner) else { continue };
            // the block of a template is folded with the default that writes it
            let mut read = self.of_folded(vec![*default]);
            read.whole.retain(|param| order.declared_before(self.design, *param, owner));
            read.variants.retain(|param| order.declared_before(self.design, *param, owner));
            pending.extend(read.all().into_iter().filter(|param| folded.insert(*param)));
            fixed.extend(read);
        }
        fixed
    }

    /// Whether `expression` reads an item of a template: of a template literal, or of a value whose type is a module or a type
    /// parameter that stands for one.
    fn is_read_of_a_template(&self, expression: BodyExpressionId) -> bool {
        let BodyExpressionKind::Field { expression: receiver, .. } = &self.design.expression_node(expression).kind else { return false };
        let receiver = self.design.inside_parentheses(*receiver);
        if matches!(self.design.expression_node(receiver).kind, BodyExpressionKind::Struct { class: StructClass::Template(_), .. }) {
            return true;
        }
        match self.types.value_type(receiver) {
            Some(CheckedType::Module(_)) => true,
            Some(CheckedType::Param(parameter)) => GenericSignature::is_callable(self.design, *parameter),
            _ => false,
        }
    }

    /// Whether the param `param` is of an elaboration-value type (§8.1.19): a `str`, a module, a function type, a type parameter
    /// bounded by one, or a composite that holds one.
    fn holds_an_elaboration_value(&self, types: &Types<'d>, param: DeclarationId) -> bool {
        let DeclarationKind::Param(declared) = &self.design.declaration_data(param).kind else { return false };
        match types.written(declared.value_type) {
            Some(CheckedType::Param(parameter)) => GenericSignature::is_callable(self.design, *parameter),
            Some(CheckedType::Fn(..)) => true,
            Some(written) => ElaborationTypes::new(types).holds(written),
            None => false,
        }
    }

    /// The params elaboration folds to place through the template heads `heads`: those they read, with those the block of a template
    /// they reach reads. A module's own template written as the head is placed as its block says, so nothing is folded.
    pub(in crate::types) fn of_template_heads(&self, heads: &[BodyExpressionId]) -> BTreeSet<DeclarationId> {
        let placed_as_written = |head: &BodyExpressionId| {
            let head = self.design.inside_parentheses(*head);
            matches!(self.design.expression_node(head).kind, BodyExpressionKind::Struct { class: StructClass::Template(_), .. }) && self.design.template_base(head).is_none()
        };
        self.walk(heads.iter().copied().filter(|head| !placed_as_written(head)).collect(), TemplateBlocks::Read).structural().all()
    }

    /// What `roots`, and the param `defaults`, read of the instances their modules place. Of a default only what it reads
    /// of an instance counts: the params it reads itself are recomputed by the host (§8.2.8).
    pub(in crate::types) fn instance_reads(&self, roots: &[BodyExpressionId], defaults: &[BodyExpressionId]) -> InstanceReads {
        let mut roots = roots.to_vec();
        roots.extend(self.walk(defaults.to_vec(), TemplateBlocks::Skipped).instance_items);
        let direct = self.walk(roots, TemplateBlocks::Skipped);
        let (mut params, mut values) = (BTreeSet::new(), Vec::new());
        for item in &direct.items {
            self.take(*item, &mut params, &mut values);
        }
        params.extend(self.walk(values, TemplateBlocks::Skipped).structural().all());
        let mut reads: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for read in direct.instance_items {
            if let Some(module) = self.module_around(self.design.expression_node(read).owner) {
                reads.entry(module).or_default().push(read);
            }
        }
        InstanceReads { params, reads }
    }

    /// Reads `pending` and every value of a `let` they name.
    fn walk(&self, mut pending: Vec<BodyExpressionId>, blocks: TemplateBlocks) -> PositionReads {
        let mut found = PositionReads::default();
        let mut visited = BTreeSet::new();
        let functions = FunctionReads::new(self.design, self.types);
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            // `g.n` reads the param `n` of the instance `g`, and nothing else its placement gives
            if let Some(read) = InstanceItemRead::of(self.design, self.types, at) {
                found.instance_items.push(at);
                pending.extend(read.indexes);
                if let Some(item) = read.item {
                    found.items.insert(item);
                    self.take(item, &mut found.params, &mut pending);
                    continue;
                }
                // each module a template may name has an item of the name, as the module of a named instance has
                if let Some(items) = self.templates.named_by(at) {
                    for item in items {
                        found.items.insert(item);
                        self.take(item, &mut found.params, &mut pending);
                    }
                    continue;
                }
            }
            found.reads_a_template |= self.is_read_of_a_template(at);
            let kind = &self.design.expression_node(at).kind;
            // `t { h: other }` applies the template `t` holds
            if let Some(declaration) = self.design.path_declaration(at).or_else(|| self.types.template_base(at)) {
                self.take(declaration, &mut found.params, &mut pending);
            }
            if blocks == TemplateBlocks::Read || self.types.template_expression(at).is_none() {
                let alone = self.variant_operands(&functions, at);
                found.variants.extend(alone.iter().map(|(_, param)| *param));
                let children = BodyWalk::new(self.design).expression_children(kind);
                pending.extend(children.into_iter().filter(|child| alone.iter().all(|(operand, _)| operand != child)));
            }
        }
        found
    }

    /// The operands of `at` that name a param of which `at` reads which variant it holds and no more (§8.1.2), each with
    /// its param: the value a `match` or an `if let` tests with patterns that bind nothing of it, and an argument of a
    /// function whose body reads no more of it.
    fn variant_operands(&self, functions: &FunctionReads<'_, '_>, at: BodyExpressionId) -> Vec<(BodyExpressionId, DeclarationId)> {
        let operands = match &self.design.expression_node(at).kind {
            BodyExpressionKind::Match { scrutinee, arms } if functions.matches_the_variant_alone(arms) => vec![*scrutinee],
            BodyExpressionKind::Let { pattern, expression } if self.design.reads_the_variant_alone(*pattern) => vec![*expression],
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if let Some(function) = functions.pure_callee(at) => {
                let alone = std::collections::BTreeSet::from([vec![ReadStep::Variant]]);
                self.design.called_operands(at).into_iter().enumerate().filter(|(position, _)| *functions.parts_read(function, *position) == alone).map(|(_, operand)| operand).collect()
            }
            _ => Vec::new(),
        };
        operands.into_iter().filter_map(|operand| Some((operand, self.param_of_a_payload_enum(operand)?))).collect()
    }

    /// The param `operand` names, when it names one of an enum with fields.
    fn param_of_a_payload_enum(&self, operand: BodyExpressionId) -> Option<DeclarationId> {
        let param = self.design.path_declaration(self.design.same_value(operand))?;
        let DeclarationKind::Param(data) = &self.design.declaration_data(param).kind else { return None };
        let carries = matches!(self.types.written(data.value_type), Some(crate::types::CheckedType::Enum(nominal)) if self.design.enum_carries_a_payload(nominal.declaration));
        carries.then_some(param)
    }

    /// The module `declaration` is written in, its blocks beside it included.
    fn module_around(&self, declaration: DeclarationId) -> Option<DeclarationId> {
        let mut at = Some(declaration);
        while let Some(current) = at {
            match &self.design.declaration_data(current).kind {
                DeclarationKind::Module(_) => return Some(current),
                DeclarationKind::Behavior(behavior) => return behavior.module,
                _ => at = self.design.declaration_data(current).parent,
            }
        }
        None
    }

    /// Record `declaration` when it is a param, or follow what decides the value it stands for: the value it is bound with, and for a
    /// local each value assigned to it and each condition around an assignment, which elaboration folds with it.
    fn take(&self, declaration: DeclarationId, found: &mut BTreeSet<DeclarationId>, pending: &mut Vec<BodyExpressionId>) {
        match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(_) => {
                found.insert(declaration);
            }
            DeclarationKind::Binding(binding) => {
                pending.extend(self.bindings.value_of(declaration));
                // a `let` of a module body is never assigned
                if binding.origin != BindingOrigin::BodyLet {
                    pending.extend(self.design.assignment_reads(declaration));
                }
            }
            _ => pending.extend(self.table.value_root(declaration)),
        }
    }

    /// The params that decide whether each of `inputs`, an optional input of a core module, is given (row 15 †, §8.1.2): the
    /// params its variant tag reads as values on some path, evaluated over `types` with every param unknown and every branch
    /// past an unknown explored, each value input it reads standing for the tag its callers' arguments give. An input whose
    /// probe meets a form the evaluator does not apply is decided by every param it reads.
    pub(in crate::types) fn deciding_presence(&self, types: &crate::types::Types<'d>, inputs: &OptionalInputs) -> BTreeSet<DeclarationId> {
        let mut found = BTreeSet::new();
        if inputs.expressions.is_empty() {
            return found;
        }
        let mut engine = crate::elaboration::ConstEval::new(self.design, types);
        // the tag of each value input, settled once however many callers reach it
        let mut settled = InputTags::new();
        for input in &inputs.expressions {
            let tags = self.input_tags(&mut engine, *input, &inputs.arguments, &mut settled, 0);
            let deciding = crate::evaluation::Presence::over(&mut engine).deciding(*input, &tags);
            found.extend(deciding.params);
            if deciding.refused {
                found.extend(self.of_folded(vec![*input]).all());
            }
        }
        found
    }

    /// The tag each value input `expression` reads has, as its callers' arguments give it: one tag when every caller gives the
    /// same (one left out gives `None`), else the fault that leaves it unknown. `depth` bounds a chain of callers.
    fn input_tags(&self, engine: &mut crate::elaboration::ConstEval<'d, '_>, expression: BodyExpressionId, arguments: &BTreeMap<DeclarationId, Vec<Option<BodyExpressionId>>>, settled: &mut InputTags, depth: usize) -> InputTags {
        let mut tags = InputTags::new();
        if depth > Self::CALLER_CHAIN {
            return tags;
        }
        for input in self.design.inputs_read_in(expression) {
            if let Some(known) = settled.get(&input) {
                tags.insert(input, known.clone());
                continue;
            }
            let mut given: Vec<GivenInput> = Vec::new();
            for argument in arguments.get(&input).into_iter().flatten() {
                given.push(match argument {
                    None => GivenInput::left_out(),
                    Some(argument) => {
                        let callers = self.input_tags(engine, *argument, arguments, settled, depth + 1);
                        crate::evaluation::Presence::over(engine).settled(*argument, &crate::elaboration::Bindings::new(), &callers).as_given()
                    }
                });
            }
            let Some(first) = given.first().cloned() else { continue };
            let agreed = match given.iter().all(|other| other.tag == first.tag) {
                // the payload its callers give, when they all give one
                true => GivenInput { payload: first.payload.filter(|payload| given.iter().all(|other| other.payload.as_ref() == Some(payload))), tag: first.tag },
                false => GivenInput::unsettled(ConstFault::Dynamic { expression, what: "a value input its callers give different tags".to_string() }),
            };
            settled.insert(input, agreed.clone());
            tags.insert(input, agreed);
        }
        tags
    }
}
