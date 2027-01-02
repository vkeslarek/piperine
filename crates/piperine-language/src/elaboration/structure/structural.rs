//! Params that fix structure are the keys of body variants (Part IV §11 rule 3, Part II §8.1.2).
//!
//! The kind of a branch with a potential contribution is constant during a solve, and when every
//! selector of it depends on params only it is fixed at elaboration: those params are
//! *structural*. A body therefore depends on the values of its key params, and one mechanism serves
//! it: **a body is lowered once per distinct value of its key params**.
//!
//! * `KeyParams` is the classification, over the reached modules with a body: a param read by a
//!   condition that depends on params only and encloses a contribution to a branch that has a
//!   potential contribution (*structural*), and, transitively, a param read by the value a
//!   placement gives a key param of its child or by the default of a key param (one fixpoint), through the `let`s, the conditions
//!   and the arms of that value. A param read by the default of a param that is no key is none for it: that default is recomputed
//!   when the host sets what it reads (§8.1.2, §8.1.16), and the body holds it as an expression (`body.rs`).
//! * A param that only an initial value reads is a key and is not structural (§8.1.2): the initial value is folded, and every other read
//!   of the param reads it in place, so a host writes it during a run (`initial_params.rs`). The default of such a param makes what it
//!   reads a key of the same kind.
//! * A module with no key param has one body, its id the position of the module among the
//!   unkeyed modules in first-reach order, as before this feature: no existing body moves.
//! * A keyed module's variants take their ids on request after every unkeyed body
//!   (`BodyVariants`), are named `Name~p=v` (the `~` of function variants, `variants.rs`) and are
//!   lowered in id order with their key params bound to constants (`ValueScope::keys`): a condition
//!   that reads only key params and constants folds (`lower.rs`).
//! * An instance has a body of its own, whatever its module's key params, when the host gives before the run a value to a param of an
//!   instance below it that its body reads as a constant (`BodyKey::host`).

use super::StructureLowering;
use super::multipliers::Multiplier;
use super::choices::ReducedArm;
use super::function_reads::{FunctionReads, ReadStep};
use super::chosen_arms::{ParamDecisions, Evaluating};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use piperine_ir::{BodyId, TypeConstant};

use crate::elaboration::constants::{Bindings, ConstEval, ConstTree};
use crate::elaboration::functions::instances::FunctionInstance;
use super::body::ModulePlan;
use crate::elaboration::elaborator::Elaboration;
use crate::elaboration::elaborator::ElaboratorScope;
use piperine_ir::Terminal;
use crate::pom::{BinaryOperator, BodyArm, BodyWalk, FileId, DeclarationId, DeclarationKind, DeclarationOrder, Design, BodyExpressionId, BodyExpressionKind, PomResolution, BodyStatementId, BodyStatementKind, SyntaxUnaryOperator};
use crate::types::Types;

/// A body to lower: a module and the values of its key params, one text per key param in the
/// order of the module's params (the text of a `Constant` tells two values apart exactly), `None` for a key the values leave in
/// no chosen arm.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) struct BodyKey {
    pub(in crate::elaboration) module: DeclarationId,
    /// The generic arguments of the instance of a generic module the body lowers; `None` for a module as written.
    pub(in crate::elaboration) instance: Option<FunctionInstance>,
    pub(in crate::elaboration) values: Vec<Option<String>>,
    /// The instances above the body that stand for more than one copy (`multipliers.rs`), the outermost first; empty for most.
    pub(in crate::elaboration) multipliers: Vec<Multiplier>,
    /// The path of the one instance the body is lowered for, when the host gives before the run a value to something the body reads
    /// below that instance (`reach/frozen_params.rs`); `None` for a body its instances share.
    pub(in crate::elaboration) host: Option<String>,
}

impl BodyKey {
    /// The key of the one body of a module with no key param.
    pub(in crate::elaboration) fn unkeyed(module: DeclarationId) -> BodyKey {
        BodyKey { module, instance: None, values: Vec::new(), multipliers: Vec::new(), host: None }
    }
}

/// The key params of one module.
#[derive(Default)]
struct ModuleKeys {
    /// The keys, in the order the module declares them.
    ordered: Vec<DeclarationId>,
    /// The place of each key among the declarations of the module; `None` for one that is no param of it, which comes first.
    places: BTreeMap<DeclarationId, Option<usize>>,
}

/// The part of a param an expression reads (§8.1.2). The greater part holds the lesser, so of two reads the greater counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) enum ParamPart {
    /// Which variant of its enum the param holds, and nothing the variant carries.
    Variant,
    /// The value.
    Whole,
}

/// The params an expression reads, each with the part of it that is read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::elaboration) struct ParamParts(BTreeMap<DeclarationId, ParamPart>);

impl ParamParts {
    /// Adds a read of the part `part` of `param`.
    fn add(&mut self, param: DeclarationId, part: ParamPart) {
        let held = self.0.entry(param).or_insert(part);
        *held = (*held).max(part);
    }

    /// Adds the reads of `other`.
    fn add_all(&mut self, other: &ParamParts) {
        for (param, part) in &other.0 {
            self.add(*param, *part);
        }
    }

    /// Each param read, with its part.
    pub(in crate::elaboration) fn iter(&self) -> impl Iterator<Item = (DeclarationId, ParamPart)> + '_ {
        self.0.iter().map(|(param, part)| (*param, *part))
    }

    /// Whether `bindings` holds every part read.
    pub(super) fn are_known_to(&self, bindings: &Bindings) -> bool {
        self.iter().all(|(param, part)| bindings.knows(param, part))
    }
}

/// The key params of each reached module with a body, in the order the module declares its params.
#[derive(Default)]
pub(in crate::elaboration) struct KeyParams {
    by_module: BTreeMap<DeclarationId, ModuleKeys>,
    /// The order of the declarations of the modules that have keys.
    order: DeclarationOrder,
    /// How many keys were asked to be added, and how many moved to make room for one: the work of the classification.
    steps: usize,
    /// The keys that are so for an initial value alone (`initial_params.rs`).
    initial: BTreeSet<DeclarationId>,
    /// The keys whose variant alone selects the body: no position reads what the variant carries (§8.1.2). One an initial
    /// value reads is in `initial` too, and is a key by its value.
    variant: BTreeSet<DeclarationId>,
    /// Whether the initial values are being classified: a key found from now on is one of `initial`.
    reads_initial_values: bool,
    /// The scrutinees of the `match`es whose arms read the variant alone: of such a condition only the variant is read.
    variant_read_scrutinee: BTreeSet<BodyExpressionId>,
    /// The conditions of each module that enclose a potential contribution and are written in the module itself.
    conditions: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The keys that are so for those conditions alone: one an instance's params leave in no chosen arm is no key of its body.
    conditional: BTreeSet<(DeclarationId, DeclarationId)>,
    /// Whether those conditions are being classified.
    reads_conditions: bool,
}

impl KeyParams {
    /// The key params of `module`.
    pub(in crate::elaboration) fn of(&self, module: DeclarationId) -> &[DeclarationId] {
        self.by_module.get(&module).map_or(&[], |keys| keys.ordered.as_slice())
    }

    /// Whether `param` is a key param of `module`.
    pub(super) fn is_key(&self, module: DeclarationId, param: DeclarationId) -> bool {
        self.by_module.get(&module).is_some_and(|keys| keys.places.contains_key(&param))
    }

    /// How many keys were asked to be added, and how many moved to make room for one.
    pub(in crate::elaboration) fn steps(&self) -> usize {
        self.steps
    }

    /// Whether the key param `param` is one for an initial value alone: the body folds it there and reads it in place elsewhere.
    pub(in crate::elaboration) fn is_initial(&self, param: DeclarationId) -> bool {
        self.initial.contains(&param)
    }

    /// Whether the key param `param` selects its body by the variant it holds alone.
    pub(in crate::elaboration) fn is_variant(&self, param: DeclarationId) -> bool {
        self.variant.contains(&param)
    }

    /// Whether a read of the whole of `param` by elaboration alone would change what the keys of `module` hold of it.
    fn takes_more_of(&self, module: DeclarationId, param: DeclarationId) -> bool {
        !self.is_key(module, param) || self.variant.contains(&param) || (!self.reads_conditions && self.conditional.contains(&(module, param)))
    }

    /// Records a read of the part `part` of `param` that makes it a key of `module`; `true` when it was no key, or was one by
    /// its variant alone and the whole is read now.
    fn add(&mut self, design: &Design, module: DeclarationId, param: DeclarationId, part: ParamPart) -> bool {
        self.steps += 1;
        if self.is_key(module, param) {
            if !self.reads_conditions {
                self.conditional.remove(&(module, param));
            }
            // an initial value reads the value of a param whose variant is structural: the body folds it there
            if self.reads_initial_values && self.variant.contains(&param) {
                self.initial.insert(param);
                return false;
            }
            return part == ParamPart::Whole && self.variant.remove(&param);
        }
        if part == ParamPart::Variant {
            self.variant.insert(param);
        }
        if self.reads_conditions {
            self.conditional.insert((module, param));
        }
        let place = match design.declaration_data(param).kind {
            DeclarationKind::Param(_) => self.order.place(design, module, param),
            _ => None,
        };
        let ModuleKeys { ordered, places } = self.by_module.entry(module).or_default();
        let at = ordered.partition_point(|key| places[key] <= place);
        self.steps += ordered.len() - at;
        ordered.insert(at, param);
        places.insert(param, place);
        if self.reads_initial_values {
            self.initial.insert(param);
        }
        true
    }
}

/// The variants of bodies requested so far: the id handed out to each, in request order, and the
/// ones not yet lowered. A variant is lowered after every unkeyed body, in id order.
#[derive(Default)]
pub(in crate::elaboration) struct BodyVariants {
    ids: BTreeMap<BodyKey, BodyId>,
    pending: VecDeque<(BodyKey, Bindings)>,
    /// The id the next variant takes: one past the unkeyed bodies, then one past each request.
    next: u32,
}

impl BodyVariants {
    /// Variants take ids from `first` on.
    pub(in crate::elaboration) fn starting_at(first: u32) -> BodyVariants {
        BodyVariants { next: first, ..BodyVariants::default() }
    }

    /// The next variant to lower, with the values its key params are bound to.
    pub(super) fn next_pending(&mut self) -> Option<(BodyKey, Bindings, BodyId)> {
        let (key, bindings) = self.pending.pop_front()?;
        let id = self.ids[&key];
        Some((key, bindings, id))
    }
}

/// A part of a `let` name, read by the code beneath `depth` placements: the whole where `part` is empty.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct LetPart {
    binding: DeclarationId,
    /// The steps to what is read, outermost first.
    part: Vec<ReadStep>,
    depth: usize,
}

/// The params an expression reads, when it reads nothing else but constants and operators on
/// them: what a condition that depends on params only is made of. An expression written in a
/// hoisted frame reads through the placements that lead to it (`within`): a value input is the
/// caller's argument, so it reads what that argument reads. A `let` reads what its value reads, one of the module's body and one of
/// an `analog` block that nothing assigns alike, and of a composite only the part that is read counts: `soft_recovery(card)` reads the
/// params that the two fields its body names are written from.
pub(in crate::elaboration) struct StructuralParamReads<'a, 'd> {
    design: &'d Design,
    types: &'a Types<'d>,
    /// The placements, outermost first, between the body's own module and the frame the expression
    /// is written in; empty for an expression of the body's own module.
    placements: &'a [BodyExpressionId],
    /// The names of taken arms whose constants are known, among other bindings (`choices.rs`); `None` for a reader that asks which
    /// params a selector reads, whatever the arguments of the instance.
    known: Option<&'a Bindings>,
    /// Whether a read went through a value input of a placement.
    through_input: std::cell::Cell<bool>,
    /// What the functions the expression calls read of their arguments.
    functions: FunctionReads<'a, 'd>,
    /// The `let`s being read through, so one that reads itself ends.
    open_lets: std::cell::RefCell<Vec<DeclarationId>>,
    /// The params each part of a `let` read so far reads, so a chain of `let`s that each read the one before twice is read once.
    read_lets: std::cell::RefCell<BTreeMap<LetPart, Option<ParamParts>>>,
    /// Whether an item of an instance (`g.n`, §8.2.8) is read as the params that fix it.
    through_instances: bool,
    /// The params bound so far, which choose the arms that count, and the evaluator that says so; `None` where every arm counts.
    choosing: Option<(&'a dyn ParamDecisions, &'a Bindings)>,
}

impl<'a, 'd> StructuralParamReads<'a, 'd> {
    /// A reader of expressions written in the body's own module.
    pub(in crate::elaboration) fn new(design: &'d Design, types: &'a Types<'d>) -> Self {
        StructuralParamReads::within(design, types, &[])
    }

    /// A reader of expressions written in the frame that `placements` lead to.
    pub(in crate::elaboration) fn within(design: &'d Design, types: &'a Types<'d>, placements: &'a [BodyExpressionId]) -> Self {
        StructuralParamReads { design, types, placements, known: None, through_input: std::cell::Cell::new(false), functions: FunctionReads::new(design, types), open_lets: std::cell::RefCell::default(), read_lets: std::cell::RefCell::default(), through_instances: false, choosing: None }
    }

    /// The reader, with a name the pattern of a taken arm binds read as the constant `known` holds for it.
    pub(super) fn knowing(self, known: &'a Bindings) -> Self {
        StructuralParamReads { known: Some(known), ..self }
    }

    /// The reader, where of an `if` or a `match` of the body's own module that `bindings` decide only the chosen arm counts.
    pub(super) fn choosing(self, decisions: &'a dyn ParamDecisions, bindings: &'a Bindings) -> Self {
        StructuralParamReads { choosing: Some((decisions, bindings)), ..self }
    }

    /// The choices of an expression written beneath `depth` placements: the bindings are of the body's own module alone.
    fn decisions(&self, depth: usize) -> Option<(&'a dyn ParamDecisions, &'a Bindings)> {
        self.choosing.filter(|_| depth == 0)
    }

    /// The reader, with a param read through an instance (`g.n`) read as that param of the module of `g`, and a `let` as what its value
    /// reads there.
    fn through_instances(self) -> Self {
        StructuralParamReads { through_instances: true, ..self }
    }

    /// Whether the type `ty` names a nature parameter of a generic module: a node of the nature a placement gives.
    fn is_nature_parameter_type(&self, ty: crate::pom::BodyTypeId) -> bool {
        self.types.is_nature_parameter_type(self.design, ty)
    }

    /// Whether `decl` is a port of a value type: an operand of an operator (§8.3.1).
    pub(in crate::elaboration) fn is_operand(&self, decl: DeclarationId) -> bool {
        matches!(&self.design.declaration_data(decl).kind, DeclarationKind::Port(p) if self.types.carrier(decl).is_none() && self.design.nature_of(p.value_type).is_none() && !self.is_nature_parameter_type(p.value_type)) && !self.design.is_bundle_owner(decl)
    }

    /// Whether the last `of` read went through a value input of a placement.
    pub(super) fn reads_an_input(&self) -> bool {
        self.through_input.get()
    }

    /// The params of the body's own module `expr` reads; `None` when it reads a probe, a carrier,
    /// the environment, a local or calls anything but a method of the catalogue.
    pub(in crate::elaboration) fn of(&self, expr: BodyExpressionId) -> Option<ParamParts> {
        self.of_part(expr, &[])
    }

    /// [`Self::of`] the part `part` of the value of `expr`.
    pub(super) fn of_part(&self, expr: BodyExpressionId, part: &[ReadStep]) -> Option<ParamParts> {
        let mut params = ParamParts::default();
        self.collect(expr, part, self.placements.len(), &mut params).then_some(params)
    }

    /// The part of the param `param` that a read of the part `part` of it is: the variant alone of an enum with fields, else
    /// the whole.
    fn param_part(&self, param: DeclarationId, part: &[ReadStep]) -> ParamPart {
        if *part == [ReadStep::Variant] && self.holds_a_payload(param) { ParamPart::Variant } else { ParamPart::Whole }
    }

    /// Whether the param `param` is of an enum some variant of which has fields, an optional included.
    fn holds_a_payload(&self, param: DeclarationId) -> bool {
        let DeclarationKind::Param(data) = &self.design.declaration_data(param).kind else { return false };
        ConstEval::writes_a_payload_enum(self.design, self.types, data.value_type)
    }

    /// Whether `expression` reads what a variant carries: the whole value of a param of an enum with fields.
    fn reads_a_payload(&self, expression: BodyExpressionId) -> bool {
        self.of(expression).is_some_and(|params| params.iter().any(|(param, part)| part == ParamPart::Whole && self.holds_a_payload(param)))
    }

    /// Adds the params the part `part` of `expr` (the whole where it is empty) reads to `params`; `false` when it reads anything else.
    /// `depth` is how many of the placements the expression is written beneath.
    fn collect(&self, expr: BodyExpressionId, part: &[ReadStep], depth: usize, params: &mut ParamParts) -> bool {
        // a block that only yields its value (`{ m }`) reads what the value reads
        let expr = self.design.same_value(expr);
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(_) => true,
            // the bounds of a generation range, or of the range an array length is
            BodyExpressionKind::Range { low: lo, high: hi, .. } => lo.iter().chain(hi.iter()).all(|bound| self.collect(*bound, &[], depth, params)),
            BodyExpressionKind::Parenthesized(inner) => self.collect(*inner, part, depth, params),
            BodyExpressionKind::Cast { expression: inner, .. } | BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg | SyntaxUnaryOperator::Not, expression: inner } => self.collect(*inner, &[], depth, params),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } => self.collect(*lhs, &[], depth, params) && self.collect(*rhs, &[], depth, params),
            // a `match` over params and constants: the scrutinee, each guard and each arm read params only (SM-09)
            BodyExpressionKind::Match { scrutinee, arms } => self.collect_match((*scrutinee, arms), part, depth, params),
            // an `if` that gives a value reads what its condition and the value of each branch read
            BodyExpressionKind::If { condition, then, else_: Some(other) } => {
                let holds = self.decisions(depth).and_then(|(decisions, bindings)| decisions.holds(*condition, bindings));
                let then_value = || {
                    let [only] = then.statements.as_slice() else { return None };
                    match &self.design.statement_node(*only).kind {
                        BodyStatementKind::Expression { expression, semi: false } => Some(*expression),
                        _ => None,
                    }
                };
                self.collect(*condition, &[], depth, params)
                    && (holds == Some(false) || then_value().is_some_and(|value| self.collect(value, part, depth, params)))
                    && (holds == Some(true) || self.collect(*other, part, depth, params))
            }
            BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Call { .. } if self.types.method(expr).is_some() => self.design.called_operands(expr).into_iter().all(|operand| self.collect(operand, &[], depth, params)),
            // a call of a function whose body reads nothing but its arguments is a value of what it reads of them (§11 rule 3):
            // `rsw.is_some()` runs `std`'s `Option::is_some`, a function like any other (C148)
            BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Call { .. } if let Some(function) = self.functions.pure_callee(expr) => {
                let operands = self.design.called_operands(expr);
                let parts = match self.decisions(depth) {
                    Some((decisions, bindings)) => self.functions.parts_chosen(function, &operands.iter().map(|operand| decisions.value(*operand, bindings)).collect::<Vec<_>>(), decisions),
                    None => (0..operands.len()).map(|position| self.functions.parts_read(function, position)).collect(),
                };
                operands.into_iter().zip(parts).all(|(operand, parts)| parts.iter().all(|read| self.collect(operand, read, depth, params)))
            }
            // a composite as it is written: the field that is read, or every one
            BodyExpressionKind::Struct { fields, class, .. } if !matches!(class, crate::pom::StructClass::Template(_)) => match part.split_first() {
                Some((ReadStep::Field(name), inner)) => fields.iter().find(|field| field.name.text == *name).is_some_and(|field| self.collect(field.value, inner, depth, params)),
                Some((ReadStep::Variant, _)) | None => fields.iter().all(|field| self.collect(field.value, &[], depth, params)),
            },
            BodyExpressionKind::Path(path) => self.collect_path(*path, part, depth, params),
            BodyExpressionKind::Field { expression: whole, name, resolution } => match self.item_of_instance(*resolution) {
                Some((item, true)) => {
                    params.add(item, self.param_part(item, part));
                    true
                }
                Some((item, false)) => self.collect_let(item, part, 0, params),
                None => {
                    let read: Vec<ReadStep> = std::iter::once(ReadStep::Field(name.text.clone())).chain(part.iter().cloned()).collect();
                    self.collect(*whole, &read, depth, params)
                }
            },
            _ => false,
        }
    }

    /// The params a path reads, of the part `part` of what it names.
    fn collect_path(&self, path: crate::pom::PathId, part: &[ReadStep], depth: usize, params: &mut ParamParts) -> bool {
        match self.design.path_node(path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(decl)) => match &self.design.declaration_data(decl).kind {
                // a param of a placed callee is a constant of its frame, not a read of the body
                DeclarationKind::Param(_) => {
                    if depth == 0 {
                        params.add(decl, self.param_part(decl, part));
                    }
                    true
                }
                DeclarationKind::Const(_) | DeclarationKind::Variant(_) => true,
                // the variable of a generation `for` is a constant of each iteration (§8.2.23), no param of the body
                DeclarationKind::Binding(binding) if binding.origin == crate::pom::BindingOrigin::GenerationFor => true,
                // a const parameter is a constant of the instance being elaborated (`if N > 2 { .. }`, §8.3.14)
                DeclarationKind::GenericParam(_) => self.known.is_some(),
                // a name of a taken arm (`Some(n) => ..`) is the constant its pattern bound, one of a `let` reads what its value reads
                DeclarationKind::Binding(_) => self.known.is_some_and(|known| known.get(decl).is_some()) || self.collect_let(decl, part, depth, params),
                DeclarationKind::Port(_) => self.collect_input(decl, part, depth, params),
                _ => false,
            },
            _ => false,
        }
    }

    /// The params a `match` reads: those of its scrutinee and of the arms it may take.
    fn collect_match(&self, (scrutinee, arms): (BodyExpressionId, &[BodyArm]), part: &[ReadStep], depth: usize, params: &mut ParamParts) -> bool {
        let taken = self.decisions(depth).and_then(|(decisions, bindings)| decisions.taken(scrutinee, arms, bindings));
        self.collect(scrutinee, &self.functions.scrutinee_part(arms), depth, params)
            && arms.iter().enumerate().filter(|(position, _)| taken.is_none_or(|taken| *position <= taken)).all(|(position, arm)| {
                arm.guard.is_none_or(|guard| self.collect(guard, &[], depth, params)) && (taken.is_some_and(|taken| position != taken) || self.collect(arm.body, part, depth, params))
            })
    }

    /// The param (`true`) or the `let` (`false`) of an instance that a field read resolved to `resolution` is, where the reader reads
    /// through instances.
    fn item_of_instance(&self, resolution: PomResolution) -> Option<(DeclarationId, bool)> {
        let item = resolution.declaration().filter(|_| self.through_instances)?;
        match self.design.declaration_data(item).kind {
            DeclarationKind::Param(_) => Some((item, true)),
            DeclarationKind::Binding(_) => Some((item, false)),
            _ => None,
        }
    }

    /// Adds the params the part `part` of the `let` name `binding` reads; `false` when it reads anything else, or when `binding` is no
    /// name of a `let` this reader follows.
    fn collect_let(&self, binding: DeclarationId, part: &[ReadStep], depth: usize, params: &mut ParamParts) -> bool {
        let asked = LetPart { binding, part: part.to_vec(), depth };
        if let Some(known) = self.read_lets.borrow().get(&asked) {
            if let Some(known) = known {
                params.add_all(known);
            }
            return known.is_some();
        }
        let Some((value, inner)) = self.let_value(binding, part) else { return false };
        if self.open_lets.borrow().contains(&binding) {
            return false;
        }
        self.open_lets.borrow_mut().push(binding);
        let mut read = ParamParts::default();
        let reads_params_alone = self.collect(value, inner, depth, &mut read);
        self.open_lets.borrow_mut().pop();
        params.add_all(&read);
        self.read_lets.borrow_mut().insert(asked, reads_params_alone.then_some(read));
        reads_params_alone
    }

    /// The expressions of the condition `condition` whose values params alone give and that decide it: itself when it reads params
    /// alone, else those of the operands of its `&&`, `||` and `!`, through every `let` nothing assigns. An operand of `&&` or `||`
    /// that reads what a variant carries decides nothing ([`Self::reads_a_payload`]).
    fn deciding_parts(&self, condition: BodyExpressionId) -> Vec<BodyExpressionId> {
        if self.of(condition).is_some() {
            return vec![condition];
        }
        match &self.design.expression_node(condition).kind {
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Not, expression: inner } => self.deciding_parts(*inner),
            BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left, right } => crate::stack::Stack::deep(|| [*left, *right].into_iter().flat_map(|operand| self.deciding_parts(operand)).filter(|part| !self.reads_a_payload(*part)).collect()),
            BodyExpressionKind::Path(_) => {
                let value = self.design.path_declaration(condition).filter(|binding| !self.types.is_assigned(*binding)).and_then(|binding| self.let_value(binding, &[]));
                value.map_or_else(Vec::new, |(value, _)| crate::stack::Stack::deep(|| self.deciding_parts(value)))
            }
            _ => Vec::new(),
        }
    }

    /// The expression the `let` name `binding` is computed from and the part of it that `part` of the name is: of a `let` of a module's
    /// body, and of one of an `analog` block that nothing assigns. A name that a pattern takes out of its value reads the whole value.
    fn let_value<'p>(&self, binding: DeclarationId, part: &'p [ReadStep]) -> Option<(BodyExpressionId, &'p [ReadStep])> {
        if let Some(source) = ConstEval::body_let_source(self.design, binding) {
            return Some((source, if ConstEval::taken_from(self.design, binding).is_some() { &[] } else { part }));
        }
        let statement = self.design.let_statement(binding)?;
        self.design.analog_block_statements(self.design.statement_node(statement).owner)?;
        let BodyStatementKind::Let { initial_value: Some(value), .. } = self.design.statement_node(statement).kind else { return None };
        let whole = self.design.single_name_let(statement).is_some();
        (!self.types.is_assigned(binding)).then_some((value, if whole { part } else { &[] }))
    }

    /// Adds the params the part `part` of the caller's argument for the value input `input` reads; `false` when
    /// `input` is no value input of the placement the expression is beneath.
    fn collect_input(&self, input: DeclarationId, part: &[ReadStep], depth: usize, params: &mut ParamParts) -> bool {
        if !self.is_operand(input) {
            return false;
        }
        // the reader asks what the code of the operator itself reads: its own operand (`operator_folds_operand`)
        if depth == 0 {
            params.add(input, ParamPart::Whole);
            return true;
        }
        let call = self.placements[depth - 1];
        let Some(crate::types::Callee::Module(callee)) = self.types.callee(call) else { return false };
        let ports = self.design.declaration_data(callee).children.iter().filter(|c| matches!(self.design.declaration_data(**c).kind, DeclarationKind::Port(_)));
        let Some(position) = ports.into_iter().position(|c| *c == input) else { return false };
        let BodyExpressionKind::Call { arguments: args, .. } = &self.design.expression_node(call).kind else { return false };
        let Some(argument) = args.get(position) else { return false };
        self.through_input.set(true);
        self.collect(argument.value, part, depth - 1, params)
    }
}

/// One contribution of a module's `analog` blocks as written: the two ends of its branch (`None`
/// is ground, the pair is sorted), its quantity, and the `if` and `match` conditions that enclose
/// it, outermost first.
pub(in crate::elaboration) struct WrittenContribution {
    pub(in crate::elaboration) ends: [Option<DeclarationId>; 2],
    pub(in crate::elaboration) quantity: crate::pom::ProbeRole,
    pub(in crate::elaboration) conditions: Vec<BodyExpressionId>,
    /// The right side of the contribution.
    pub(in crate::elaboration) right: BodyExpressionId,
    /// The placements, outermost first, of the hoisted frame the contribution is written in (the
    /// conditions and the right side are read there); empty for the module's own.
    pub(in crate::elaboration) placements: Vec<BodyExpressionId>,
}

/// The walk that lists the contributions of statements with the conditions around them.
struct ContributionWalk<'e, 'd, 't> {
    elaboration: &'e mut Elaboration<'d, 't>,
    /// The key params the walk folds conditions over; none folds nothing.
    keys: Bindings,
    conditions: Vec<BodyExpressionId>,
    found: Vec<WrittenContribution>,
    /// The placements the walk is beneath: empty in the module's own `analog` blocks.
    placements: Vec<BodyExpressionId>,
    /// The names the patterns of the arms around the walk bind, each with its constant.
    names: Bindings,
}

impl ContributionWalk<'_, '_, '_> {
    /// The contributions of the `analog` blocks of `module`, then of every module it hoists, each
    /// beneath its placement.
    fn module(&mut self, module: DeclarationId) {
        let DeclarationKind::Module(data) = &self.elaboration.state.design.declaration_data(module).kind else { return };
        let (blocks, calls) = (data.behaviors.clone(), self.elaboration.state.types.instances_of(module));
        for block in blocks {
            if let DeclarationKind::Behavior(behavior) = &self.elaboration.state.design.declaration_data(block).kind.clone()
                && behavior.kind == crate::pom::BehaviorKind::Analog
            {
                self.statements(&behavior.body);
            }
        }
        // beneath a placement the walk holds no params of the frame: only a condition over constants is reduced there
        let bindings = if self.placements.is_empty() { self.keys.clone() } else { Bindings::new() };
        let pruned = self.elaboration.structure().reduced_choices(module, &bindings).pruned;
        for call in calls {
            if pruned.contains(&call) {
                continue;
            }
            let Some(callee) = self.elaboration.structure().hoisted_callee(call) else { continue };
            // a module that places itself is walked once: what stops it is an argument of each instance (`endless_recursion`)
            if self.placements.iter().any(|p| self.elaboration.structure().hoisted_callee(*p) == Some(callee)) {
                continue;
            }
            self.placements.push(call);
            // the generic arguments of the body are not the callee's, which may be the same module: none is known there
            let arguments = self.elaboration.state.constants.set_substitution(crate::types::Substitution::new());
            self.module(callee);
            self.elaboration.state.constants.set_substitution(arguments);
            self.placements.pop();
        }
    }

    /// The arm a condition that chooses structure takes where the walk stands (`choices.rs`).
    fn reduced_arm(&mut self, choice: BodyExpressionId) -> Option<ReducedArm> {
        let bindings = if self.placements.is_empty() { self.keys.overlaid(&self.names) } else { self.names.clone() };
        self.elaboration.structure().reduced_arm(&bindings, choice)
    }

    /// Walks the arm `body` of a choice with the names of `arm` known.
    fn within_arm(&mut self, arm: &ReducedArm, body: impl FnOnce(&mut Self)) {
        let known = self.names.overlaid(&arm.names);
        let outer = std::mem::replace(&mut self.names, known);
        body(self);
        self.names = outer;
    }

    /// The contributions among `stmts` and what they hold, in source order.
    fn statements(&mut self, stmts: &[BodyStatementId]) {
        for stmt in stmts {
            match self.elaboration.state.design.statement_node(*stmt).kind.clone() {
                BodyStatementKind::Contribution { left: lhs, right: rhs } => self.contribution(lhs, rhs),
                BodyStatementKind::Expression { expression: expr, .. } => self.expression(expr),
                BodyStatementKind::Let { initial_value: Some(init), .. } => self.expression(init),
                _ => {}
            }
        }
    }

    /// The contributions inside `expr`: in a block, an `if` or a `match` it is.
    fn expression(&mut self, expr: BodyExpressionId) {
        crate::stack::Stack::deep(|| match self.elaboration.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.expression(inner),
            BodyExpressionKind::Block(block) => self.statements(&block.statements),
            // A condition over the key params folds: only the arm it selects is written (`lower.rs`).
            BodyExpressionKind::If { condition: cond, then, else_ } => match self.elaboration.structure().folded_condition(&self.keys, &self.placements, cond).map(|holds| ReducedArm::at(usize::from(!holds))).or_else(|| self.reduced_arm(expr)) {
                Some(arm) if arm.position == 0 => self.within_arm(&arm, |walk| walk.statements(&then.statements)),
                Some(_) => {
                    if let Some(otherwise) = else_ {
                        self.expression(otherwise);
                    }
                }
                None => {
                    self.conditions.push(cond);
                    self.statements(&then.statements);
                    if let Some(otherwise) = else_ {
                        self.expression(otherwise);
                    }
                    self.conditions.pop();
                }
            },
            // A scrutinee over the key params folds like an `if` condition (§11 rule 3): only the
            // arm it selects is written.
            BodyExpressionKind::Match { scrutinee, arms } => match self.elaboration.structure().folded_arm(&self.keys, &self.placements, scrutinee, &arms).or_else(|| self.reduced_arm(expr)) {
                Some(arm) => self.within_arm(&arm, |walk| walk.expression(arms[arm.position].body)),
                None => {
                    if FunctionReads::new(self.elaboration.state.design, self.elaboration.state.types).matches_the_variant_alone(&arms) {
                        self.elaboration.state.structure.keys.variant_read_scrutinee.insert(scrutinee);
                    }
                    self.conditions.push(scrutinee);
                    for arm in arms {
                        self.expression(arm.body);
                    }
                    self.conditions.pop();
                }
            },
            // A loop that contributes is unrolled (`unroll.rs`): its contributions are written once,
            // whatever the trip count, and the kind of a branch does not depend on it.
            BodyExpressionKind::For { body, .. } | BodyExpressionKind::While { body, .. } | BodyExpressionKind::Loop { body } => self.statements(&body.statements),
            _ => {}
        });
    }

    /// Records the contribution whose left side is `lhs`, when it names a probe of one or two nodes.
    fn contribution(&mut self, lhs: BodyExpressionId, rhs: BodyExpressionId) {
        let design = self.elaboration.state.design;
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &design.expression_node(lhs).kind else { return };
        let Some(quantity) = self.elaboration.quantity_role(*callee) else { return };
        let mut ends: Vec<Option<DeclarationId>> = Vec::new();
        for arg in args {
            let Some(end) = self.elaboration.structure().terminal_in(arg.value, &self.placements) else { return };
            ends.push(end);
        }
        let mut ends = match ends[..] {
            [a] => [a, None],
            [a, b] => [a, b],
            _ => return,
        };
        ends.sort();
        self.found.push(WrittenContribution { ends, quantity, conditions: self.conditions.clone(), right: rhs, placements: self.placements.clone() });
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The node `arg` names as an end of a branch: `Some(None)` for ground, `Some(Some(decl))` for
    /// a port or a signal, `None` for anything else.
    pub(super) fn terminal_declaration(&self, arg: BodyExpressionId) -> Option<Option<DeclarationId>> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(arg).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution)? {
            PomResolution::Declaration(decl) => matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)).then_some(Some(decl)),
            PomResolution::Ground => Some(None),
            _ => None,
        }
    }

    /// The params of `module`, in declaration order.
    pub(super) fn params_of(&self, module: DeclarationId) -> Vec<DeclarationId> {
        self.state.design.written_params(module).to_vec()
    }

    /// The contributions `module` writes in its `analog` blocks and `analog` blocks of the modules it
    /// hoists (a module with a value input or a result), with the conditions that enclose each; a
    /// condition over the key params `keys` folds and is not one of them.
    pub(in crate::elaboration) fn written_contributions(&mut self, module: DeclarationId, keys: &Bindings) -> Vec<WrittenContribution> {
        let mut walk = ContributionWalk { elaboration: self, keys: keys.clone(), conditions: Vec::new(), found: Vec::new(), placements: Vec::new(), names: Bindings::new() };
        walk.module(module);
        walk.found
    }

    /// The node `arg` names as an end of a branch written in the frame `placements` lead to, read
    /// as the body's own module has it: a node port of a placed callee is the node its argument
    /// names, one level up. `None` for a node the callee owns, or anything but a node.
    pub(super) fn terminal_in(&self, arg: BodyExpressionId, placements: &[BodyExpressionId]) -> Option<Option<DeclarationId>> {
        let Some(decl) = self.terminal_declaration(arg)? else { return Some(None) };
        let [outer @ .., call] = placements else { return Some(Some(decl)) };
        let Some(crate::types::Callee::Module(callee)) = self.state.types.callee(*call) else { return None };
        let ports = self.state.design.declaration_data(callee).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::Port(_)));
        let position = ports.into_iter().position(|c| *c == decl)?;
        let BodyExpressionKind::Call { arguments: args, .. } = &self.state.design.expression_node(*call).kind else { return None };
        self.terminal_in(args.get(position)?.value, outer)
    }

    /// The contributions of `module` to a branch that has a potential contribution among them.
    fn potential_capable_contributions(&mut self, module: DeclarationId) -> Vec<WrittenContribution> {
        let found = self.written_contributions(module, &Bindings::new());
        let potential: Vec<[Option<DeclarationId>; 2]> = found.iter().filter(|c| c.quantity == crate::pom::ProbeRole::Potential).map(|c| c.ends).collect();
        found.into_iter().filter(|c| potential.contains(&c.ends)).collect()
    }

    /// A param of an elaboration-value type is structural: a param of module type (§8.4.6: its template selects what is
    /// placed) and a `str` param (§8.1.19: its text is fixed at elaboration). Every reached module has such keys, a
    /// generic module's too: each instance of it is one body per template (`modules` holds the generic ones).
    pub(in crate::elaboration) fn classify_module_param_keys(&mut self, modules: &[DeclarationId]) {
        for module in modules {
            for param in self.params_of(*module) {
                if self.is_template_param(param) || self.is_text_param(param) {
                    self.record_key(*module, param, ParamPart::Whole);
                }
            }
        }
    }

    /// Classifies the key params of `modules` (the reached modules with a body) and, for what elaboration folds, of
    /// `with_generic` (the same and the generic ones, each instance of which is a body): see the module documentation. Run once,
    /// before any body is lowered.
    pub(in crate::elaboration) fn classify_key_params(&mut self, modules: &[DeclarationId], with_generic: &[DeclarationId]) {
        // A param the checker found structural by the position table (Appendix B.2.1), or read by the head of a placement through a
        // template, is a key of its module: the checker is the one reader of those positions.
        for module in with_generic {
            for param in self.params_of(*module) {
                let folded = self.state.types.is_folded_with_a_template(param);
                if self.state.types.is_structural_param(param) || folded {
                    let part = if self.state.types.is_variant_structural_param(param) && !folded { ParamPart::Variant } else { ParamPart::Whole };
                    self.record_key(*module, param, part);
                }
            }
        }
        for module in modules {
            for contribution in self.potential_capable_contributions(*module) {
                let written_here = contribution.placements.is_empty();
                // of a condition that reads more than params, the operands that read params alone can decide it
                let parts: Vec<BodyExpressionId> = contribution.conditions.iter().flat_map(|condition| StructuralParamReads::within(self.state.design, self.state.types, &contribution.placements).through_instances().deciding_parts(*condition)).collect();
                for condition in &parts {
                    if written_here {
                        self.state.structure.keys.conditions.entry(*module).or_default().push(*condition);
                    }
                    let taken: &[ReadStep] = if self.state.structure.keys.variant_read_scrutinee.contains(condition) { &[ReadStep::Variant] } else { &[] };
                    let read = StructuralParamReads::within(self.state.design, self.state.types, &contribution.placements).through_instances().of_part(*condition, taken);
                    for (param, part) in read.iter().flat_map(ParamParts::iter) {
                        // a param of an instance is a key of another module, whatever the arms of this one choose
                        let own = self.module_around(param) == Some(*module);
                        self.state.structure.keys.reads_conditions = written_here && own;
                        self.add_key(*module, param, part);
                        self.state.structure.keys.reads_conditions = false;
                    }
                }
            }
        }
        // Whether a param is given decides what of a reaction exists, as it decides a branch (§8.1.2): of the conditions of its
        // reactions only the variants are read so, a value read there staying one of the run.
        for module in modules {
            for param in self.variants_a_reaction_decides_by(*module) {
                self.add_key(*module, param, ParamPart::Variant);
            }
        }
        // A param read by the range of an `analog` loop that is unrolled is structural too: each iteration is lowered at elaboration (§11 rule 12).
        for module in modules {
            let mut read = Vec::new();
            for (low, high) in self.analog().unrolled_loop_ranges(*module) {
                self.collect_params(low, &mut read);
                self.collect_params(high, &mut read);
            }
            for param in read {
                self.add_key(*module, param, ParamPart::Whole);
            }
        }
        // A param that a position which needs a constant reads through an instance (`g.n`) is structural in the module of `g` (§8.1.2). A
        // read anywhere else fixes nothing: the reader takes the value of a literal or a default (`reach/frozen_params.rs`) and reads
        // any other in place (`reach/placement_params.rs`).
        for module in with_generic {
            for param in self.params_of(*module) {
                if self.state.types.is_read_through_an_instance(param) {
                    self.add_key(*module, param, ParamPart::Whole);
                }
            }
        }
        self.add_keys_that_feed_keys(with_generic);
        // A param read by the initial value of a node or a carrier is a key and is not structural (§8.1.2): the body folds it there. What
        // was found so far is structural, whatever initial value reads it too. A function value is fixed at elaboration (§8.1.19).
        self.state.structure.keys.reads_initial_values = true;
        for module in with_generic {
            for param in self.params_read_by_initial_values(*module) {
                self.add_key(*module, param, ParamPart::Whole);
            }
        }
        self.add_keys_that_feed_keys(with_generic);
        self.state.structure.keys.reads_initial_values = false;
        let functions: Vec<DeclarationId> = self.state.structure.keys.initial.iter().copied().filter(|param| self.is_module_param(*param)).collect();
        for function in functions {
            self.state.structure.keys.initial.remove(&function);
        }
    }

    /// The params of `module` whose variant alone a condition of one of its reactions reads and may be decided by.
    fn variants_a_reaction_decides_by(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let in_a_reaction = |mut owner: DeclarationId| loop {
            match &design.declaration_data(owner).kind {
                DeclarationKind::Reaction(_) => return true,
                _ => match design.declaration_data(owner).parent {
                    Some(parent) => owner = parent,
                    None => return false,
                },
            }
        };
        let functions = FunctionReads::new(design, self.state.types);
        let reads = StructuralParamReads::new(design, self.state.types);
        let mut found = Vec::new();
        for expression in self.module_expressions(module) {
            let node = design.expression_node(expression);
            if !in_a_reaction(node.owner) {
                continue;
            }
            let operands: Vec<Option<ParamParts>> = match &node.kind {
                BodyExpressionKind::If { condition, .. } => reads.deciding_parts(*condition).into_iter().map(|part| reads.of(part)).collect(),
                BodyExpressionKind::Match { scrutinee, arms } if functions.matches_the_variant_alone(arms) => vec![reads.of_part(*scrutinee, &[ReadStep::Variant])],
                _ => Vec::new(),
            };
            for read in operands {
                for (param, part) in read.iter().flat_map(ParamParts::iter) {
                    if part == ParamPart::Variant && self.module_around(param) == Some(module) {
                        found.push(param);
                    }
                }
            }
        }
        found
    }

    /// Adds the params read by the value a placement gives a key param of its child, or by the default of a key param, to the keys,
    /// through any number of placements: each can make the other, and a kind of key only elaboration finds (a branch's kind, a trip
    /// count) has a default like any other.
    fn add_keys_that_feed_keys(&mut self, with_generic: &[DeclarationId]) {
        // A param read by the value a placement gives a key param of its child is a key too. A module is reached after one that places
        // it, so the last ones first: a chain of modules that hand a param down settles in one pass, whatever its length.
        let mut changed = true;
        while changed {
            changed = false;
            for module in with_generic.iter().rev() {
                for (_, param, part) in self.params_that_feed_key_params(*module) {
                    changed |= self.add_key(*module, param, part);
                }
                for param in self.params_read_by_the_defaults_of_keys(*module) {
                    changed |= self.add_key(*module, param, ParamPart::Whole);
                }
            }
        }
    }

    /// Records `param`, which code of `module` reads, as a key of the module that declares it: `module`, or the one of an instance it is
    /// read through. `true` when it was not one. An operator read through an instance has no body to key: it is lowered in its placer's.
    fn add_key(&mut self, module: DeclarationId, param: DeclarationId, part: ParamPart) -> bool {
        let owner = match self.state.design.declaration_data(param).kind {
            DeclarationKind::Param(_) => self.module_around(param).unwrap_or(module),
            _ => module,
        };
        if owner != module && self.state.design.declares_result(owner) {
            return false;
        }
        self.record_key(owner, param, part)
    }

    /// [`KeyParams::add`] of a param of `module`.
    fn record_key(&mut self, module: DeclarationId, param: DeclarationId, part: ParamPart) -> bool {
        let design = self.state.design;
        self.state.structure.keys.add(design, module, param, part)
    }

    /// The params of `module` that the default of one of its key params reads: that default is folded at elaboration, so
    /// they are fixed with it. A read of the param itself or of a later one is `E0321` (`body.rs`), and fixes nothing.
    fn params_read_by_the_defaults_of_keys(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let order = self.params_of(module);
        let mut found = Vec::new();
        for (position, key) in order.iter().enumerate().filter(|(_, param)| self.state.structure.keys.is_key(module, **param)) {
            let DeclarationKind::Param(declared) = &self.state.design.declaration_data(*key).kind else { continue };
            let Some(default) = declared.default else { continue };
            let keys = &self.state.structure.keys;
            found.extend(self.params_a_fold_reads(default).into_iter().filter(|read| order[..position].contains(read) && keys.takes_more_of(module, *read)));
        }
        found
    }

    /// The operands of the operator `module` that an `Option` given to a core module reads (`limit(x, f, m)`): whether the optional
    /// input is present shapes the site the body lowers, so each placement folds its own value. The params it reads are structural by
    /// the checker (a choice of structure, §8.1.2); an operand is no param, so it is read here.
    fn operands_read_by_optional_inputs(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        let mut owners = BTreeSet::new();
        let mut pending: Vec<DeclarationId> = std::iter::once(module).chain(data.behaviors.iter().copied()).collect();
        while let Some(decl) = pending.pop() {
            if owners.insert(decl) {
                pending.extend(self.state.design.declaration_data(decl).children.iter().copied());
            }
        }
        let mut found = Vec::new();
        for index in 0..self.state.design.expression_count() {
            let expr = BodyExpressionId(index as u32);
            let node = self.state.design.expression_node(expr);
            let (true, BodyExpressionKind::Call { arguments, .. }) = (owners.contains(&node.owner) && matches!(self.state.types.callee(expr), Some(crate::types::Callee::Core(_))), &node.kind) else { continue };
            for argument in arguments.iter().filter(|argument| self.typed(argument.value).is_some_and(|ty| ty.is_optional(self.state.design))) {
                self.collect_operands(argument.value, &mut found);
            }
        }
        found
    }

    /// Adds to `found` every value input `expr` reads anywhere (a condition, a scrutinee, an argument of a call), following a `let`
    /// it names to its value, each `let` once. A work list: a chain of `let`s is as long as the author writes it.
    fn collect_operands(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>) {
        let mut seen = BTreeSet::new();
        let mut pending = vec![expr];
        while let Some(expr) = pending.pop() {
            let node = self.state.design.expression_node(expr);
            // the first child is read next, so the operands are found in the order of the source
            pending.extend(crate::pom::BodyWalk::new(self.state.design).expression_children(&node.kind).into_iter().rev());
            let BodyExpressionKind::Path(path) = &node.kind else { continue };
            let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { continue };
            match &self.state.design.declaration_data(decl).kind {
                // an operand, which the placer's argument fixes
                DeclarationKind::Port(_) if StructuralParamReads::new(self.state.design, self.state.types).is_operand(decl) => found.push(decl),
                DeclarationKind::Let(_) | DeclarationKind::Binding(_) if seen.insert(decl) => pending.extend(self.body_let_source(decl)),
                _ => {}
            }
        }
    }

    /// Adds every param a node choice's condition `expr` reads to `found`, through the initializers of the `let`s it reads
    /// (`let s = sel; if s { .. }`), the values assigned to them and the conditions around those (`if k > 0.5 { s = !s; }`).
    /// A `let` is followed once: one that reads itself (`s = !s`, `{ s = !s; s }`) adds nothing new. A work list, as
    /// [`collect_operands`](Self::collect_operands).
    fn collect_choice_params(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>) {
        let mut followed = BTreeSet::new();
        let mut pending = self.lets_a_choice_reads(expr, found);
        while let Some(local) = pending.pop() {
            if !followed.insert(local) {
                continue;
            }
            let initial = self.body_let_source(local).or_else(|| self.let_initializer(local));
            let assigned = if self.state.types.is_assigned(local) { self.state.design.assignment_reads(local) } else { Vec::new() };
            let read: Vec<Vec<DeclarationId>> = initial.into_iter().chain(assigned).map(|value| self.lets_a_choice_reads(value, found)).collect();
            pending.extend(read.into_iter().rev().flatten());
        }
    }

    /// Adds every param `expr` reads itself to `found`, and gives the `let`s it reads, the last one first.
    fn lets_a_choice_reads(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>) -> Vec<DeclarationId> {
        self.collect_params(expr, found);
        let mut locals = self.state.design.bindings_read_in(expr);
        self.collect_instance_lets(expr, &mut locals);
        locals.reverse();
        locals
    }

    /// The params and the value inputs that decide the value of `expr`, one that elaboration folds, whatever its form: those read
    /// anywhere in it (a condition, an arm, a block, an argument of a call) and through every `let` it names.
    pub(super) fn params_a_fold_reads(&self, expr: BodyExpressionId) -> Vec<DeclarationId> {
        let mut found = Vec::new();
        self.collect_choice_params(expr, &mut found);
        self.collect_operands(expr, &mut found);
        found
    }

    /// Adds every `let` that `expr` reads through an instance (`g.n`) to `found`.
    fn collect_instance_lets(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>) {
        let kind = &self.state.design.expression_node(expr).kind;
        if let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = kind
            && matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Binding(_))
        {
            found.push(*item);
        }
        for child in crate::pom::BodyWalk::new(self.state.design).expression_children(kind) {
            self.collect_instance_lets(child, found);
        }
    }

    /// Adds every param `expr` reads, through an instance (`g.n`) included, whatever else it reads, to `found`.
    pub(super) fn collect_params(&self, expr: BodyExpressionId, found: &mut Vec<DeclarationId>) {
        let node = self.state.design.expression_node(expr);
        if let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
            && matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_))
        {
            found.push(decl);
        }
        if let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = &node.kind
            && matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Param(_))
        {
            found.push(*item);
        }
        for child in crate::pom::BodyWalk::new(self.state.design).expression_children(&node.kind) {
            self.collect_params(child, found);
        }
    }

    /// The params of `module` that the initial value of one of its nodes or carriers reads (`signal a:
    /// Electrical = v0`, a port's default).
    fn params_read_by_initial_values(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let mut found = Vec::new();
        // the items of the body, and the ones its generation declares (SM-09: `signal s = k * base` inside a `for`)
        let mut pending: Vec<DeclarationId> = self.state.design.declaration_data(module).children.clone();
        while let Some(child) = pending.pop() {
            let item = self.state.design.declaration_data(child);
            let init = match &item.kind {
                DeclarationKind::Signal(s) => s.initial_value,
                DeclarationKind::Port(p) if self.state.types.carrier(child).is_some() => p.default,
                DeclarationKind::Generation(_) => {
                    pending.extend(item.children.iter().copied());
                    None
                }
                _ => None,
            };
            if let Some(value) = init {
                found.extend(self.params_a_fold_reads(value));
            }
        }
        found
    }

    /// Whether the operator `module` folds its operand `input` at elaboration: the initial value of one of
    /// its nodes or carriers reads it, or it gives it to an operand of an operator it places that is folded the same way. An
    /// operator that folds an operand has each argument given to it read as a constant, so the params the argument reads are
    /// structural in the placer, or keys for its initial values alone when only an initial value folds the operand, which is asked once
    /// the initial values are classified. `visited` are the modules being asked, so a placement cycle ends.
    fn operator_folds_operand(&self, module: DeclarationId, input: DeclarationId, visited: &mut Vec<DeclarationId>) -> bool {
        if !self.state.design.declares_result(module) || visited.contains(&module) {
            return false;
        }
        let reads_initial_values = self.state.structure.keys.reads_initial_values;
        if (reads_initial_values && self.params_read_by_initial_values(module).contains(&input)) || self.operands_read_by_optional_inputs(module).contains(&input) {
            return true;
        }
        visited.push(module);
        let folded = self.state.types.instances_of(module).iter().any(|call| {
            let Some(crate::types::Callee::Module(inner)) = self.state.types.callee(*call) else { return false };
            let BodyExpressionKind::Call { arguments, .. } = &self.state.design.expression_node(*call).kind else { return false };
            let ports = self.state.design.declaration_data(inner).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::Port(_)));
            ports.zip(arguments).any(|(port, argument)| {
                self.params_a_fold_reads(argument.value).contains(&input) && self.operator_folds_operand(inner, *port, visited)
            })
        });
        visited.pop();
        folded
    }

    /// The params of `module` read by a value `module` gives to a key param of a module it
    /// places, as (the placed module, the param of `module`, the part of it the key needs).
    fn params_that_feed_key_params(&self, module: DeclarationId) -> Vec<(DeclarationId, DeclarationId, ParamPart)> {
        self.params_that_feed_keys_within(module, &mut Vec::new())
    }

    /// The params of the operator `module` that decide the body of an instance it places (§8.3: a child of an operator is a child of
    /// the body that holds it, which is lowered once for each value of them): those a value it gives a key param reads, and those the
    /// default of one of them reads; and, once the initial values are classified, those its own initial values read, which the body
    /// that holds it folds. `visited` are the operators being asked, so a placement cycle ends.
    fn operator_keys(&self, module: DeclarationId, visited: &mut Vec<DeclarationId>) -> BTreeSet<DeclarationId> {
        if visited.contains(&module) {
            return BTreeSet::new();
        }
        visited.push(module);
        let mut keys: Vec<DeclarationId> = self.params_that_feed_keys_within(module, visited).into_iter().map(|(_, param, _)| param).collect();
        visited.pop();
        if self.state.structure.keys.reads_initial_values {
            keys.extend(self.params_read_by_initial_values(module));
        }
        let mut known: BTreeSet<DeclarationId> = keys.iter().copied().collect();
        let mut next = 0;
        while let Some(key) = keys.get(next).copied() {
            next += 1;
            let DeclarationKind::Param(declared) = &self.state.design.declaration_data(key).kind else { continue };
            let Some(default) = declared.default else { continue };
            let read = StructuralParamReads::new(self.state.design, self.state.types).of(default);
            for (read, _) in read.iter().flat_map(ParamParts::iter) {
                if known.insert(read) {
                    keys.push(read);
                }
            }
        }
        known
    }

    /// Whether `expression` writes out the variant of the value it gives: `None`, `Some(x)`, a variant of any enum, with
    /// its fields or without.
    fn writes_a_variant(&self, expression: BodyExpressionId) -> bool {
        let design = self.state.design;
        let at = design.same_value(expression);
        let named = match &design.expression_node(at).kind {
            BodyExpressionKind::Call { callee, .. } => design.path_declaration(*callee),
            BodyExpressionKind::Struct { .. } | BodyExpressionKind::Path(_) => design.path_declaration(at),
            _ => None,
        };
        named.is_some_and(|named| matches!(design.declaration_data(named).kind, DeclarationKind::Variant(_)))
    }

    /// The param `expression` names and nothing else, when it does.
    fn param_named_by(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let design = self.state.design;
        let named = design.path_declaration(design.same_value(expression))?;
        matches!(design.declaration_data(named).kind, DeclarationKind::Param(_)).then_some(named)
    }

    /// [`StructureLowering::params_that_feed_key_params`], `visited` the operators the question came through.
    fn params_that_feed_keys_within(&self, module: DeclarationId, visited: &mut Vec<DeclarationId>) -> Vec<(DeclarationId, DeclarationId, ParamPart)> {
        let mut out = Vec::new();
        for call in &self.state.types.instances_of(module) {
            let Some(crate::types::Callee::Module(child)) = self.state.types.callee(*call) else { continue };
            // an operand that an operator folds at elaboration is given by the argument at its port
            if let BodyExpressionKind::Call { arguments, .. } = &self.state.design.expression_node(*call).kind {
                let ports = self.state.design.declaration_data(child).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::Port(_)));
                for (port, argument) in ports.zip(arguments) {
                    if self.operator_folds_operand(child, *port, &mut Vec::new()) {
                        out.extend(self.params_a_fold_reads(argument.value).into_iter().map(|param| (child, param, ParamPart::Whole)));
                    }
                }
            }
            // an operator has no body of its own: what decides the bodies of its children is decided by the params it is given
            let operator = self.hoisted_callee(*call).map(|_| self.operator_keys(child, visited));
            for field in self.placement_fields(*call, child) {
                let PomResolution::Declaration(given) = field.resolution else { continue };
                if !operator.as_ref().map_or_else(|| self.state.structure.keys.is_key(child, given), |keys| keys.contains(&given)) {
                    continue;
                }
                // a template value (`cell: A { r: l }`, `cell: sized(l)`, `cell: if sel { A {} } else { K }`) is a const expression over
                // params (§8.4.6): every param it reads is structural, as for the head of a placement through a template
                // a closure captures by value: only what chooses which closure it is fixes structure (§8.1.19, `callables.rs`)
                if self.is_template_param(given) {
                    let mut read = Vec::new();
                    match self.typed(field.value) {
                        Some(crate::types::CheckedType::Fn(..)) => self.collect_callable_params(field.value, &mut read, &mut Vec::new()),
                        _ => self.collect_choice_params(field.value, &mut read),
                    }
                    out.extend(read.into_iter().map(|param| (child, param, ParamPart::Whole)));
                    continue;
                }
                // a child keyed by a variant alone needs the variant of what it is given, which a constructor writes out
                // and a param handed on as it is has as its own
                if operator.is_none() && self.state.structure.keys.is_variant(given) && !self.state.structure.keys.is_initial(given) {
                    if self.writes_a_variant(field.value) {
                        continue;
                    }
                    if let Some(passed) = self.param_named_by(field.value) {
                        out.push((child, passed, ParamPart::Variant));
                        continue;
                    }
                }
                out.extend(self.params_a_fold_reads(field.value).into_iter().map(|param| (child, param, ParamPart::Whole)));
            }
        }
        out
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The key of the body `module` gets under `multipliers` when its params hold `values`, for the instance `host` alone when there is
    /// one, and the id of that body:
    /// a module with no key param has its one body; a variant takes the next id the first time its
    /// values are asked for and is lowered by `lower_pending_bodies`. `None` when a key param has
    /// no value in `values`.
    pub(super) fn request_body(&mut self, module: DeclarationId, instance: Option<&FunctionInstance>, values: &Bindings, multipliers: &[Multiplier], host: Option<&str>) -> Option<(BodyKey, BodyId)> {
        let keys = self.state.structure.keys.of(module).to_vec();
        // a module with a result has no body of its own until it is asked for as the top of a design (`hoist.rs`)
        if keys.is_empty() && instance.is_none() && multipliers.is_empty() && host.is_none() && !self.state.design.declares_result(module) {
            return Some((BodyKey::unkeyed(module), self.state.structure.body_ids.get(&module).copied()?));
        }
        let key = BodyKey { host: host.map(str::to_string), ..self.body_key(module, instance, values, multipliers)? };
        let mut keyed = Bindings::new();
        for (param, _) in keys.iter().zip(&key.values).filter(|(_, text)| text.is_some()) {
            self.bind_key_from(&mut keyed, *param, values)?;
        }
        if let Some(id) = self.state.structure.body_variants.ids.get(&key) {
            return Some((key.clone(), *id));
        }
        self.admit_instance_depth(&key)?;
        let id = BodyId(self.state.structure.body_variants.next);
        self.state.structure.body_variants.next += 1;
        self.state.structure.body_variants.ids.insert(key.clone(), id);
        self.state.structure.body_variants.pending.push_back((key.clone(), keyed));
        Some((key, id))
    }

    /// The key of the body the instances of `module` share under `multipliers` when its params hold `values`. `None` when a key param has no value in `values`.
    pub(super) fn body_key(&mut self, module: DeclarationId, instance: Option<&FunctionInstance>, values: &Bindings, multipliers: &[Multiplier]) -> Option<BodyKey> {
        let unread = self.keys_of_arms_not_chosen(module, values);
        let keys = self.state.structure.keys.of(module).to_vec();
        let texts = keys.iter().map(|key| self.key_text_of(*key, values).map(|text| (!unread.contains(key)).then_some(text))).collect::<Option<Vec<_>>>()?;
        Some(BodyKey { module, instance: instance.cloned(), values: texts, multipliers: multipliers.to_vec(), host: None })
    }

    /// The key params of `module` that are so for its conditions alone and that no condition reads where the params hold `values`,
    /// of each `if` and `match` they decide the chosen arm alone (§11 rule 3): they are no keys of that body.
    fn keys_of_arms_not_chosen(&mut self, module: DeclarationId, values: &Bindings) -> BTreeSet<DeclarationId> {
        let state = &mut self.state;
        let keys = &state.structure.keys;
        let mut unread: BTreeSet<DeclarationId> = keys.of(module).iter().copied().filter(|param| keys.conditional.contains(&(module, *param))).collect();
        if unread.is_empty() {
            return unread;
        }
        let decisions = Evaluating::new(&mut state.constants);
        for condition in keys.conditions.get(&module).into_iter().flatten() {
            let reads = StructuralParamReads::new(state.design, state.types).through_instances().choosing(&decisions, values).of(*condition);
            for (param, _) in reads.iter().flat_map(ParamParts::iter) {
                unread.remove(&param);
            }
        }
        unread
    }

    /// Lowers every variant requested and not yet lowered, in id order; a variant may request
    /// more, which follow.
    pub(in crate::elaboration) fn lower_pending_bodies(&mut self) {
        while let Some((key, values, id)) = self.state.structure.body_variants.next_pending() {
            self.lower_body(key.module, &values, key, id);
        }
        self.resolve_reaches();
    }

    /// The plan of the body that `module` gets under `multipliers` when its params hold `values` (for the instance `host` alone when
    /// there is one), lowering the
    /// variant if nothing asked for it before (the top, or a binding of the host).
    pub(super) fn body_plan(&mut self, module: DeclarationId, instance: Option<&FunctionInstance>, values: &Bindings, multipliers: &[Multiplier], host: Option<&str>) -> Option<ModulePlan> {
        let (key, _) = self.request_body(module, instance, values, multipliers, host)?;
        self.lower_pending_bodies();
        self.state.structure.plans.get(&key).cloned()
    }

    /// The name of the body of `key`: the module's, then `~param=value` for each key param and `~copies=module` for each instance above
    /// it that stands for more than one copy, then `~at=path` for a body of one instance.
    pub(super) fn body_name(&self, key: &BodyKey) -> String {
        let name = match &key.instance {
            Some(instance) => instance.name(self),
            None => self.state.design.declaration_data(key.module).name.as_ref().map_or_else(String::new, |n| n.text.clone()),
        };
        if key.values.iter().all(Option::is_none) && key.multipliers.is_empty() && key.host.is_none() {
            return name;
        }
        let bound = self.state.structure.keys.of(key.module).iter().zip(&key.values).filter_map(|(param, value)| Some((param, value.as_ref()?)));
        let mut pairs: Vec<String> = bound.map(|(param, value)| format!("{}={value}", self.state.design.declaration_data(*param).name.as_ref().map_or("", |n| n.text.as_str()))).collect();
        pairs.extend(key.multipliers.iter().map(|above| {
            let module = above.instance.as_ref().map_or_else(|| self.written_name(above.module), |instance| instance.name(self));
            format!("copies={module}")
        }));
        pairs.extend(key.host.iter().map(|path| format!("at={path}")));
        format!("{name}~{}", pairs.join(","))
    }
}


impl StructureLowering<'_, '_, '_> {
    /// The value of the condition `cond`, written in the frame `placements` lead to, when it reads
    /// only the key params `keys` binds and constants (through the value inputs of the placements:
    /// the caller's arguments, which read key params only); `None` for any other condition, which is
    /// lowered as written.
    ///
    /// A condition whose value the key params decide whatever the rest holds is decided too: `p && s` where `p` is false, `p || s`
    /// where `p` is true, `p` on either side (§11 rule 3).
    pub(in crate::elaboration) fn folded_condition(&mut self, keys: &Bindings, placements: &[BodyExpressionId], cond: BodyExpressionId) -> Option<bool> {
        let whole = self.fold_bindings(keys, placements, (cond, &[])).and_then(|bindings| self.condition_over(&bindings, cond));
        whole.or_else(|| crate::stack::Stack::deep(|| self.decided_by_part(keys, placements, cond)))
    }

    /// The value the operands of `cond` that the key params decide give the whole of it, its other operands whatever they are.
    fn decided_by_part(&mut self, keys: &Bindings, placements: &[BodyExpressionId], cond: BodyExpressionId) -> Option<bool> {
        if keys.is_empty() {
            return None;
        }
        let design = self.state.design;
        match &design.expression_node(cond).kind {
            BodyExpressionKind::Parenthesized(inner) => self.folded_condition(keys, placements, *inner),
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Not, expression } if self.state.types.callee(cond).is_none() => self.folded_condition(keys, placements, *expression).map(|holds| !holds),
            BodyExpressionKind::Binary { op: op @ (BinaryOperator::And | BinaryOperator::Or), left, right } if self.state.types.callee(cond).is_none() => {
                let (op, left, right) = (*op, *left, *right);
                // the value of one operand that is the value of the whole
                let deciding = op == BinaryOperator::Or;
                let first = self.folded_condition(keys, placements, left);
                let reads = StructuralParamReads::within(design, self.state.types, placements);
                let (left_decides, right_decides) = (!reads.reads_a_payload(left), !reads.reads_a_payload(right));
                if first == Some(deciding) && left_decides {
                    return first;
                }
                match self.folded_condition(keys, placements, right) {
                    // the right operand decides where the left, which the run would evaluate first, only gives a value
                    Some(holds) if holds == deciding && right_decides && self.may_be_skipped(left) => Some(holds),
                    Some(holds) if first.is_some() => Some(holds),
                    _ => None,
                }
            }
            BodyExpressionKind::Path(_) => {
                let binding = design.path_declaration(cond)?;
                if self.state.types.is_assigned(binding) {
                    return None;
                }
                let value = StructuralParamReads::within(design, self.state.types, placements).let_value(binding, &[])?.0;
                self.folded_condition(keys, placements, value)
            }
            _ => None,
        }
    }

    /// Whether `expression` may be left unevaluated: it writes no record and it cannot fault, through every `let` it reads.
    fn may_be_skipped(&self, expression: BodyExpressionId) -> bool {
        let (design, types) = (self.state.design, &self.state.types);
        if types.expression_emits(expression) {
            return false;
        }
        let mut pending = vec![expression];
        let mut read = BTreeSet::new();
        while let Some(at) = pending.pop() {
            let gives_only = match &design.expression_node(at).kind {
                BodyExpressionKind::Literal(_) | BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::Field { .. } | BodyExpressionKind::Tuple(_) | BodyExpressionKind::Array(_) => true,
                BodyExpressionKind::Binary { op: BinaryOperator::Div | BinaryOperator::Rem, .. } => false,
                BodyExpressionKind::Unary { .. } | BodyExpressionKind::Binary { .. } | BodyExpressionKind::Cast { .. } => types.callee(at).is_none(),
                BodyExpressionKind::Path(_) => {
                    if let Some(binding) = design.path_declaration(at)
                        && read.insert(binding)
                        && let Some((value, _)) = StructuralParamReads::new(design, types).let_value(binding, &[])
                    {
                        pending.push(value);
                    }
                    true
                }
                BodyExpressionKind::Call { .. } => matches!(types.callee(at), Some(crate::types::Callee::Core(_))),
                _ => false,
            };
            if !gives_only {
                return false;
            }
            pending.extend(BodyWalk::new(design).operands(at));
        }
        true
    }

    /// The value of the condition `cond` over `bindings`; `None` when it has none.
    pub(in crate::elaboration) fn condition_over(&mut self, bindings: &Bindings, cond: BodyExpressionId) -> Option<bool> {
        match self.evaluated_over(bindings, (cond, &[]), |constants| constants.value(cond, bindings)) {
            Ok(TypeConstant::Bool(holds)) => Some(holds),
            _ => None,
        }
    }

    /// The tree of `expr`, written in the frame `placements` lead to, when it is a value of the key params `keys` as
    /// [`Self::fold_bindings`] says.
    pub(in crate::elaboration) fn folded_tree(&mut self, keys: &Bindings, placements: &[BodyExpressionId], expr: BodyExpressionId) -> Option<ConstTree> {
        let bindings = self.fold_bindings(keys, placements, (expr, &[]))?;
        self.evaluated_over(&bindings, (expr, &[]), |constants| constants.tree(expr, &bindings)).ok()
    }

    /// What `evaluate` gives over `bindings` of the part `part` of the expression `expr`. Where all that it reads is bound,
    /// the locals and the composites on the way to it may hold what is not: that is no part of the value.
    pub(super) fn evaluated_over<T>(&mut self, bindings: &Bindings, (expr, part): (BodyExpressionId, &[ReadStep]), evaluate: impl FnOnce(&mut ConstEval<'_, '_>) -> T) -> T {
        if self.reads_known(bindings, (expr, part)) { self.state.constants.past_unbound(evaluate) } else { evaluate(&mut self.state.constants) }
    }

    /// What `expr`, written in the frame `placements` lead to, is evaluated over for a fold: `keys`
    /// at the body's own module, and beneath a placement the callee's params and the values of its
    /// value inputs, each the caller's argument evaluated one level up. `None` when `expr` is not a
    /// value of the key params alone, or (beneath a placement) reads no value input, which
    /// the frame lowers as written as it always did.
    fn fold_bindings(&mut self, keys: &Bindings, placements: &[BodyExpressionId], (expr, part): (BodyExpressionId, &[ReadStep])) -> Option<Bindings> {
        let state = &mut self.state;
        let decisions = Evaluating::new(&mut state.constants);
        let reads = StructuralParamReads::within(state.design, state.types, placements).choosing(&decisions, keys);
        let params = reads.of_part(expr, part)?;
        if keys.is_empty() || !params.are_known_to(keys) || (!placements.is_empty() && !reads.reads_an_input()) {
            return None;
        }
        drop(reads);
        drop(decisions);
        let mut level = keys.clone();
        for call in placements {
            level = self.placement_bindings(*call, &level)?;
        }
        Some(level)
    }

    /// The values the value inputs and params of the callee of the placement `call` take, the
    /// arguments read over `caller`, the bindings of the frame the placement is written in.
    fn placement_bindings(&mut self, call: BodyExpressionId, caller: &Bindings) -> Option<Bindings> {
        let Some(crate::types::Callee::Module(callee)) = self.state.types.callee(call) else { return None };
        let BodyExpressionKind::Call { arguments: args, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(callee).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        let mut bound = Bindings::new();
        for (position, port) in ports.iter().enumerate() {
            if self.is_operand(*port) {
                let value = self.state.constants.value(args.get(position)?.value, caller).ok()?;
                bound.bind(*port, value);
            }
        }
        let fields = self.placement_fields(call, callee);
        for param in self.params_of(callee) {
            let DeclarationKind::Param(data) = &self.state.design.declaration_data(param).kind else { continue };
            // a written value reads the caller; a default the params before it (§8.1.16)
            let value = match fields.iter().find(|f| f.resolution == PomResolution::Declaration(param)) {
                Some(field) => self.state.constants.value(field.value, caller).ok()?,
                None => self.state.constants.value(data.default?, &bound).ok()?,
            };
            bound.bind(param, value);
        }
        Some(bound)
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The arm a `match` on `scrutinee` selects when the scrutinee reads only the key params `keys` binds and constants (§11
    /// rule 3: a selector over params only is fixed at elaboration, an `if` and a `match` alike). `None` when the `match` is
    /// lowered as written, a run-time selector.
    pub(in crate::elaboration) fn folded_arm(&mut self, keys: &Bindings, placements: &[BodyExpressionId], scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<ReducedArm> {
        let part = FunctionReads::new(self.state.design, self.state.types).scrutinee_part(arms);
        let keys = self.fold_bindings(keys, placements, (scrutinee, &part))?;
        self.constant_arm(&keys, scrutinee, arms)
    }

    /// The arm of `arms` that a `match` on `scrutinee` takes over `bindings` as the evaluator takes it
    /// (`ConstEval::taken_arm`), with every name its pattern binds a constant of the arm. `None` when the value or a guard is
    /// not known, no arm is taken, or a name is no constant: one with no constant form, or one a body assigns.
    pub(in crate::elaboration) fn constant_arm(&mut self, bindings: &Bindings, scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<ReducedArm> {
        let part = FunctionReads::new(self.state.design, self.state.types).scrutinee_part(arms);
        let taken = self.evaluated_over(bindings, (scrutinee, &part), |constants| constants.taken_arm(scrutinee, arms, bindings))?;
        let pattern = arms[taken.position].pattern;
        let arm = self.arm_with_names(scrutinee, taken.position, taken.names);
        let constant = self.state.design.pattern_bindings(pattern).into_iter().all(|name| arm.names.get(name).is_some() && !self.state.types.is_assigned(name));
        constant.then_some(arm)
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The branches the body of `module`, lowered with the key params `scope.keys`, merges: a branch
    /// whose every contribution is a potential contribution of the constant zero that no condition
    /// selects (after the folds), and whose flow no expression reads (§11 rule 3). Their
    /// contributions are not lowered and their two ends are one node in every instance.
    pub(super) fn merged_branches(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<(Terminal, Terminal)> {
        // the contributions of a module that places itself are listed for one level of it, so nothing tells that a branch is a short
        // at every level: none is merged, which gives the same solution with one unknown more each
        if self.places_itself(module, &mut Vec::new()) {
            return Vec::new();
        }
        let found = self.written_contributions(module, &scope.values.keys);
        let read = self.flow_reads_in(module);
        let mut ends: Vec<[Option<DeclarationId>; 2]> = Vec::new();
        for contribution in &found {
            if !ends.contains(&contribution.ends) {
                ends.push(contribution.ends);
            }
        }
        let mut merged = Vec::new();
        for pair in ends {
            let all_zero = found.iter().filter(|c| c.ends == pair).all(|c| c.quantity == crate::pom::ProbeRole::Potential && c.conditions.is_empty() && self.is_constant_zero(c.right));
            if all_zero && !read.contains(&pair) {
                let terminal = |end: Option<DeclarationId>| end.and_then(|d| self.state.structure.frames[0].nodes.get(&d).copied()).unwrap_or(Terminal::Ground);
                let ends = (terminal(pair[0]), terminal(pair[1]));
                // an explicit node held at zero is the expression `0.0`: there is no node to merge (`explicit_nodes.rs`)
                let explicit = &self.state.digital.structure.explicit_nodes;
                if explicit.at(ends.0).is_none() && explicit.at(ends.1).is_none() {
                    merged.push(ends);
                }
            }
        }
        merged
    }

    /// Whether an operator that `module` places, at any depth, is placed inside itself; `around` are the modules the walk is in.
    fn places_itself(&self, module: DeclarationId, around: &mut Vec<DeclarationId>) -> bool {
        if around.contains(&module) {
            return true;
        }
        around.push(module);
        let found = self.state.types.instances_of(module).iter().filter_map(|call| self.hoisted_callee(*call)).any(|callee| self.places_itself(callee, around));
        around.pop();
        found
    }

    /// Whether `expr` folds to the real zero.
    fn is_constant_zero(&mut self, expr: BodyExpressionId) -> bool {
        matches!(self.evaluated_over(&Bindings::new(), (expr, &[]), |constants| constants.value(expr, &Bindings::new())), Ok(TypeConstant::Real(value)) if value.get() == 0.0)
    }

    /// The branches (sorted pairs of ends) whose flow an expression of `module`, or of a module it
    /// hoists, reads: a call of the flow quantity that is not the left side of a contribution.
    fn flow_reads_in(&self, module: DeclarationId) -> Vec<[Option<DeclarationId>; 2]> {
        let written: BTreeSet<BodyExpressionId> = (0..self.state.design.statement_count() as u32).filter_map(|k| match &self.state.design.statement_node(BodyStatementId(k)).kind {
            BodyStatementKind::Contribution { left: lhs, .. } => Some(*lhs),
            _ => None,
        }).collect();
        let mut reads = Vec::new();
        self.collect_flow_reads(module, &[], &written, &mut reads);
        reads
    }

    /// Adds to `reads` the branches the flow reads of `module` (written beneath `placements`) and of
    /// the modules it hoists name, the ends read as the body's own module has them.
    fn collect_flow_reads(&self, module: DeclarationId, placements: &[BodyExpressionId], written: &BTreeSet<BodyExpressionId>, reads: &mut Vec<[Option<DeclarationId>; 2]>) {
        for id in self.module_expressions(module) {
            let node = self.state.design.expression_node(id);
            let BodyExpressionKind::Call { callee, arguments: args, .. } = &node.kind else { continue };
            if written.contains(&id) || self.quantity_role(*callee) != Some(crate::pom::ProbeRole::Flow) {
                continue;
            }
            let ends: Option<Vec<Option<DeclarationId>>> = args.iter().map(|a| self.terminal_in(a.value, placements)).collect();
            let mut pair = match ends.as_deref() {
                Some([a]) => [*a, None],
                Some([a, b]) => [*a, *b],
                _ => continue,
            };
            pair.sort();
            reads.push(pair);
        }
        for call in &self.state.types.instances_of(module) {
            let Some(callee) = self.hoisted_callee(*call) else { continue };
            if placements.iter().any(|p| self.hoisted_callee(*p) == Some(callee)) || callee == module {
                continue;
            }
            let inner: Vec<BodyExpressionId> = placements.iter().copied().chain([*call]).collect();
            self.collect_flow_reads(callee, &inner, written, reads);
        }
    }
}

/// The before-run bindings of params a host gives the elaborator (`Elaborator::run_with`):
/// `<instance>.<param>` and the value, the instance as its full path or relative to the top. A
/// binding of a key param selects the variant of that value at that instance, and one of a required param of the top is its value
/// (§8.1.17); a binding of any other param is ignored here, it stays the host's write before the run (design mechanism 4, C6).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StructuralOverrides {
    /// The bindings, in the order given.
    entries: Vec<(String, String)>,
    /// The paths of the variables the host reads after the run, in full or relative to the top (`with_observed`).
    observed: Vec<String>,
    /// The names of the signals the host reads as nodes, each the last of its path with no index (`with_read_nodes`).
    read_nodes: Vec<String>,
    /// The param a `dc` run sweeps and its value at the first point (`with_first_point`).
    first_point: Option<(String, f64)>,
}

impl StructuralOverrides {
    /// No binding: what `Elaborator::run` elaborates with.
    pub fn none() -> StructuralOverrides {
        StructuralOverrides::default()
    }

    /// The bindings `entries`, as [`Self::with_values`] adds them.
    pub fn new<V: ToString>(entries: &[(String, V)]) -> StructuralOverrides {
        StructuralOverrides::none().with_values(entries)
    }

    /// These bindings and the values `entries` (`<instance>.<param>`, value) after them, each as the host writes it: the type of the
    /// param or of the leaf it is given to reads it, so a number is a real, an integer or a flag, and a variant name, `None` and
    /// `Some(value)` are the value they write. A later entry for the same param wins, as it does when the host writes them in order.
    pub fn with_values<V: ToString>(mut self, entries: &[(String, V)]) -> StructuralOverrides {
        self.entries.extend(entries.iter().map(|(entry, value)| (entry.clone(), value.to_string())));
        self
    }

    /// These bindings of a host whose `dc` run sweeps the param `entry` from `value`: the analysis starts with the param there, so an
    /// initial value that reads it does too (§5.1.9), over any other binding of it. A param no initial value reads ignores it.
    pub fn with_first_point(mut self, entry: &str, value: f64) -> StructuralOverrides {
        self.first_point = Some((entry.to_string(), value));
        self
    }

    /// These bindings with no first point of a sweep.
    pub fn without_first_point(mut self) -> StructuralOverrides {
        self.first_point = None;
        self
    }

    /// These bindings of a host that reads the variables `paths` after the run: the elaborator lists, beside the variables every design
    /// has, a `let` whose value places an instance or a primitive, and the params and `let`s of an operator, when one of `paths` may name
    /// it (§21 rule 5). A path that names nothing changes nothing.
    pub fn with_observed(mut self, paths: &[String]) -> StructuralOverrides {
        self.observed = paths.to_vec();
        self
    }

    /// These bindings of a host whose run works on the nodes of `entries`, each a path or a quantity of paths (`v(a, b)`): the output
    /// it measures, a port it drives, a node it gives a first value. A signal it names there is no explicit node (Part II §6 rule 19).
    /// One it only prints is no such entry: its value is read from the solution, and the design is the one of a run that does not.
    pub fn with_read_nodes<'e>(mut self, entries: impl IntoIterator<Item = &'e str>) -> StructuralOverrides {
        let paths = entries.into_iter().flat_map(|entry| entry.split(['(', ')', ',', ' ']));
        let last = |path: &str| path.rsplit('.').next().and_then(|name| name.split('[').next()).unwrap_or_default().to_string();
        self.read_nodes = paths.map(last).filter(|name| !name.is_empty()).collect();
        self
    }

    /// Whether the host may work on the signal `name` of a module as a node: a name is one signal of every module that declares it, since the choice of the explicit nodes is one for a module, whatever the instance.
    pub(in crate::elaboration) fn reads_node(&self, name: &str) -> bool {
        self.read_nodes.iter().any(|read| read == name)
    }

    /// Whether the host may have asked for the variable `name` of a body, `name` its path below an instance: some instance of the body
    /// may be the one the path starts with.
    pub(in crate::elaboration) fn observes(&self, name: &str) -> bool {
        self.observed.iter().any(|path| path.strip_suffix(name).is_some_and(|above| above.is_empty() || above.ends_with('.')))
    }

    /// Whether the host may have asked for a variable of the operator whose path below an instance is `prefix`, its last dot included.
    pub(in crate::elaboration) fn observes_under(&self, prefix: &str) -> bool {
        self.observed.iter().any(|path| path.match_indices(prefix).any(|(at, _)| at == 0 || path[..at].ends_with('.')))
    }

    /// Whether the host gave a value to a param of an instance below the one at `instance`.
    pub(super) fn gives_below(&self, instance: &str) -> bool {
        self.entries.iter().any(|(entry, _)| Self::below(entry, instance).and_then(|below| below.strip_prefix('.')).is_some_and(|below| below.contains('.')))
    }

    /// What the host gave to `param` of the instance at `instance`, in the order given: the path of a leaf of it as written (`.x`, `[2]`),
    /// empty for the whole param, and the value.
    fn given_to(&self, instance: &str, param: &str) -> Vec<(String, String)> {
        let path = format!("{instance}.{param}");
        let entries = self.entries.iter().filter_map(|(entry, value)| Some((Self::below(entry, &path)?, value)));
        entries.filter(|(leaf, _)| leaf.is_empty() || leaf.starts_with(['.', '['])).map(|(leaf, value)| (leaf.to_string(), value.clone())).collect()
    }

    /// The leaves the host gave of `param` of the instance at `instance` after the last value it gave the whole param, in the order given.
    fn leaves_given_to(&self, instance: &str, param: &str) -> Vec<(String, String)> {
        let mut given = self.given_to(instance, param);
        let whole = given.iter().rposition(|(leaf, _)| leaf.is_empty()).map_or(0, |at| at + 1);
        given.split_off(whole)
    }

    /// What follows `path`, a path from the top, in `entry`, written in full or relative to the top; `None` when `entry` starts otherwise.
    fn below<'e>(entry: &'e str, path: &str) -> Option<&'e str> {
        entry.strip_prefix(path).or_else(|| entry.strip_prefix(path.split_once('.')?.1))
    }

    /// The value bound to `param` of the instance at `instance`, written in full or relative to
    /// `top` (the first segment of every instance path); a name with no dot is a param of `top` itself.
    fn value(&self, top: &str, instance: &str, param: &str) -> Option<&String> {
        self.entries.iter().rev().find_map(|(entry, value)| Self::names(entry, (top, instance, param)).then_some(value))
    }

    /// The value the first point of a `dc` sweep gives `param` of the instance at `instance`, when it is the param swept.
    fn at_first_point(&self, top: &str, instance: &str, param: &str) -> Option<String> {
        let (entry, value) = self.first_point.as_ref()?;
        Self::names(entry, (top, instance, param)).then(|| value.to_string())
    }

    /// The leaf of `param` of the instance at `instance` a `dc` run sweeps, with its value at the first point; `None` when it sweeps
    /// no leaf of it.
    fn leaf_at_first_point(&self, instance: &str, param: &str) -> Option<(String, String)> {
        let (entry, value) = self.first_point.as_ref()?;
        let leaf = Self::below(entry, &format!("{instance}.{param}")).filter(|leaf| leaf.starts_with(['.', '[']))?;
        Some((leaf.to_string(), value.to_string()))
    }

    /// Whether `entry` names `param` of the instance at `instance`, in full or relative to `top`.
    fn names(entry: &str, (top, instance, param): (&str, &str, &str)) -> bool {
        let (path, name) = entry.rsplit_once('.').unwrap_or((top, entry));
        name == param && (path == instance || format!("{top}.{path}") == instance)
    }
}

impl StructureLowering<'_, '_, '_> {
    /// What the host bound before the run to the param `name` of the instance `path` or to leaves of it, read as a value of the param
    /// `param`, which holds `like`; `None` when it bound nothing that reads so (the write after elaboration then says why, and
    /// `refuse_unread_leaves` of a leaf).
    pub(in crate::elaboration) fn host_constant(&mut self, path: &str, name: &str, param: DeclarationId, like: TypeConstant) -> Option<TypeConstant> {
        let mut held = None;
        for (leaf, given) in self.state.overrides.given_to(path, name) {
            held = if leaf.is_empty() { self.constant_of_text(param, &given).ok() } else { self.constant_with_leaf(param, held.unwrap_or(like), &leaf, &given).ok().or(held) };
        }
        held
    }

    /// Why a leaf the host gave of the param `name` of the instance `path`, which holds `value`, has no value while the design is
    /// elaborated: the leaf and the reason, for the first such one.
    pub(super) fn unread_leaf(&mut self, path: &str, name: &str, param: DeclarationId, value: TypeConstant) -> Option<(String, String)> {
        let given = self.state.overrides.given_to(path, name);
        given.into_iter().filter(|(leaf, _)| !leaf.is_empty()).find_map(|(leaf, given)| self.constant_with_leaf(param, value, &leaf, &given).err().map(|why| (leaf, why)))
    }

    /// The value the host bound before the run (`overrides`) to the key param `plans[index]` of the instance `path` of `module`,
    /// of the type of the param's default; `None` when it bound none or after a diagnostic.
    pub(super) fn host_override(&mut self, module: DeclarationId, path: &str, plans: &[super::body::ParamPlan], index: usize, at: (FileId, crate::msl::Span)) -> Option<TypeConstant> {
        let key = plans[index].declaration;
        if !self.state.structure.keys.is_key(module, key) {
            return None;
        }
        let first_point = match self.state.structure.keys.is_initial(key) {
            true => self.state.overrides.at_first_point(path.split('.').next().unwrap_or(path), path, &plans[index].name),
            false => None,
        };
        let given = first_point.or_else(|| self.host_given(path, &plans[index].name))?;
        if self.refuse_fixed_param(path, &plans[index], "", at) {
            return None;
        }
        self.given_constant(path, &plans[index], &given, at)
    }

    /// `value`, what the source or the host gives the param `plan` of the instance `path` of `module`, with the leaves of it the host
    /// bound before the run, in the order given, and last the leaf a `dc` run sweeps, when an initial value reads the param: a key param takes a leaf as it takes a whole value, before anything reads it (§23.1
    /// rule 2). A param that is no key has its leaves written after elaboration. `None` after the diagnostic of a leaf no value can be
    /// read into, which names it: `E0801` for one the type does not have, `E0802` for the others.
    pub(super) fn with_host_leaves(&mut self, module: DeclarationId, path: &str, plan: &super::body::ParamPlan, value: TypeConstant, at: (FileId, crate::msl::Span)) -> Option<TypeConstant> {
        if !self.state.structure.keys.is_key(module, plan.declaration) {
            return Some(value);
        }
        let mut held = value;
        let swept = self.state.overrides.leaf_at_first_point(path, &plan.name).filter(|_| self.state.structure.keys.is_initial(plan.declaration));
        for (leaf, given) in self.state.overrides.leaves_given_to(path, &plan.name).into_iter().chain(swept) {
            if self.refuse_fixed_param(path, plan, &leaf, at) {
                return None;
            }
            match self.constant_with_leaf(plan.declaration, held, &leaf, &given) {
                Ok(changed) => held = changed,
                Err(why) => {
                    self.refuse_leaf(path, plan, held, (&leaf, &given), &why, at);
                    return None;
                }
            }
        }
        Some(held)
    }

    /// Reports why the leaf `leaf` of the param `plan` of the instance `path`, which holds `held`, does not take the value `given`.
    fn refuse_leaf(&mut self, path: &str, plan: &super::body::ParamPlan, held: TypeConstant, (leaf, given): (&str, &str), why: &str, at: (FileId, crate::msl::Span)) {
        let param = format!("{path}.{}", plan.name);
        let (code, message) = match self.has_leaf(plan.declaration, held, leaf) {
            true => ("E0802", format!("`{param}{leaf}` refuses the value `{given}`: {why}")),
            false => ("E0801", format!("`{param}{leaf}` names no leaf of `{param}`")),
        };
        self.report(at.0, crate::msl::Diagnostic::new(code, message, at.1, "the value a host gave"));
    }

    /// Whether the param `plan` of the instance `path` is of a type whose values are fixed at elaboration, so that the host
    /// cannot give it, or `leaf` of it (empty for the whole param), a value: `E0803` is reported (§8.1.19, §23.1 rule 7).
    fn refuse_fixed_param(&mut self, path: &str, plan: &super::body::ParamPlan, leaf: &str, at: (FileId, crate::msl::Span)) -> bool {
        let (key, name) = (plan.declaration, format!("{path}.{}", plan.name));
        let (message, label) = if self.is_text_param(key) {
            (format!("`{name}` is a `str` param: a param of an elaboration-value type is fixed at elaboration, so a host cannot set it"), "a `str` param is bound in the source")
        } else if self.is_held_param(key) {
            (format!("`{name}` holds a `str` or a template: a param of an elaboration-value type is fixed at elaboration, so a host cannot set it"), "a param of an elaboration-value type is bound in the source")
        } else if self.is_template_param(key) {
            let message = format!("`{name}{leaf}` cannot be set: `{name}` is a param of a module or a function type, bound in the source. To set a number inside it, bind that number in the source to a param of the module that places the template, and set that param");
            (message, "a param of a module or a function type is bound in the source")
        } else {
            return false;
        };
        self.report(at.0, crate::msl::Diagnostic::new("E0803", message, at.1, label));
        true
    }

    /// What the host bound before the run to the param `name` of the instance `path`.
    pub(super) fn host_given(&self, path: &str, name: &str) -> Option<String> {
        let top = path.split('.').next().unwrap_or(path);
        self.state.overrides.value(top, path, name).cloned()
    }

    /// The value `given` of the host as a value of the param `plan` of the instance `path`, read by the param's type. `None` after `E0802`
    /// for one the type does not hold.
    pub(super) fn given_constant(&mut self, path: &str, plan: &super::body::ParamPlan, given: &str, at: (FileId, crate::msl::Span)) -> Option<TypeConstant> {
        match self.constant_of_text(plan.declaration, given) {
            Ok(value) => Some(value),
            Err(why) => {
                let message = format!("`{path}.{}` refuses the value `{given}`: {why}", plan.name);
                self.report(at.0, crate::msl::Diagnostic::new("E0802", message, at.1, "the value a host gave"));
                None
            }
        }
    }
}
