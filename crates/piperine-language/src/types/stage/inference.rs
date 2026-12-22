//! The stage of every typed expression (Part I §3, P4.1), by one rule: an expression has the latest stage of its parts and
//! of the declaration it names or calls. What a declaration carries:
//!
//! - called, written `#[stage(S)]` (an intrinsic item of `std`): the later of `S` and the stage of each input whose
//!   parameter writes no `#[stage]` limit, the receiver of a method included; an input with a limit is judged against it,
//!   not folded into the result;
//! - a function value (a function named as a value, a closure): `const` itself, holding what its call reads, its effect and
//!   the function values its call yields (a closure's, its body and its own `return`s, as a function body's);
//!   an expression holds the function values of its parts part by part (`held.rs`), and they reach only a call that calls
//!   one or is given one in an argument, at any depth;
//! - a param: `param`;
//! - a `let`, a pattern binding, a `const`: the stage of the value it stands for;
//! - a function with a body: the stage of what its body reads, each of its parameters `const`, since the arguments of a call
//!   are its parts ("the stage of a function's result is the latest stage of what the call reads");
//! - a module with a result: the stage of its result, each of its ports `const` likewise;
//! - a discrete carrier: the latest stage `#[stage(S)]` declares on a trait its nature implements, its supertraits included;
//! - anything else (an intrinsic item that writes no stage, a parameter, a closure parameter, a type): `const`.
//!
//! A recursive call reads nothing its body does not already read, so a declaration whose value is being decided carries
//! `const` to the calls inside it; a stage decided under such a cut is not kept until the cut declaration is decided.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{LanguageItem, BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, PomResolution};
use crate::stack::Stack;
use crate::types::{Callee, CheckedType, Types};

use super::held::{FunctionFlow, Held, HeldValues, PartPath, PartPaths, PartStep};
use super::{BindingValues, Stage, StageContract};

/// Why an expression has its stage: the one part, declaration or value that set it. The first part of the latest stage is
/// the one kept. Of a function value held at a path, why a call of it reads what it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum StageCause {
    /// Nothing the expression reads is later than `const`.
    Nothing,
    /// A part of the compound expression has the stage.
    Part(BodyExpressionId),
    /// The declaration the expression names or calls carries the stage itself: `#[stage(S)]`, a param, a carrier.
    Declared(DeclarationId),
    /// The expression names or calls a declaration whose value has the stage: a binding, a `const`, a function's body, a
    /// module's result.
    Through(DeclarationId),
    /// Of a closure: a call of it reads what this part of its body reads.
    Body(BodyExpressionId),
    /// Of a function value read through this declaration (a binding, a function's result): the one its value holds at this
    /// path.
    Holds(DeclarationId, PartPath),
    /// Of a function value a compound holds: the one this part holds at this path.
    Held(BodyExpressionId, PartPath),
    /// The call calls, or is given, the function value this part holds at this path, and reads what a call of it reads.
    Calls(BodyExpressionId, PartPath),
}

/// Why an expression has the effect *emits* (P4.2): the one effect, tracked through calls beside the stage, and why a call
/// of a function value held at a path emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum EmitCause {
    /// A part of the compound expression emits.
    Part(BodyExpressionId),
    /// The expression calls the declaration that writes a record.
    Called(DeclarationId),
    /// The expression calls a declaration whose body emits, or reads the value of one that emits.
    Through(DeclarationId),
    /// Of a closure: a call of it emits, because this part of its body does.
    Body(BodyExpressionId),
    /// Of a function value read through this declaration: the one its value holds at this path emits when called.
    Holds(DeclarationId, PartPath),
    /// Of a function value a compound holds: the one this part holds at this path emits when called.
    Held(BodyExpressionId, PartPath),
    /// The call calls, or is given, the function value this part holds at this path, which emits when called.
    Calls(BodyExpressionId, PartPath),
}

/// The stage of an expression and why it has it, whether it emits, and the function values it holds part by part (what a
/// call of each reads, which reaches only a call that calls it or is given it).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Staged {
    /// The latest stage of what the expression reads.
    stage: Stage,
    /// What set it.
    cause: StageCause,
    /// Why it emits; `None` when nothing it calls does.
    emits: Option<EmitCause>,
    /// The function values it holds, by the path of their part.
    held: HeldValues,
}

impl Staged {
    /// The stage of an expression that reads nothing later than `const` and holds no function value.
    fn constant() -> Staged {
        Staged::reading(Stage::Const, StageCause::Nothing)
    }

    /// An expression of stage `stage` for `cause`, holding no function value and emitting for nothing.
    fn reading(stage: Stage, cause: StageCause) -> Staged {
        Staged { stage, cause, emits: None, held: HeldValues::default() }
    }

    /// The later of the two; on a tie the first, so the cause kept is the first part of the latest stage. The effect is
    /// the first one either has; the function values held are those of both.
    fn latest(mut self, other: Staged) -> Staged {
        if other.stage > self.stage {
            (self.stage, self.cause) = (other.stage, other.cause);
        }
        self.emits = self.emits.or(other.emits);
        self.held.join(&other.held);
        self
    }

    /// What `part`, of this stage, gives the compound it is a part of: its stage and its effect, as a part, and no function
    /// value (which reaches only what yields its part, or a call).
    fn as_part(&self, part: BodyExpressionId) -> Staged {
        Staged { emits: self.emits.map(|_| EmitCause::Part(part)), ..Staged::reading(self.stage, StageCause::Part(part)) }
    }

    /// The same stage, without the effect: a read of a name is no call (a function value it holds still holds its effect).
    fn without_effect(self) -> Staged {
        Staged { emits: None, ..self }
    }

    /// The same stage, emitting for `cause` when it did not emit already.
    fn emitting(self, cause: EmitCause) -> Staged {
        Staged { emits: self.emits.or(Some(cause)), ..self }
    }
}

/// The stage of the value of a declaration read through: the latest stage of its roots and the root that has it, the last
/// one of that stage, so the chain of a function's body follows its result; and the function values the value yields.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ValueStage {
    /// The latest stage among the roots.
    stage: Stage,
    /// The last root of that stage; `None` when the value is `const`.
    root: Option<BodyExpressionId>,
    /// The first root that emits.
    emitting_root: Option<BodyExpressionId>,
    /// The function values the value yields, each held by the root it comes from at its path.
    held: HeldValues,
}

/// One step of the chain from an expression to what sets its stage (P4.3: the message of a position names the chain).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageLink {
    /// Read through this declaration: a `let`, a pattern binding, a `const`, a function's body or a module's result.
    Through(DeclarationId),
    /// The expression names or calls the declaration that carries the stage itself: `#[stage(S)]`, a param or a carrier.
    Leaf {
        /// The expression that names or calls it.
        expression: BodyExpressionId,
        /// The declaration that carries the stage.
        declaration: DeclarationId,
    },
}

/// Where a walk of a chain stands: at the expression itself, or at the function value it holds at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ChainPlace {
    /// The expression's own stage or effect.
    Value(BodyExpressionId),
    /// The function value the expression holds at the path.
    Held(BodyExpressionId, PartPath),
}

/// The stages a check decided: of each typed expression, and of each declaration's value read through.
#[derive(Debug, Clone, Default)]
pub(in crate::types) struct StageTable {
    /// The stage of each expression and why.
    expressions: BTreeMap<BodyExpressionId, Staged>,
    /// What each expression decided under a recursive cut was when it was decided (the cut declaration read as `const`): not its
    /// stage, which is decided again where the cut is settled, but why it has the one it had, so a chain walks through it.
    /// Pinned by `a_for_pattern_binds_an_element_of_what_it_iterates` (without it the row 7 chain ends at `s`, short of the leaf).
    under_cut: BTreeMap<BodyExpressionId, Staged>,
    /// The stage of the value of each declaration read through.
    values: BTreeMap<DeclarationId, ValueStage>,
    /// Every path into a value the inference met.
    paths: PartPaths,
}

impl StageTable {
    /// The stage of `expr`; `None` for an expression the inference did not reach.
    pub(in crate::types) fn stage(&self, expr: BodyExpressionId) -> Option<Stage> {
        self.expressions.get(&expr).map(|staged| staged.stage)
    }

    /// The expression's decision for a chain: the one it had under a recursive cut, which reads the cut declaration as `const`
    /// and so never leads back to it, else the stage kept. A chain that followed the stage kept of a part that reads the
    /// declaration being walked would turn on itself and end before the leaf.
    fn decided(&self, expr: BodyExpressionId) -> Option<&Staged> {
        self.under_cut.get(&expr).or_else(|| self.expressions.get(&expr))
    }

    /// Why `expr` has its stage; `None` for an expression the inference did not reach.
    pub(in crate::types) fn cause(&self, expr: BodyExpressionId) -> Option<StageCause> {
        self.decided(expr).map(|staged| staged.cause)
    }

    /// The root of the value of `declaration` that sets its stage; `None` when the value is `const` or was not decided.
    pub(in crate::types) fn value_root(&self, declaration: DeclarationId) -> Option<BodyExpressionId> {
        self.values.get(&declaration).and_then(|value| value.root)
    }

    /// Why `expr` emits; `None` when it does not.
    pub(in crate::types) fn emission(&self, expr: BodyExpressionId) -> Option<EmitCause> {
        self.decided(expr).and_then(|staged| staged.emits)
    }

    /// The function value `expr` holds at `path`, if any.
    fn held(&self, expr: BodyExpressionId, path: PartPath) -> Option<Held> {
        self.decided(expr).and_then(|staged| staged.held.at(path))
    }

    /// The function value the value of `declaration` holds at `path`, if any.
    fn value_held(&self, declaration: DeclarationId, path: PartPath) -> Option<Held> {
        self.values.get(&declaration).and_then(|value| value.held.at(path))
    }

    /// The chain from `expr` to the call of `emit` it reaches, outermost first: each declaration read through, then the leaf.
    /// A function value called or given to a call is followed into what its call runs.
    pub(in crate::types) fn emit_chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let mut place = ChainPlace::Value(expr);
        while visited.insert(place) {
            let (at, cause) = match place {
                ChainPlace::Value(at) => (at, self.emission(at)),
                ChainPlace::Held(at, path) => (at, self.held(at, path).and_then(|held| held.emits)),
            };
            place = match cause {
                None => break,
                Some(EmitCause::Part(part)) => ChainPlace::Value(part),
                Some(EmitCause::Body(part)) => ChainPlace::Value(part),
                Some(EmitCause::Calls(part, path) | EmitCause::Held(part, path)) => ChainPlace::Held(part, path),
                Some(EmitCause::Called(declaration)) => {
                    links.push(StageLink::Leaf { expression: at, declaration });
                    break;
                }
                Some(EmitCause::Through(declaration)) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.values.get(&declaration).and_then(|value| value.emitting_root) else { break };
                    ChainPlace::Value(root)
                }
                Some(EmitCause::Holds(declaration, path)) => {
                    links.push(StageLink::Through(declaration));
                    match self.value_held(declaration, path).and_then(|held| held.emits) {
                        Some(EmitCause::Held(root, root_path)) => ChainPlace::Held(root, root_path),
                        _ => break,
                    }
                }
            };
        }
        links
    }

    /// The latest stage a call of a function value `expr` holds reads, at any path (`const` for a value that holds none);
    /// `None` for an expression the inference did not reach. The content stage (`content.rs`) reads it.
    pub(in crate::types) fn held_stage(&self, expr: BodyExpressionId) -> Option<Stage> {
        self.expressions.get(&expr).map(|staged| staged.held.iter().fold(Stage::Const, |latest, (_, held)| latest.latest(held.stage)))
    }

    /// The chain from `expr` to what a call of the latest function value it holds reads, outermost first: each declaration
    /// read through, then the leaf. Empty when it holds none that reads later than `const`.
    pub(in crate::types) fn held_chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        let Some(staged) = self.expressions.get(&expr) else { return Vec::new() };
        let latest = staged.held.iter().filter(|(_, held)| held.stage > Stage::Const).max_by_key(|(_, held)| held.stage);
        latest.map_or_else(Vec::new, |(path, _)| self.chain_from(ChainPlace::Held(expr, path)))
    }

    /// The chain from `expr` to what sets its stage, outermost first: each declaration read through, then the leaf. Empty
    /// for a `const` expression. A function value called or given to a call is followed into what its call reads.
    pub(in crate::types) fn chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        self.chain_from(ChainPlace::Value(expr))
    }

    /// The chain from `place`, the expression's own stage or a function value it holds, to what sets it.
    fn chain_from(&self, start: ChainPlace) -> Vec<StageLink> {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let mut place = start;
        while visited.insert(place) {
            let (at, cause) = match place {
                ChainPlace::Value(at) => (at, self.cause(at)),
                ChainPlace::Held(at, path) => (at, self.held(at, path).map(|held| held.cause)),
            };
            place = match cause {
                None | Some(StageCause::Nothing) => break,
                Some(StageCause::Part(part) | StageCause::Body(part)) => ChainPlace::Value(part),
                Some(StageCause::Calls(part, path) | StageCause::Held(part, path)) => ChainPlace::Held(part, path),
                Some(StageCause::Declared(declaration)) => {
                    links.push(StageLink::Leaf { expression: at, declaration });
                    break;
                }
                Some(StageCause::Through(declaration)) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.value_root(declaration) else { break };
                    ChainPlace::Value(root)
                }
                Some(StageCause::Holds(declaration, path)) => {
                    links.push(StageLink::Through(declaration));
                    match self.value_held(declaration, path).map(|held| held.cause) {
                        Some(StageCause::Held(root, root_path)) => ChainPlace::Held(root, root_path),
                        _ => break,
                    }
                }
            };
        }
        links
    }
}

/// Decides the stage of typed expressions over the tables of a check, which it only reads.
pub(in crate::types) struct StageInference<'a, 'd> {
    /// The design being checked.
    design: &'d Design,
    /// What the check found: the callee of each call.
    types: &'a Types<'d>,
    /// The value each binding stands for.
    bindings: &'a BindingValues,
    /// What is decided so far.
    table: StageTable,
    /// The declarations whose value is being decided.
    open: BTreeSet<DeclarationId>,
    /// The open declarations met while deciding the current expression or value, which carried `const` there.
    recursive_reads: BTreeSet<DeclarationId>,
}

impl<'a, 'd> StageInference<'a, 'd> {
    /// An inference over the check `types` of `design`, with the bindings of the design.
    pub(in crate::types) fn new(design: &'d Design, types: &'a Types<'d>, bindings: &'a BindingValues) -> Self {
        StageInference { design, types, bindings, table: StageTable::default(), open: BTreeSet::new(), recursive_reads: BTreeSet::new() }
    }

    /// The stage of each of `expressions`, and of everything deciding them needed.
    pub(in crate::types) fn of_every(mut self, expressions: impl IntoIterator<Item = BodyExpressionId>) -> StageTable {
        for expr in expressions {
            self.staged(expr);
        }
        self.table
    }

    /// The stage of `expr`, decided once.
    fn staged(&mut self, expr: BodyExpressionId) -> Staged {
        if let Some(known) = self.table.expressions.get(&expr) {
            return known.clone();
        }
        let outer = std::mem::take(&mut self.recursive_reads);
        let staged = Stack::deep(|| self.decide(expr));
        let inner = std::mem::replace(&mut self.recursive_reads, outer);
        if inner.is_empty() {
            self.table.expressions.insert(expr, staged.clone());
        } else {
            self.table.under_cut.entry(expr).or_insert_with(|| staged.clone());
        }
        self.recursive_reads.extend(inner);
        staged
    }

    /// The latest stage of what `expr` names or calls and of its parts, and the function values it holds.
    fn decide(&mut self, expr: BodyExpressionId) -> Staged {
        let design = self.design;
        let mut staged = self.own(expr);
        let limited = self.limited_inputs(expr);
        let kind = &design.expression_node(expr).kind;
        for part in BodyWalk::new(design).expression_children(kind) {
            let part_staged = self.staged(part);
            let gives = self.part_gives(kind, part, &part_staged, limited.contains(&part));
            staged = staged.latest(gives);
        }
        if let BodyExpressionKind::Loop { body } = kind {
            staged.held.join(&self.break_values(body));
        }
        staged
    }

    /// The function values the `break`s of the `loop` whose body is `body` give it: a `loop` yields the join of the values of
    /// its `break`s, as a block yields its tail.
    fn break_values(&mut self, body: &crate::pom::BlockNode) -> HeldValues {
        let mut held = HeldValues::default();
        for value in FunctionFlow::breaks_of_loop(self.design, body) {
            let root_held = self.staged(value).held;
            held.join(&self.kept(value, &root_held, None));
        }
        held
    }

    /// What `part` (of stage `part_staged`) gives the expression of kind `kind` it is a part of: its stage and effect as a
    /// part (a limited input of a call, its effect alone), or for the body of a closure the function value the closure is;
    /// the function values the part holds where the expression yields them, under the step it takes into the part; and for
    /// a call, what a call of each function value it calls or is given reads, and its effect.
    fn part_gives(&mut self, kind: &BodyExpressionKind, part: BodyExpressionId, part_staged: &Staged, limited: bool) -> Staged {
        if matches!(kind, BodyExpressionKind::Closure { .. }) {
            return self.closure_value(part, part_staged);
        }
        let mut gives = part_staged.as_part(part);
        if limited {
            gives = Staged { emits: gives.emits, ..Staged::constant() };
        }
        match FunctionFlow::of(self.design, kind, part) {
            FunctionFlow::Kept(step) => gives.held = self.kept(part, &part_staged.held, step),
            FunctionFlow::Taken(step) => gives.held = self.taken(part, &part_staged.held, &[step]),
            FunctionFlow::Called => {
                gives = gives.latest(self.calling(part, &part_staged.held, Some(PartPaths::WHOLE)));
                gives.held = self.taken(part, &part_staged.held, &[PartStep::Result]);
            }
            FunctionFlow::Given => gives = gives.latest(self.calling(part, &part_staged.held, None)),
            FunctionFlow::Dropped => {}
        }
        gives
    }

    /// The function value a closure is, whose body `body` has the stage `body_staged`: its call reads and emits what the
    /// body does, and yields what the body and each of its own `return`s hold, under the step [`PartStep::Result`].
    fn closure_value(&mut self, body: BodyExpressionId, body_staged: &Staged) -> Staged {
        let call = Held { stage: body_staged.stage, cause: StageCause::Body(body), emits: body_staged.emits.map(|_| EmitCause::Body(body)) };
        let mut held = HeldValues::single(PartPaths::WHOLE, call);
        for root in FunctionFlow::yields_of_closure(self.design, body) {
            let root_held = self.staged(root).held;
            held.join(&self.kept(root, &root_held, Some(PartStep::Result)));
        }
        Staged { held, ..Staged::constant() }
    }

    /// The function value whose call is `call` (a named function's): its call reads and emits what `call` does, and yields
    /// what `call` holds, under the step [`PartStep::Result`]. A function named as a value reads nothing until it is called.
    fn function_value(&mut self, call: Staged) -> Staged {
        let mut held = HeldValues::single(PartPaths::WHOLE, Held { stage: call.stage, cause: call.cause, emits: call.emits });
        for (path, value) in call.held.iter() {
            held.join_at(self.table.paths.within(PartStep::Result, path), value);
        }
        Staged { held, ..Staged::constant() }
    }

    /// The function values `part` holds, kept by the compound that yields it, each under `step` when the compound holds the
    /// part at a step (a tuple component, a field, an element).
    fn kept(&mut self, part: BodyExpressionId, held: &HeldValues, step: Option<PartStep>) -> HeldValues {
        let mut kept = HeldValues::default();
        for (path, value) in held.iter() {
            let at = match &step {
                Some(step) => self.table.paths.within(step.clone(), path),
                None => path,
            };
            kept.join_at(at, Held { stage: value.stage, cause: StageCause::Held(part, path), emits: value.emits.map(|_| EmitCause::Held(part, path)) });
        }
        kept
    }

    /// The function values assigned to a field or an element of the binding `declaration`, each held at the part it was
    /// assigned to (Part I §3): a call of that part reads them as it reads what the value was bound with.
    fn held_by_assigned_parts(&mut self, declaration: DeclarationId) -> HeldValues {
        let assigned: Vec<(BodyExpressionId, Vec<PartStep>)> = self.bindings.parts_assigned_to(declaration).to_vec();
        // a binding that takes a part of its value holds what is assigned to it under the steps to that part
        let taken: Vec<PartStep> = self.bindings.part_of(declaration).map_or_else(Vec::new, <[PartStep]>::to_vec);
        let mut kept = HeldValues::default();
        for (right, steps) in assigned {
            let held = self.staged(right).held;
            for (path, value) in held.iter() {
                let at = taken.iter().chain(&steps).rev().fold(path, |path, step| self.table.paths.within(step.clone(), path));
                kept.join_at(at, Held { stage: value.stage, cause: StageCause::Held(right, path), emits: value.emits.map(|_| EmitCause::Held(right, path)) });
            }
        }
        kept
    }

    /// The function values `part` holds under `steps`, as a read of that part yields them.
    fn taken(&mut self, part: BodyExpressionId, held: &HeldValues, steps: &[PartStep]) -> HeldValues {
        let mut taken = HeldValues::default();
        for (path, value) in held.iter() {
            if let Some(rest) = self.table.paths.under(path, steps) {
                taken.join_at(rest, Held { stage: value.stage, cause: StageCause::Held(part, path), emits: value.emits.map(|_| EmitCause::Held(part, path)) });
            }
        }
        taken
    }

    /// What a call reads and emits through the function values `part` holds: the one at `called` when the call calls the
    /// part, every one when it is given the part.
    fn calling(&self, part: BodyExpressionId, held: &HeldValues, called: Option<PartPath>) -> Staged {
        let mut reads = Staged::constant();
        for (path, value) in held.iter().filter(|(path, _)| called.is_none_or(|called| called == *path)) {
            let call = Staged { emits: value.emits.map(|_| EmitCause::Calls(part, path)), ..Staged::reading(value.stage, StageCause::Calls(part, path)) };
            reads = reads.latest(call);
        }
        reads
    }

    /// The inputs of the call `expr` that are not folded into its stage: when the item it calls declares the stage of its
    /// result, each argument whose parameter writes a `#[stage]` limit, which is judged against that limit instead. Every
    /// other input, the receiver of a method included, is a part like any.
    fn limited_inputs(&self, expr: BodyExpressionId) -> BTreeSet<BodyExpressionId> {
        let design = self.design;
        let Some(callee) = self.called(expr) else { return BTreeSet::new() };
        let contract = StageContract::of(design, callee);
        if contract.result().is_none() {
            return BTreeSet::new();
        }
        let Some(slots) = self.types.binding(expr) else { return BTreeSet::new() };
        let parameters = design.declaration_data(callee).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_)));
        slots.iter().zip(parameters).filter_map(|(slot, parameter)| slot.filter(|_| contract.limit(parameter).is_some())).collect()
    }

    /// The stage `expr` has of its own: the later of what the declaration it names carries and what the one it calls does.
    fn own(&mut self, expr: BodyExpressionId) -> Staged {
        let named = self.named(expr).map_or_else(Staged::constant, |declaration| self.carried(declaration).without_effect());
        let called = self.called(expr).map_or_else(Staged::constant, |declaration| self.contract(declaration));
        named.latest(called)
    }

    /// The declaration a path or a field read names.
    fn named(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let resolution = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => self.design.path_node(*path).segments.last()?.resolution,
            BodyExpressionKind::Field { resolution, .. } => *resolution,
            _ => return None,
        };
        match resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }

    /// The declaration a call, a method call or an operator calls: the callee the check recorded, else the declaration
    /// the callee's name or the method's name resolves to.
    fn called(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match self.types.callee(expr) {
            Some(Callee::Function(declaration) | Callee::Module(declaration) | Callee::Method(declaration)) => Some(declaration),
            Some(Callee::Bound { item }) => Some(item),
            Some(Callee::Core(item)) => self.design.language_items().declaration(item),
            None => match &self.design.expression_node(expr).kind {
                BodyExpressionKind::MethodCall { resolution: PomResolution::Declaration(declaration), .. } => Some(*declaration),
                BodyExpressionKind::Call { callee, .. } => self.named(*callee),
                _ => None,
            },
        }
    }

    /// The stage a read of `declaration` carries, and the function values it holds.
    fn carried(&mut self, declaration: DeclarationId) -> Staged {
        let assigned: Vec<(BodyExpressionId, bool)> = self.bindings.assigned_to(declaration).to_vec();
        // which of its values a local holds is decided by the conditions that reach its assignments
        let reaching: Vec<BodyExpressionId> = self.bindings.reaching(declaration).to_vec();
        if let Some(value) = self.bindings.value_of(declaration) {
            // a local's value is the join of its initial value and of every value assigned to it (§1.2.11)
            let roots = std::iter::once(value).chain(assigned.iter().map(|(right, _)| *right)).chain(reaching.iter().copied()).collect();
            let yields = std::iter::once(value).chain(assigned.iter().filter(|(_, plain)| *plain).map(|(right, _)| *right)).collect();
            let staged = self.through(declaration, roots, yields);
            return self.binding_part(declaration, staged);
        }
        if !assigned.is_empty() || !self.bindings.parts_assigned_to(declaration).is_empty() {
            let yields = assigned.iter().filter(|(_, plain)| *plain).map(|(right, _)| *right).collect();
            return self.through(declaration, assigned.iter().map(|(right, _)| *right).chain(reaching).collect(), yields);
        }
        match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(_) => Staged::reading(Stage::Param, StageCause::Declared(declaration)),
            DeclarationKind::Const(constant) => constant.value.map_or_else(Staged::constant, |value| self.through(declaration, vec![value], vec![value])),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => self.carrier(declaration),
            // a function named as a value is a function value, as a closure is: it holds what its call would read and the
            // effect its call has
            DeclarationKind::Fn(_) => {
                let call = self.contract(declaration);
                self.function_value(call)
            }
            _ => Staged::constant(),
        }
    }

    /// `staged`, read through the binding `binding`, with the function values of the part of its value the binding takes:
    /// those under the steps it takes, or, for a part no step names, every one as the value itself.
    fn binding_part(&mut self, binding: DeclarationId, staged: Staged) -> Staged {
        let held = match self.bindings.part_of(binding) {
            Some([]) => return staged,
            Some(steps) => {
                let steps = steps.to_vec();
                let mut taken = HeldValues::default();
                for (path, value) in staged.held.iter() {
                    if let Some(rest) = self.table.paths.under(path, &steps) {
                        taken.join_at(rest, value);
                    }
                }
                taken
            }
            None => {
                let mut any = HeldValues::default();
                staged.held.iter().for_each(|(_, value)| any.join_at(PartPaths::WHOLE, value));
                any
            }
        };
        Staged { held, ..staged }
    }

    /// The stage a call of `declaration` carries, its arguments aside, the function values its result holds, and the effect
    /// it has: it emits when it writes a record, or when the body it runs does.
    fn contract(&mut self, declaration: DeclarationId) -> Staged {
        let staged = self.contract_stage(declaration);
        if self.design.language_items().item(declaration).is_some_and(LanguageItem::writes_record) {
            return staged.emitting(EmitCause::Called(declaration));
        }
        staged
    }

    /// The stage a call of `declaration` carries, its arguments aside, and the function values its result holds.
    fn contract_stage(&mut self, declaration: DeclarationId) -> Staged {
        if let Some(stage) = StageContract::of(self.design, declaration).result() {
            return Staged::reading(stage, StageCause::Declared(declaration));
        }
        let design = self.design;
        match &design.declaration_data(declaration).kind {
            DeclarationKind::Fn(function) => match &function.body {
                Some(body) => {
                    let walk = BodyWalk::new(design);
                    let yields = FunctionFlow::yields_of_block(design, body);
                    self.through(declaration, walk.block_expressions(body), yields)
                }
                None => Staged::constant(),
            },
            DeclarationKind::Module(module) => module.result.map_or_else(Staged::constant, |result| self.through(declaration, vec![result], vec![result])),
            _ => Staged::constant(),
        }
    }

    /// The stage of the value of `declaration`, the latest stage of `roots`, and the function values it holds, those of
    /// `yields` (what the value is: the tail and the `return`s of a body), decided once; a declaration being decided
    /// carries `const` to the reads inside it.
    fn through(&mut self, declaration: DeclarationId, roots: Vec<BodyExpressionId>, yields: Vec<BodyExpressionId>) -> Staged {
        let value = match self.table.values.get(&declaration) {
            Some(known) => known.clone(),
            None => {
                if !self.open.insert(declaration) {
                    self.recursive_reads.insert(declaration);
                    return Staged::constant();
                }
                let outer = std::mem::take(&mut self.recursive_reads);
                let mut value = self.value_of(roots, yields);
                let assigned_parts = self.held_by_assigned_parts(declaration);
                value.held.join(&assigned_parts);
                self.open.remove(&declaration);
                let mut inner = std::mem::replace(&mut self.recursive_reads, outer);
                inner.remove(&declaration);
                if inner.is_empty() {
                    self.table.values.insert(declaration, value.clone());
                }
                self.recursive_reads.extend(inner);
                value
            }
        };
        let mut held = HeldValues::default();
        for (path, root) in value.held.iter() {
            held.join_at(path, Held { stage: root.stage, cause: StageCause::Holds(declaration, path), emits: root.emits.map(|_| EmitCause::Holds(declaration, path)) });
        }
        let emits = value.emitting_root.map(|_| EmitCause::Through(declaration));
        let (stage, cause) = match value.stage {
            Stage::Const => (Stage::Const, StageCause::Nothing),
            stage => (stage, StageCause::Through(declaration)),
        };
        Staged { stage, cause, emits, held }
    }

    /// The value of a declaration whose roots are `roots` and which is what `yields` are.
    fn value_of(&mut self, roots: Vec<BodyExpressionId>, yields: Vec<BodyExpressionId>) -> ValueStage {
        let mut value = ValueStage { stage: Stage::Const, root: None, emitting_root: None, held: HeldValues::default() };
        for root in roots {
            let staged = self.staged(root);
            if value.emitting_root.is_none() && staged.emits.is_some() {
                value.emitting_root = Some(root);
            }
            if staged.stage >= value.stage && staged.stage > Stage::Const {
                (value.root, value.stage) = (Some(root), staged.stage);
            }
        }
        for root in yields {
            let staged = self.staged(root);
            let kept = self.kept(root, &staged.held, None);
            value.held.join(&kept);
        }
        value
    }

    /// The stage a read of the port or signal `declaration` carries: for a discrete carrier, the latest stage declared on a
    /// trait its nature implements; `const` for a node, which is read only through a probe.
    fn carrier(&self, declaration: DeclarationId) -> Staged {
        let Some(CheckedType::Carrier { nature, .. }) = self.types.carrier(declaration).map(CheckedType::innermost) else { return Staged::constant() };
        match self.nature_stage(*nature) {
            Some(stage) => Staged::reading(stage, StageCause::Declared(declaration)),
            None => Staged::constant(),
        }
    }

    /// The latest stage `#[stage(S)]` declares on the traits `nature` implements and their supertraits.
    fn nature_stage(&self, nature: DeclarationId) -> Option<Stage> {
        let mut pending: Vec<DeclarationId> = self.design.impls_of(nature).into_iter().filter_map(|implementation| self.implemented_trait(implementation)).collect();
        let mut visited = BTreeSet::new();
        let mut latest = None;
        while let Some(trait_declaration) = pending.pop() {
            if !visited.insert(trait_declaration) {
                continue;
            }
            latest = latest.max(Stage::declared_by(self.design, trait_declaration));
            if let DeclarationKind::Trait(data) = &self.design.declaration_data(trait_declaration).kind {
                pending.extend(data.supertraits.iter().filter_map(|path| self.path_declaration(*path)));
            }
        }
        latest
    }

    /// The trait the `impl` block `implementation` implements; `None` for an inherent `impl`.
    fn implemented_trait(&self, implementation: DeclarationId) -> Option<DeclarationId> {
        match &self.design.declaration_data(implementation).kind {
            DeclarationKind::Impl(data) => data.trait_.and_then(|path| self.path_declaration(path)),
            _ => None,
        }
    }

    /// The declaration the path `path` resolves to.
    fn path_declaration(&self, path: crate::pom::PathId) -> Option<DeclarationId> {
        match self.design.path_node(path).segments.last()?.resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }
}
