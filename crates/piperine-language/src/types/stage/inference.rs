//! The stage of every typed expression (Part I §3, P4.1), by one rule: an expression has the latest stage of its parts and
//! of the declaration it names or calls. What a declaration carries:
//!
//! - called, written `#[stage(S)]` (an intrinsic item of `std`): the later of `S` and the stage of each input whose
//!   parameter writes no `#[stage]` limit, the receiver of a method included; an input with a limit is judged against it,
//!   not folded into the result;
//! - a function value (a function named as a value, a closure, a binding or a compound that holds one): `const` itself,
//!   carrying beside it what its call reads and its effect, which reach only a call that calls it or is given it as an
//!   argument;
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

use super::{BindingValues, Stage, StageContract};

/// Why an expression has its stage: the one part, declaration or value that set it. The first part of the latest stage is
/// the one kept.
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
    /// Of a function value (a closure): what its call reads is what this part of its body reads.
    Body(BodyExpressionId),
    /// Of a function value read through this declaration (a binding, or a function's result): what its call reads.
    Holds(DeclarationId),
    /// The call calls, or is given, this part, a function value, and reads what a call of it reads.
    Calls(BodyExpressionId),
}

/// Why an expression has the effect *emits* (P4.2): the one effect, tracked through calls beside the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum EmitCause {
    /// A part of the compound expression emits.
    Part(BodyExpressionId),
    /// The expression calls the declaration that writes a record.
    Called(DeclarationId),
    /// The expression calls a declaration whose body emits, or reads the value of one that emits.
    Through(DeclarationId),
    /// A function value (a closure) emits when it is called, because this part of its body does.
    Body(BodyExpressionId),
    /// A function value read through this declaration (a binding, or a function's result) emits when it is called.
    Holds(DeclarationId),
    /// The call is given, or calls, this part, a function value that emits when it is called.
    Calls(BodyExpressionId),
}

/// The stage of an expression and why it has it, and whether it emits; and, for a function value, the same of what a call
/// of it reads, which reaches only where the value is called or given to a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Staged {
    /// The latest stage of what the expression reads.
    stage: Stage,
    /// What set it.
    cause: StageCause,
    /// Why it emits; `None` when nothing it calls does.
    emits: Option<EmitCause>,
    /// The latest stage a call of the function value it is reads; `const` for a value that is no function value.
    called_stage: Stage,
    /// What set `called_stage`.
    called_cause: StageCause,
    /// Why the function value it is emits when called; `None` for a value that is no function value or does not.
    when_called: Option<EmitCause>,
}

impl Staged {
    /// The stage of an expression that reads nothing later than `const`.
    const CONST: Staged = Staged { stage: Stage::Const, cause: StageCause::Nothing, emits: None, called_stage: Stage::Const, called_cause: StageCause::Nothing, when_called: None };

    /// An expression of stage `stage` for `cause`, no function value and emitting for nothing.
    fn reading(stage: Stage, cause: StageCause) -> Staged {
        Staged { stage, cause, ..Staged::CONST }
    }

    /// The later of the two; on a tie the first, so the cause kept is the first part of the latest stage. The effect is
    /// the first one either has.
    fn latest(self, other: Staged) -> Staged {
        let (stage, cause) = if other.stage > self.stage { (other.stage, other.cause) } else { (self.stage, self.cause) };
        let (called_stage, called_cause) = if other.called_stage > self.called_stage { (other.called_stage, other.called_cause) } else { (self.called_stage, self.called_cause) };
        let (emits, when_called) = (self.emits.or(other.emits), self.when_called.or(other.when_called));
        Staged { stage, cause, emits, called_stage, called_cause, when_called }
    }

    /// The function value whose call reads what `self` reads: a function named as a value reads nothing until it is called.
    fn as_called(self) -> Staged {
        Staged { called_stage: self.stage, called_cause: self.cause, when_called: self.emits, ..Staged::CONST }
    }

    /// What `part`, of this stage, gives the compound it is a part of: its stage and its effect, as a part.
    fn as_part(self, part: BodyExpressionId) -> Staged {
        Staged { emits: self.emits.map(|_| EmitCause::Part(part)), ..Staged::reading(self.stage, StageCause::Part(part)) }
    }

    /// What `part`, a function value of this stage, gives the compound that holds it (a tuple, an `if` that yields it): the
    /// function value, as a part.
    fn as_held(self, part: BodyExpressionId) -> Staged {
        Staged { called_stage: self.called_stage, called_cause: StageCause::Part(part), when_called: self.when_called.map(|_| EmitCause::Part(part)), ..Staged::CONST }
    }

    /// What `part`, a function value of this stage, gives the call that calls it or is given it: what its call reads.
    fn as_callee(self, part: BodyExpressionId) -> Staged {
        Staged { emits: self.when_called.map(|_| EmitCause::Calls(part)), ..Staged::reading(self.called_stage, StageCause::Calls(part)) }
    }

    /// What `part`, the body of a closure of this stage, gives the closure: a function value whose call reads it.
    fn as_body(self, part: BodyExpressionId) -> Staged {
        Staged { called_stage: self.stage, called_cause: StageCause::Body(part), when_called: self.emits.map(|_| EmitCause::Body(part)), ..Staged::CONST }
    }

    /// The same stage, without the effect: a read of a name is no call (a function value read keeps what its call does).
    fn without_effect(self) -> Staged {
        Staged { emits: None, ..self }
    }

    /// The same stage, emitting for `cause` when it did not emit already.
    fn emitting(self, cause: EmitCause) -> Staged {
        Staged { emits: self.emits.or(Some(cause)), ..self }
    }
}

/// The stage of the value of a declaration read through: the latest stage of its roots and the root that has it, the last
/// one of that stage, so the chain of a function's body follows its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ValueStage {
    /// The latest stage among the roots.
    stage: Stage,
    /// The last root of that stage; `None` when the value is `const`.
    root: Option<BodyExpressionId>,
    /// The first root that emits.
    emitting_root: Option<BodyExpressionId>,
    /// The first root that is a function value emitting when called.
    called_emitting_root: Option<BodyExpressionId>,
    /// The latest stage a call of a root that is a function value reads.
    called_stage: Stage,
    /// The last root of that stage; `None` when no root is a function value that reads later than `const`.
    called_root: Option<BodyExpressionId>,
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

/// The stages a check decided: of each typed expression, and of each declaration's value read through.
#[derive(Debug, Clone, Default)]
pub(in crate::types) struct StageTable {
    /// The stage of each expression and why.
    expressions: BTreeMap<BodyExpressionId, Staged>,
    /// The stage of the value of each declaration read through.
    values: BTreeMap<DeclarationId, ValueStage>,
}

impl StageTable {
    /// The stage of `expr`; `None` for an expression the inference did not reach.
    pub(in crate::types) fn stage(&self, expr: BodyExpressionId) -> Option<Stage> {
        self.expressions.get(&expr).map(|staged| staged.stage)
    }

    /// Why `expr` has its stage; `None` for an expression the inference did not reach.
    pub(in crate::types) fn cause(&self, expr: BodyExpressionId) -> Option<StageCause> {
        self.expressions.get(&expr).map(|staged| staged.cause)
    }

    /// The root of the value of `declaration` that sets its stage; `None` when the value is `const` or was not decided.
    pub(in crate::types) fn value_root(&self, declaration: DeclarationId) -> Option<BodyExpressionId> {
        self.values.get(&declaration).and_then(|value| value.root)
    }

    /// Why `expr` emits; `None` when it does not.
    pub(in crate::types) fn emission(&self, expr: BodyExpressionId) -> Option<EmitCause> {
        self.expressions.get(&expr).and_then(|staged| staged.emits)
    }

    /// Why the function value `expr` is emits when it is called; `None` when it does not.
    pub(in crate::types) fn emission_when_called(&self, expr: BodyExpressionId) -> Option<EmitCause> {
        self.expressions.get(&expr).and_then(|staged| staged.when_called)
    }

    /// The chain from `expr` to the call of `emit` it reaches, outermost first: each declaration read through, then the leaf.
    /// A function value given to a call is followed into what its call runs.
    pub(in crate::types) fn emit_chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let (mut at, mut called) = (expr, false);
        while visited.insert((at, called)) {
            let cause = if called { self.emission_when_called(at) } else { self.emission(at) };
            match cause {
                None => break,
                Some(EmitCause::Part(part)) => at = part,
                Some(EmitCause::Body(part)) => (at, called) = (part, false),
                Some(EmitCause::Calls(part)) => (at, called) = (part, true),
                Some(EmitCause::Called(declaration)) => {
                    links.push(StageLink::Leaf { expression: at, declaration });
                    break;
                }
                Some(EmitCause::Through(declaration)) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.values.get(&declaration).and_then(|value| value.emitting_root) else { break };
                    (at, called) = (root, false);
                }
                Some(EmitCause::Holds(declaration)) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.values.get(&declaration).and_then(|value| value.called_emitting_root) else { break };
                    at = root;
                }
            }
        }
        links
    }

    /// The latest stage a call of a function value `expr` holds reads (`const` for a value that holds none); `None` for an
    /// expression the inference did not reach. The content stage (`content.rs`) reads it.
    pub(in crate::types) fn held_stage(&self, expr: BodyExpressionId) -> Option<Stage> {
        self.expressions.get(&expr).map(|staged| staged.called_stage)
    }

    /// The chain from `expr` to what a call of the latest function value it holds reads, outermost first: each declaration
    /// read through, then the leaf. Empty when it holds none that reads later than `const`.
    pub(in crate::types) fn held_chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        self.chain_from(expr, true)
    }

    /// The chain from `expr` to what sets its stage, outermost first: each declaration read through, then the leaf. Empty
    /// for a `const` expression. A function value called or given to a call is followed into what its call reads.
    pub(in crate::types) fn chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        self.chain_from(expr, false)
    }

    /// The chain from `expr` to what sets its stage (`called` false) or what a call of the function value it holds reads
    /// (`called` true).
    fn chain_from(&self, expr: BodyExpressionId, called: bool) -> Vec<StageLink> {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let (mut at, mut called) = (expr, called);
        while visited.insert((at, called)) {
            let Some(staged) = self.expressions.get(&at) else { break };
            match if called { staged.called_cause } else { staged.cause } {
                StageCause::Nothing => break,
                StageCause::Part(part) => at = part,
                StageCause::Body(part) => (at, called) = (part, false),
                StageCause::Calls(part) => (at, called) = (part, true),
                StageCause::Declared(declaration) => {
                    links.push(StageLink::Leaf { expression: at, declaration });
                    break;
                }
                StageCause::Through(declaration) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.values.get(&declaration).and_then(|value| value.root) else { break };
                    (at, called) = (root, false);
                }
                StageCause::Holds(declaration) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.values.get(&declaration).and_then(|value| value.called_root) else { break };
                    at = root;
                }
            }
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
            return *known;
        }
        let outer = std::mem::take(&mut self.recursive_reads);
        let staged = Stack::deep(|| self.decide(expr));
        let inner = std::mem::replace(&mut self.recursive_reads, outer);
        if inner.is_empty() {
            self.table.expressions.insert(expr, staged);
        }
        self.recursive_reads.extend(inner);
        staged
    }

    /// The latest stage of what `expr` names or calls and of its parts.
    fn decide(&mut self, expr: BodyExpressionId) -> Staged {
        let design = self.design;
        let mut staged = self.own(expr);
        let limited = self.limited_inputs(expr);
        let kind = &design.expression_node(expr).kind;
        let holds = self.holds_function_value(expr, kind);
        for part in BodyWalk::new(design).expression_children(kind) {
            let part_staged = self.staged(part);
            staged = staged.latest(self.part_gives(kind, holds, part, part_staged, limited.contains(&part)));
        }
        staged
    }

    /// What `part` (of stage `part_staged`) gives the expression of kind `kind` it is a part of. The body of a closure is read
    /// where the closure is called, so it gives a function value. A function value reaches only what yields it: a compound
    /// that holds it (`holds`) holds it, and a call that calls it, or is given it as an argument, reads what its call reads
    /// and has its effect; anything else reads the part's own stage and has its effect (a limited input of a call, its effect
    /// alone), and a function value it merely contains reaches no further.
    fn part_gives(&self, kind: &BodyExpressionKind, holds: bool, part: BodyExpressionId, part_staged: Staged, limited: bool) -> Staged {
        if matches!(kind, BodyExpressionKind::Closure { .. }) {
            return part_staged.as_body(part);
        }
        let mut gives = part_staged.as_part(part);
        if limited {
            gives = Staged { emits: gives.emits, ..Staged::CONST };
        }
        if holds {
            gives = gives.latest(part_staged.as_held(part));
        }
        if self.calls_part(kind, part) {
            gives = gives.latest(part_staged.as_callee(part));
        }
        gives
    }

    /// Whether the call of kind `kind` calls `part` (its callee) or is given it as an argument whose type is a function.
    fn calls_part(&self, kind: &BodyExpressionKind, part: BodyExpressionId) -> bool {
        let argument = |arguments: &[crate::pom::BodyArgument]| arguments.iter().any(|argument| argument.value == part) && self.is_function(part);
        match kind {
            BodyExpressionKind::Call { callee, arguments, .. } => *callee == part || argument(arguments),
            BodyExpressionKind::MethodCall { arguments, .. } => argument(arguments),
            _ => false,
        }
    }

    /// Whether `expr`, of kind `kind`, holds the function values of its parts: a tuple, an array or a struct literal (a read of
    /// a part later yields one), or an expression that is not a call and yields a function (an `if`, a `match`, a block, a
    /// field or element read).
    fn holds_function_value(&self, expr: BodyExpressionId, kind: &BodyExpressionKind) -> bool {
        match kind {
            BodyExpressionKind::Tuple(_) | BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. } | BodyExpressionKind::Struct { .. } => true,
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Closure { .. } => false,
            _ => self.is_function(expr),
        }
    }

    /// Whether `expr` has a function type.
    fn is_function(&self, expr: BodyExpressionId) -> bool {
        matches!(self.types.value_type(expr), Some(CheckedType::Fn(..)))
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
        let named = self.named(expr).map_or(Staged::CONST, |declaration| self.carried(declaration).without_effect());
        let called = self.called(expr).map_or(Staged::CONST, |declaration| self.contract(declaration));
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
            Some(Callee::CoreModule(item) | Callee::CoreFunction(item)) => self.design.language_items().declaration(item),
            None => match &self.design.expression_node(expr).kind {
                BodyExpressionKind::MethodCall { resolution: PomResolution::Declaration(declaration), .. } => Some(*declaration),
                BodyExpressionKind::Call { callee, .. } => self.named(*callee),
                _ => None,
            },
        }
    }

    /// The stage a read of `declaration` carries.
    fn carried(&mut self, declaration: DeclarationId) -> Staged {
        if let Some(value) = self.bindings.value_of(declaration) {
            return self.through(declaration, vec![value]);
        }
        match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(_) => Staged::reading(Stage::Param, StageCause::Declared(declaration)),
            DeclarationKind::Const(constant) => constant.value.map_or(Staged::CONST, |value| self.through(declaration, vec![value])),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => self.carrier(declaration),
            // a function named as a value is a function value, as a closure is: it carries what its call would read, and its
            // call's effect as the effect it has when called
            DeclarationKind::Fn(_) => self.contract(declaration).as_called(),
            _ => Staged::CONST,
        }
    }

    /// The stage a call of `declaration` carries, its arguments aside, and the effect it has: it emits when it writes a
    /// record, or when the body it runs does. A call of a binding that holds a function value is a call of its callee, a
    /// part, which carries what that value does when called.
    fn contract(&mut self, declaration: DeclarationId) -> Staged {
        let staged = self.contract_stage(declaration);
        if self.design.language_items().item(declaration).is_some_and(LanguageItem::writes_record) {
            return staged.emitting(EmitCause::Called(declaration));
        }
        staged
    }

    /// The stage a call of `declaration` carries, its arguments aside.
    fn contract_stage(&mut self, declaration: DeclarationId) -> Staged {
        if let Some(stage) = StageContract::of(self.design, declaration).result() {
            return Staged::reading(stage, StageCause::Declared(declaration));
        }
        let design = self.design;
        match &design.declaration_data(declaration).kind {
            DeclarationKind::Fn(function) => match &function.body {
                Some(body) => self.through(declaration, BodyWalk::new(design).block_expressions(body)),
                None => Staged::CONST,
            },
            DeclarationKind::Module(module) => module.result.map_or(Staged::CONST, |result| self.through(declaration, vec![result])),
            _ => Staged::CONST,
        }
    }

    /// The stage of the value of `declaration`, the latest stage of `roots`, decided once; a declaration being decided
    /// carries `const` to the reads inside it.
    fn through(&mut self, declaration: DeclarationId, roots: Vec<BodyExpressionId>) -> Staged {
        let value = match self.table.values.get(&declaration) {
            Some(known) => *known,
            None => {
                if !self.open.insert(declaration) {
                    self.recursive_reads.insert(declaration);
                    return Staged::CONST;
                }
                let outer = std::mem::take(&mut self.recursive_reads);
                let mut value = ValueStage { stage: Stage::Const, root: None, emitting_root: None, called_emitting_root: None, called_stage: Stage::Const, called_root: None };
                for root in roots {
                    let staged = self.staged(root);
                    let stage = staged.stage;
                    if value.emitting_root.is_none() && staged.emits.is_some() {
                        value.emitting_root = Some(root);
                    }
                    if value.called_emitting_root.is_none() && staged.when_called.is_some() {
                        value.called_emitting_root = Some(root);
                    }
                    if stage >= value.stage && stage > Stage::Const {
                        value = ValueStage { root: Some(root), stage, ..value };
                    }
                    if staged.called_stage >= value.called_stage && staged.called_stage > Stage::Const {
                        value = ValueStage { called_root: Some(root), called_stage: staged.called_stage, ..value };
                    }
                }
                self.open.remove(&declaration);
                let mut inner = std::mem::replace(&mut self.recursive_reads, outer);
                inner.remove(&declaration);
                if inner.is_empty() {
                    self.table.values.insert(declaration, value);
                }
                self.recursive_reads.extend(inner);
                value
            }
        };
        let emits = value.emitting_root.map(|_| EmitCause::Through(declaration));
        let when_called = value.called_emitting_root.map(|_| EmitCause::Holds(declaration));
        let (stage, cause) = match value.stage {
            Stage::Const => (Stage::Const, StageCause::Nothing),
            stage => (stage, StageCause::Through(declaration)),
        };
        let (called_stage, called_cause) = match value.called_stage {
            Stage::Const => (Stage::Const, StageCause::Nothing),
            called_stage => (called_stage, StageCause::Holds(declaration)),
        };
        Staged { stage, cause, emits, called_stage, called_cause, when_called }
    }

    /// The stage a read of the port or signal `declaration` carries: for a discrete carrier, the latest stage declared on a
    /// trait its nature implements; `const` for a node, which is read only through a probe.
    fn carrier(&self, declaration: DeclarationId) -> Staged {
        let Some(CheckedType::Carrier { nature, .. }) = self.types.carrier(declaration).map(CheckedType::innermost) else { return Staged::CONST };
        match self.nature_stage(*nature) {
            Some(stage) => Staged::reading(stage, StageCause::Declared(declaration)),
            None => Staged::CONST,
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
