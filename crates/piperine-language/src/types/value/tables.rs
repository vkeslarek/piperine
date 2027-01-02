//! The state of value expressions: what they are typed under and what typing them has learnt.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{DeclarationId, BodyExpressionId};

use crate::types::check::TypeCheckContext;
use crate::types::CheckedType;
use super::waiting::WaitingForm;
use super::lengths::EvaluatedInteger;
use super::assign::{Places, WrittenValue};
use super::flow::{Assigned, ExitFrame, ValueFlow};
use super::closures::ClosureInfo;
use super::captures::CaptureVariables;

/// What value expressions (§1.5, §3) are typed under, and what typing them has learnt that the result does not keep.
pub(in crate::types) struct ValueTables {
    /// The declaration being checked: a module, a function or a constant.
    pub(super) owner: Option<DeclarationId>,
    /// What the evaluation of each const expression the checker demanded gave (P3.2): a position read twice is evaluated
    /// once, and one whose typing failed is not judged again.
    pub(super) evaluated_integers: BTreeMap<BodyExpressionId, EvaluatedInteger>,
    /// Where the expression being checked is written.
    pub(super) context: TypeCheckContext,
    /// Set while the `where` of a `fn` is checked: its parameters are not in scope (§3 rule 8).
    pub(super) fn_where: bool,
    /// The one expression that may be an `Event`: an event position hands it down just before it
    /// types the expression, which judges an `Event` anywhere else.
    pub(super) event_slot: Option<BodyExpressionId>,
    /// The parts an expression in an event position handed that position to (the arms of an `if`, the arguments of a call), each
    /// until it is typed.
    pub(super) event_parts: BTreeSet<BodyExpressionId>,
    /// Set while the guard of an event, the right operand of `ev && guard`, is typed.
    pub(super) in_guard: bool,
    /// Bindings whose value could not be typed: a read of one is silent, so one mistake is
    /// one diagnostic.
    pub(super) poisoned: BTreeSet<DeclarationId>,
    /// The reference type each call of a function that returns a reference has, the call itself reading its value
    /// (`references.rs`).
    pub(in crate::types) reference_calls: BTreeMap<BodyExpressionId, CheckedType>,
    /// The initializer of each `let` with a name, which says whether the name's value depends on the run.
    pub(super) let_values: BTreeMap<DeclarationId, BodyExpressionId>,
    /// Which names are places and which locals the body assigns (§1.5.12).
    pub(in crate::types) places: Places,
    /// The type each `_` of a written type stands for, paired with the type found where it is written (`placeholders.rs`).
    pub(super) fills: BTreeMap<crate::pom::BodyTypeId, CheckedType>,
    /// The locals declared without a value (`let x;`, §1.7.5).
    pub(super) deferred: BTreeSet<DeclarationId>,
    /// The control state of the body being checked.
    pub(super) flow: ValueFlow,
    /// The captures of each closure typed so far.
    pub(super) closures: BTreeMap<BodyExpressionId, ClosureInfo>,
    /// The closure each local is bound to by `let` (the local's value is that closure).
    pub(super) closure_locals: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The locals bound to a closure whose parameters wait for the first call to be typed.
    pub(super) pending_closures: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The `let`s holding a generic function that no call has instantiated yet, each with the name that was written.
    pub(super) pending_functions: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
    /// The type the context expects of each call, handed down by `check_as` just before the call
    /// is typed: the result type of a call that is generic over its result (`logic`, `cast`).
    pub(super) call_expected: BTreeMap<BodyExpressionId, CheckedType>,
    /// The operand of an operator being typed with the type expected of the operator. The `Out` of an `impl` meets that type, and the
    /// operand need not (H.10 rule 5), so a call there may take its arguments from the type and is not refused for having another.
    pub(super) offered_operand: Option<BodyExpressionId>,
    /// The arithmetic expressions whose value a `let` with no type binds, with the operands that are arithmetic themselves: a
    /// binding does not settle an open integer literal (§1.4.9), so the operator's choice of `Int<_>` waits for a use.
    pub(super) binding_results: BTreeSet<BodyExpressionId>,
    /// The initializers of a `let` whose written type was refused: no type is expected of them, and none of the diagnostics of a call
    /// that reads its `Self` from the expected type is added to the one already given.
    pub(in crate::types) refused_positions: BTreeSet<BodyExpressionId>,
    /// The operands, and the operations over them, refused where a number type was expected of the operator, each with the type it has:
    /// the operand on its right that has that type too is the same mistake.
    pub(super) refused_operands: BTreeMap<BodyExpressionId, CheckedType>,
    /// The argument being typed at a `Lift` position (§3.2.3), with the types it may take, while its own form is typed.
    pub(super) lift_site: Option<LiftSite>,
    /// A generic call that is such an argument: its generic arguments learn from the types it may take after its arguments
    /// (`learn_from_expected`), so the arguments decide and the alternatives only fill what they leave open.
    pub(super) deferred_call: Option<LiftSite>,
    /// The value parts of a form typed at a `Lift` position (a block's value, the branches of an `if`, the arms of a `match`,
    /// the items of a tuple or an array), each with the types it may take there: inferring one types it at that position
    /// (`typed_at_lift_site`), so the form's type is read from parts typed once.
    pub(super) lift_parts: BTreeMap<BodyExpressionId, LiftAlternatives>,
    /// The arrays written at a port of nodes, and those written in one: each of their elements connects as one node does.
    pub(super) connected_arrays: BTreeSet<BodyExpressionId>,
    /// What the parts of the argument being typed at a `Lift` position leave of the types it may be (`lifted_argument`).
    pub(super) lift_choice: Option<LiftChoice>,
    /// The argument being typed at a `Lift` position, whole (`lifted_argument`).
    pub(super) lift_argument: Option<BodyExpressionId>,
    /// The parameter type of that argument, whose `Lift` impls a diagnostic names.
    pub(super) lift_expected: Option<CheckedType>,
    /// The generic calls, parts of such an argument, that two `Lift` impls fit on their own, with the impls (by index) they
    /// fit: the argument's other parts decide among those (`ambiguous_call`).
    pub(super) ambiguous_parts: BTreeMap<BodyExpressionId, BTreeSet<usize>>,
    /// The enums whose variants are typed (`enums.rs`).
    pub(super) declared: BTreeSet<DeclarationId>,
    /// The structs and enums whose fields are being typed: meeting one again is a type that
    /// contains itself (§1.3.8).
    pub(super) declaring: BTreeSet<DeclarationId>,
    /// The structs and enums that could not be typed: a use is silent, the cause is reported.
    pub(super) broken: BTreeSet<DeclarationId>,
    /// The capture variables of the check and the coercions to a function pointer that wait for them (§1.2.11).
    pub(super) captures: CaptureVariables,
}

/// An argument at a `Lift` position (§3.2.3) while its own form is typed: the type of its parameter first, then each type `U` an
/// impl `P: Lift<U>` accepts. The argument is typed once; which of these it is decides between passing it and lifting it.
#[derive(Debug, Clone)]
pub(in crate::types) struct LiftSite {
    /// The argument.
    pub(in crate::types) argument: BodyExpressionId,
    /// The parameter's type, then the type each `Lift` impl of it accepts.
    pub(in crate::types) alternatives: LiftAlternatives,
}

/// The types a value typed at a `Lift` position (§3.2.3) may take: the one the parameter's own type `P` gives it (`P`, or the
/// part of `P` a part of the argument stands for), then each type a `Lift` impl of `P` accepts, or its part.
#[derive(Debug, Clone)]
pub(in crate::types) struct LiftAlternatives {
    /// The type `P` gives the value; `None` for a part of the argument `P` has no part for.
    pub(in crate::types) own: Option<CheckedType>,
    /// The types the `Lift` impls of `P` accept, or their part for the value, each with the index of its impl.
    pub(in crate::types) accepted: Vec<(usize, CheckedType)>,
}

/// What the parts of an argument typed at a `Lift` position (§3.2.3) leave of the types it may be: whether the parameter's own
/// type still takes every part typed so far, the `Lift` impls (by index) whose type still does, and whether a literal with no
/// suffix took the type of an impl, its own type not taking it.
#[derive(Debug, Clone)]
pub(in crate::types) struct LiftChoice {
    /// Whether the parameter's own type takes every part typed so far.
    pub(in crate::types) own: bool,
    /// The indices of the impls whose accepted type takes every part typed so far.
    pub(in crate::types) impls: BTreeSet<usize>,
    /// Whether a literal with no suffix took the type of an impl.
    pub(in crate::types) literal: bool,
}

impl LiftChoice {
    /// The choice before any part is typed: the parameter's own type and each of `impls` impls may still take the argument.
    pub(in crate::types) fn start(impls: usize) -> LiftChoice {
        LiftChoice { own: true, impls: (0..impls).collect(), literal: false }
    }

    /// Narrows the choice by a literal with no suffix of `form` where it may take `alternatives`: the types it may become stay.
    pub(in crate::types) fn narrow_by_form(&mut self, alternatives: &LiftAlternatives, form: &WaitingForm) {
        let own = alternatives.own.as_ref().is_some_and(|own| form.fits(own));
        self.own &= own;
        self.impls.retain(|index| alternatives.accepted.iter().any(|(at, ty)| at == index && form.fits(ty)));
        self.literal |= !own;
    }

    /// Narrows the choice by a part where it may take `alternatives`: the types `takes` takes stay (a part's type read as every
    /// choice reads a type, `LiteralVariables::read_for_choice`, fitting the type and holding its literals' values).
    pub(in crate::types) fn narrow(&mut self, alternatives: &LiftAlternatives, takes: impl Fn(&CheckedType) -> bool) {
        self.own &= alternatives.own.as_ref().is_some_and(&takes);
        self.impls.retain(|index| alternatives.accepted.iter().any(|(at, ty)| at == index && takes(ty)));
    }
}

impl LiftAlternatives {
    /// The first type the value may take: its own, else the first a `Lift` impl accepts.
    pub(in crate::types) fn first(&self) -> Option<&CheckedType> {
        self.own.as_ref().or(self.accepted.first().map(|(_, ty)| ty))
    }

    /// Every type the value may take, its own first.
    pub(in crate::types) fn types(&self) -> Vec<CheckedType> {
        self.own.iter().chain(self.accepted.iter().map(|(_, ty)| ty)).cloned().collect()
    }

    /// Whether no type reaches the value.
    pub(in crate::types) fn is_empty(&self) -> bool {
        self.own.is_none() && self.accepted.is_empty()
    }

    /// The alternatives of a part of the value: what `part` reads of each type, a type it reads nothing of left out.
    pub(in crate::types) fn part(&self, part: impl Fn(&CheckedType) -> Option<CheckedType>) -> LiftAlternatives {
        LiftAlternatives { own: self.own.as_ref().and_then(&part), accepted: self.accepted.iter().filter_map(|(index, ty)| part(ty).map(|ty| (*index, ty))).collect() }
    }
}

impl Default for ValueTables {
    fn default() -> Self {
        ValueTables {
            owner: None,
            evaluated_integers: BTreeMap::new(),
            context: TypeCheckContext::Module,
            fn_where: false,
            event_slot: None,
            event_parts: BTreeSet::new(),
            in_guard: false,
            poisoned: BTreeSet::new(),
            reference_calls: BTreeMap::new(),
            let_values: BTreeMap::new(),
            places: Places::default(),
            lift_parts: BTreeMap::new(),
            connected_arrays: BTreeSet::new(),
            lift_choice: None,
            lift_argument: None,
            lift_expected: None,
            ambiguous_parts: BTreeMap::new(),
            fills: BTreeMap::new(),
            deferred: BTreeSet::new(),
            flow: ValueFlow::default(),
            closures: BTreeMap::new(),
            closure_locals: BTreeMap::new(),
            pending_closures: BTreeMap::new(),
            pending_functions: BTreeMap::new(),
            call_expected: BTreeMap::new(),
            offered_operand: None,
            binding_results: BTreeSet::new(),
            refused_positions: BTreeSet::new(),
            refused_operands: BTreeMap::new(),
            lift_site: None,
            deferred_call: None,
            declared: BTreeSet::new(),
            declaring: BTreeSet::new(),
            broken: BTreeSet::new(),
            captures: CaptureVariables::default(),
        }
    }
}

/// The value state of one declaration, set aside while another is checked ahead of the queue and put back after.
pub(in crate::types) struct SavedValues {
    /// The declaration that was being checked.
    owner: Option<DeclarationId>,
    /// Where the expression that was being checked is written.
    context: TypeCheckContext,
    /// The event slot that was open.
    event_slot: Option<BodyExpressionId>,
    /// Whether the guard of an event was being typed.
    in_guard: bool,
    /// Whether the `where` of a `fn` was being checked.
    fn_where: bool,
    /// The control state of the body that was being checked.
    flow: ValueFlow,
}

impl ValueTables {
    /// Where the expression being checked is written.
    pub(in crate::types) fn context(&self) -> TypeCheckContext {
        self.context
    }

    /// Set where the expression being checked is written.
    pub(in crate::types) fn set_context(&mut self, context: TypeCheckContext) {
        self.context = context;
    }

    /// Set where the expression being checked is written, and give the place it was in.
    pub(in crate::types) fn replace_context(&mut self, context: TypeCheckContext) -> TypeCheckContext {
        std::mem::replace(&mut self.context, context)
    }

    /// The declaration being checked.
    pub(in crate::types) fn owner(&self) -> Option<DeclarationId> {
        self.owner
    }

    /// The one expression that may be an `Event`, when an event position has handed it down.
    pub(in crate::types) fn event_slot(&self) -> Option<BodyExpressionId> {
        self.event_slot
    }

    /// Whether the body being checked is of a function or a closure whose result is known to be no `Event`: it places no `at` (§13
    /// rule 10).
    pub(in crate::types) fn in_body_that_gives_no_event(&self) -> bool {
        self.context == TypeCheckContext::Function && self.flow.exit.as_ref().and_then(|exit| exit.result.as_ref()).is_some_and(|result| *result != CheckedType::Event)
    }

    /// Hand `expr` down as the one expression that may be an `Event`.
    pub(in crate::types) fn set_event_slot(&mut self, expr: BodyExpressionId) {
        self.event_slot = Some(expr);
    }

    /// Hands the event position of an expression to `parts`, the expressions that give it its value.
    pub(super) fn hand_event_position_to(&mut self, parts: impl IntoIterator<Item = BodyExpressionId>) {
        self.event_parts.extend(parts);
    }

    /// Whether `expr`, about to be typed, stands in an event position: it was handed down as the slot, or as a part of an
    /// expression that stands in one, which makes it the slot.
    pub(super) fn enters_event_position(&mut self, expr: BodyExpressionId) -> bool {
        if self.event_parts.remove(&expr) {
            self.event_slot = Some(expr);
        }
        self.event_slot == Some(expr)
    }

    /// Whether the guard of an event is being typed.
    pub(in crate::types) fn in_guard(&self) -> bool {
        self.in_guard
    }

    /// The right operand of `||` and `&&` begins to be checked as the closure `|| rhs` it is (H.10): a `return` and a `?` in it leave
    /// that closure with a value of `result`, found from the operand when `None` (§1.5.15). Gives the enclosing flow to hand back to
    /// `leave_operand_closure`.
    pub(in crate::types) fn enter_operand_closure(&mut self, result: Option<CheckedType>) -> ValueFlow {
        let inferred = result.is_none();
        self.flow.enter_body(ExitFrame::new(result, inferred))
    }

    /// The right operand of `||` or `&&` is checked: the enclosing flow back, and the exit frame of its closure, with the first
    /// `return` and the `?`s it met while its result was found from the operand.
    pub(in crate::types) fn leave_operand_closure(&mut self, outer: ValueFlow) -> Option<ExitFrame> {
        self.flow.leave_body(outer)
    }

    /// Set whether the guard of an event is being typed, and give what it was.
    pub(in crate::types) fn replace_in_guard(&mut self, in_guard: bool) -> bool {
        std::mem::replace(&mut self.in_guard, in_guard)
    }

    /// Set whether the `where` of a `fn` is being checked.
    pub(in crate::types) fn set_fn_where(&mut self, fn_where: bool) {
        self.fn_where = fn_where;
    }

    /// Mark `binding` as one whose value could not be typed: a read of it is silent.
    pub(in crate::types) fn poison(&mut self, binding: DeclarationId) {
        self.poisoned.insert(binding);
    }

    /// Whether `binding` could not be typed.
    pub(in crate::types) fn is_poisoned(&self, binding: DeclarationId) -> bool {
        self.poisoned.contains(&binding)
    }

    /// The closure the local `decl` is bound to by `let`.
    pub(in crate::types) fn closure_of(&self, decl: DeclarationId) -> Option<BodyExpressionId> {
        self.closure_locals.get(&decl).copied()
    }

    /// The `let` of `binding` holds the generic function `name` writes: its first call instantiates it (§1.4.4).
    pub(in crate::types) fn wait_for_first_call(&mut self, binding: DeclarationId, name: BodyExpressionId) {
        self.pending_functions.insert(binding, vec![name]);
    }

    /// Record that the local `binding` is bound to `closure`.
    pub(in crate::types) fn bind_closure(&mut self, binding: DeclarationId, closure: BodyExpressionId) {
        self.closure_locals.insert(binding, closure);
    }

    /// The initializer of the `let` named `decl`, when it has one.
    pub(in crate::types) fn let_value(&self, decl: DeclarationId) -> Option<BodyExpressionId> {
        self.let_values.get(&decl).copied()
    }

    /// The writes the body makes to the local `decl`.
    pub(in crate::types) fn writes_of(&self, decl: DeclarationId) -> &[WrittenValue] {
        self.places.writes_of(decl)
    }

    /// The type the context expects of the call `expr`, handed down by `check_as`; taken once, and only by `expr`: a call nested in
    /// it (the receiver of a method call) leaves it for the call it was handed down for.
    pub(in crate::types) fn take_expected_call_type(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        self.call_expected.remove(&expr)
    }

    /// Whether the type expected of the call `expr` is the one of the operator it is an operand of.
    pub(in crate::types) fn is_offered_its_type(&self, expr: BodyExpressionId) -> bool {
        self.offered_operand == Some(expr)
    }

    /// The types the call `expr`, an argument at a `Lift` position, may take, when it is one; taken once with the type it is
    /// expected to have, which it replaces.
    pub(in crate::types) fn take_deferred_call(&mut self, expr: BodyExpressionId) -> Option<LiftAlternatives> {
        let site = self.deferred_call.take().filter(|site| site.argument == expr)?;
        self.call_expected.remove(&expr);
        Some(site.alternatives)
    }

    /// Hands the type the context expects of the call `expr` back, for the call that reads it after another read it.
    pub(in crate::types) fn restore_expected_call_type(&mut self, expr: BodyExpressionId, expected: CheckedType) {
        self.call_expected.insert(expr, expected);
    }

    /// Start checking `decl`: it is the owner, with no control state yet.
    pub(in crate::types) fn begin_declaration(&mut self, decl: DeclarationId) {
        self.owner = Some(decl);
        self.flow = ValueFlow::default();
    }

    /// Start checking a function: its own result for `return`.
    pub(in crate::types) fn begin_function(&mut self, exit: ExitFrame) {
        self.context = TypeCheckContext::Function;
        self.flow.exit = Some(exit);
    }

    /// The set of deferred locals assigned so far.
    pub(in crate::types) fn assigned(&self) -> Assigned {
        self.flow.assigned.clone()
    }

    /// Put back the set of deferred locals assigned, as it was before a branch.
    pub(in crate::types) fn restore_assigned(&mut self, assigned: Assigned) {
        self.flow.assigned = assigned;
    }

    /// The locals assigned in the body, once the check is done.
    pub(in crate::types) fn into_assigned(self) -> BTreeSet<DeclarationId> {
        self.places.into_assigned()
    }

    /// Set the state of the declaration being checked aside for a module checked ahead of the queue: a module context,
    /// no event open, no control state.
    pub(in crate::types) fn save(&mut self) -> SavedValues {
        let saved = SavedValues { owner: self.owner, context: self.context, event_slot: self.event_slot, in_guard: self.in_guard, fn_where: self.fn_where, flow: std::mem::take(&mut self.flow) };
        self.context = TypeCheckContext::Module;
        self.event_slot = None;
        self.in_guard = false;
        self.fn_where = false;
        saved
    }

    /// Put back the state [`ValueTables::save`] set aside.
    pub(in crate::types) fn restore(&mut self, saved: SavedValues) {
        self.owner = saved.owner;
        self.context = saved.context;
        self.event_slot = saved.event_slot;
        self.in_guard = saved.in_guard;
        self.fn_where = saved.fn_where;
        self.flow = saved.flow;
    }
}
