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
//! A body is also read for its content (P2.6): there a probe or a carrier read whose handle is a parameter has the stage of that
//! parameter, `const` (`parameter_reads.rs`).
//!
//! A read of a value still being decided is `const` there, and what read it so is decided again when the values that
//! reach each other are all decided, until none rises (`fixed_point.rs`). A decision keeps its cause unless it rises, so
//! the chain of causes leads to the declaration that carries the stage and never turns on itself.

mod dispatch;
mod parameter_reads;
mod template_reads;

use std::collections::{BTreeMap, BTreeSet};

pub(super) use template_reads::TemplateItems;

use crate::pom::{LanguageItem, BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, PomResolution};
use crate::stack::Stack;
use crate::types::{Callee, CheckedType, Substitution, Types};

use super::environments::{EnvironmentId, InstanceEnvironments};
use super::fixed_point::{Propagation, StageNode, ValueDefinition};
use super::held::{FunctionFlow, HeldFunction, HeldValues, PartPath, PartPaths, PartStep};
use super::instance_item_read::InstanceItemRead;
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
    /// module's result, read in this instance environment.
    Through(DeclarationId, EnvironmentId),
    /// Of a closure: a call of it reads what this part of its body reads.
    Body(BodyExpressionId),
    /// Of a function value read through this declaration (a binding, a function's result): the one its value holds at this
    /// path.
    Holds(DeclarationId, PartPath, EnvironmentId),
    /// Of a function value a compound holds: the one this part holds at this path, read in this environment.
    Held(BodyExpressionId, PartPath, EnvironmentId),
    /// The call calls, or is given, the function value this part holds at this path, read in this environment, and reads what a call
    /// of it reads.
    Calls(BodyExpressionId, PartPath, EnvironmentId),
}

/// Why an expression has the effect *emits* (P4.2): the one effect, tracked through calls beside the stage, and why a call
/// of a function value held at a path emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum EmitCause {
    /// A part of the compound expression emits.
    Part(BodyExpressionId),
    /// The expression calls the declaration that writes a record.
    Called(DeclarationId),
    /// The expression calls a declaration whose body emits, or reads the value of one that emits, in this instance
    /// environment.
    Through(DeclarationId, EnvironmentId),
    /// Of a closure: a call of it emits, because this part of its body does.
    Body(BodyExpressionId),
    /// Of a function value read through this declaration: the one its value holds at this path emits when called.
    Holds(DeclarationId, PartPath, EnvironmentId),
    /// Of a function value a compound holds: the one this part holds at this path, read in this environment, emits when called.
    Held(BodyExpressionId, PartPath, EnvironmentId),
    /// The call calls, or is given, the function value this part holds at this path, read in this environment, which emits when
    /// called.
    Calls(BodyExpressionId, PartPath, EnvironmentId),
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

impl ValueStage {
    /// The value once decided again as `fresh`: the later stage and its root (on a tie the one it has, which was
    /// reached first), the first emitting root and the function values of both.
    fn raised_by(mut self, fresh: ValueStage) -> ValueStage {
        if fresh.stage > self.stage {
            (self.stage, self.root) = (fresh.stage, fresh.root);
        }
        self.emitting_root = self.emitting_root.or(fresh.emitting_root);
        self.held.join(&fresh.held);
        self
    }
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
    /// The expression's own stage or effect, in the instance environment it is read in.
    Value(EnvironmentId, BodyExpressionId),
    /// The function value the expression holds at the path.
    Held(EnvironmentId, BodyExpressionId, PartPath),
}

/// The stages a check decided: of each typed expression, and of each declaration's value read through.
#[derive(Debug, Clone, Default)]
pub(in crate::types) struct StageTable {
    /// The stage of each expression and why, in each instance environment it is read in.
    expressions: BTreeMap<(EnvironmentId, BodyExpressionId), Staged>,
    /// How many decisions the inference took, a decision taken again included.
    decisions: u64,
    /// The stage of the value of each declaration read through.
    values: BTreeMap<(EnvironmentId, DeclarationId), ValueStage>,
    /// Every instance environment the inference met.
    environments: InstanceEnvironments,
    /// Every path into a value the inference met.
    paths: PartPaths,
    /// The environment that reads each expression that holds a function value for its content.
    contents: BTreeMap<BodyExpressionId, EnvironmentId>,
}

impl StageTable {
    /// The stage of `expr`; `None` for an expression the inference did not reach.
    pub(in crate::types) fn stage(&self, expr: BodyExpressionId) -> Option<Stage> {
        self.expressions.get(&(EnvironmentId::GENERIC, expr)).map(|staged| staged.stage)
    }

    /// How many decisions the inference took: the work it did.
    pub(in crate::types) fn decisions(&self) -> u64 {
        self.decisions
    }

    /// Why `expr` has its stage; `None` for an expression the inference did not reach.
    pub(in crate::types) fn cause(&self, expr: BodyExpressionId) -> Option<StageCause> {
        self.cause_in(EnvironmentId::GENERIC, expr)
    }

    /// Why `expr`, read in `environment`, has its stage.
    fn cause_in(&self, environment: EnvironmentId, expr: BodyExpressionId) -> Option<StageCause> {
        self.expressions.get(&(environment, expr)).map(|staged| staged.cause)
    }

    /// The root of the value of `declaration` that sets its stage; `None` when the value is `const` or was not decided.
    pub(in crate::types) fn value_root(&self, declaration: DeclarationId) -> Option<BodyExpressionId> {
        self.value_root_in(EnvironmentId::GENERIC, declaration)
    }

    /// The root of the value of `declaration`, read in `environment`, that sets its stage.
    fn value_root_in(&self, environment: EnvironmentId, declaration: DeclarationId) -> Option<BodyExpressionId> {
        self.values.get(&(environment, declaration)).and_then(|value| value.root)
    }

    /// Why `expr` emits; `None` when it does not.
    pub(in crate::types) fn emission(&self, expr: BodyExpressionId) -> Option<EmitCause> {
        self.emission_in(EnvironmentId::GENERIC, expr)
    }

    /// Why `expr`, read in `environment`, emits.
    fn emission_in(&self, environment: EnvironmentId, expr: BodyExpressionId) -> Option<EmitCause> {
        self.expressions.get(&(environment, expr)).and_then(|staged| staged.emits)
    }

    /// The function value `expr` holds at `path`, if any.
    fn held(&self, environment: EnvironmentId, expr: BodyExpressionId, path: PartPath) -> Option<HeldFunction> {
        self.expressions.get(&(environment, expr)).and_then(|staged| staged.held.at(path))
    }

    /// The function value the value of `declaration` holds at `path`, if any.
    fn value_held(&self, environment: EnvironmentId, declaration: DeclarationId, path: PartPath) -> Option<HeldFunction> {
        self.values.get(&(environment, declaration)).and_then(|value| value.held.at(path))
    }

    /// The chain from `expr` to the call of `emit` it reaches, outermost first: each declaration read through, then the leaf.
    /// A function value called or given to a call is followed into what its call runs.
    pub(in crate::types) fn emit_chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let mut place = ChainPlace::Value(EnvironmentId::GENERIC, expr);
        while visited.insert(place) {
            let (environment, at, cause) = match place {
                ChainPlace::Value(environment, at) => (environment, at, self.emission_in(environment, at)),
                ChainPlace::Held(environment, at, path) => (environment, at, self.held(environment, at, path).and_then(|held| held.emits)),
            };
            place = match cause {
                None => break,
                Some(EmitCause::Part(part) | EmitCause::Body(part)) => ChainPlace::Value(environment, part),
                Some(EmitCause::Calls(part, path, read_in) | EmitCause::Held(part, path, read_in)) => ChainPlace::Held(read_in, part, path),
                Some(EmitCause::Called(declaration)) => {
                    links.push(StageLink::Leaf { expression: at, declaration });
                    break;
                }
                Some(EmitCause::Through(declaration, inner)) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.values.get(&(inner, declaration)).and_then(|value| value.emitting_root) else { break };
                    ChainPlace::Value(inner, root)
                }
                Some(EmitCause::Holds(declaration, path, inner)) => {
                    links.push(StageLink::Through(declaration));
                    match self.value_held(inner, declaration, path).and_then(|held| held.emits) {
                        Some(EmitCause::Held(root, root_path, read_in)) => ChainPlace::Held(read_in, root, root_path),
                        _ => break,
                    }
                }
            };
        }
        links
    }

    /// What `expr` holds as its content reads it, with the environment that reads it so; one that holds no function value reads the
    /// same either way.
    fn content_of(&self, expr: BodyExpressionId) -> Option<(EnvironmentId, &Staged)> {
        let environment = self.contents.get(&expr).copied().unwrap_or(EnvironmentId::GENERIC);
        self.expressions.get(&(environment, expr)).map(|staged| (environment, staged))
    }

    /// Why a call of a function value `expr` holds emits, at any path; `None` when none does.
    pub(in crate::types) fn held_emission(&self, expr: BodyExpressionId) -> Option<EmitCause> {
        self.content_of(expr).and_then(|(_, staged)| staged.held.iter().find_map(|(_, held)| held.emits))
    }

    /// The latest stage a call of a function value `expr` holds reads, at any path, a read through a parameter being `const`
    /// (P2.6); `const` for a value that holds none, `None` for an expression the inference did not reach. The content stage
    /// (`content.rs`) reads it.
    pub(in crate::types) fn held_stage(&self, expr: BodyExpressionId) -> Option<Stage> {
        self.content_of(expr).map(|(_, staged)| staged).map(|staged| staged.held.iter().fold(Stage::Const, |latest, (_, held)| latest.latest(held.stage)))
    }

    /// The chain from `expr` to what a call of the latest function value it holds reads, outermost first: each declaration
    /// read through, then the leaf. Empty when it holds none that reads later than `const`.
    pub(in crate::types) fn held_chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        let Some((environment, staged)) = self.content_of(expr) else { return Vec::new() };
        let latest = staged.held.iter().filter(|(_, held)| held.stage > Stage::Const).max_by_key(|(_, held)| held.stage);
        latest.map_or_else(Vec::new, |(path, _)| self.chain_from(ChainPlace::Held(environment, expr, path)))
    }

    /// The chain from `expr` to what sets its stage, outermost first: each declaration read through, then the leaf. Empty
    /// for a `const` expression. A function value called or given to a call is followed into what its call reads.
    pub(in crate::types) fn chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        self.chain_from(ChainPlace::Value(EnvironmentId::GENERIC, expr))
    }

    /// The chain from `place`, the expression's own stage or a function value it holds, to what sets it.
    fn chain_from(&self, start: ChainPlace) -> Vec<StageLink> {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let mut place = start;
        while visited.insert(place) {
            let (environment, at, cause) = match place {
                ChainPlace::Value(environment, at) => (environment, at, self.cause_in(environment, at)),
                ChainPlace::Held(environment, at, path) => (environment, at, self.held(environment, at, path).map(|held| held.cause)),
            };
            place = match cause {
                None | Some(StageCause::Nothing) => break,
                Some(StageCause::Part(part) | StageCause::Body(part)) => ChainPlace::Value(environment, part),
                Some(StageCause::Calls(part, path, read_in) | StageCause::Held(part, path, read_in)) => ChainPlace::Held(read_in, part, path),
                Some(StageCause::Declared(declaration)) => {
                    links.push(StageLink::Leaf { expression: at, declaration });
                    break;
                }
                Some(StageCause::Through(declaration, inner)) => {
                    links.push(StageLink::Through(declaration));
                    let Some(root) = self.value_root_in(inner, declaration) else { break };
                    ChainPlace::Value(inner, root)
                }
                Some(StageCause::Holds(declaration, path, inner)) => {
                    links.push(StageLink::Through(declaration));
                    match self.value_held(inner, declaration, path).map(|held| held.cause) {
                        Some(StageCause::Held(root, root_path, read_in)) => ChainPlace::Held(read_in, root, root_path),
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
    pub(super) design: &'d Design,
    /// What the check found: the callee of each call.
    pub(super) types: &'a Types<'d>,
    /// The value each binding stands for.
    bindings: &'a BindingValues,
    /// What is decided so far.
    table: StageTable,
    /// The instance environment the expression being decided is read in.
    current: EnvironmentId,
    /// The declarations whose value is being decided, each with its instance environment.
    open: BTreeSet<(EnvironmentId, DeclarationId)>,
    /// The open declarations met while deciding the current expression or value, which carried `const` there.
    recursive_reads: BTreeSet<(EnvironmentId, DeclarationId)>,
    /// The decision being taken, which the reads made now are of.
    reading: Option<StageNode>,
    /// What each value decided is the value of.
    definitions: BTreeMap<(EnvironmentId, DeclarationId), ValueDefinition>,
    /// Who read what, and what is to be decided again.
    propagation: Propagation,
    /// Whether decisions are being taken again: nothing new is decided then.
    settling: bool,
}

impl<'a, 'd> StageInference<'a, 'd> {
    /// An inference over the check `types` of `design`, with the bindings of the design.
    pub(in crate::types) fn new(design: &'d Design, types: &'a Types<'d>, bindings: &'a BindingValues) -> Self {
        StageInference { design, types, bindings, table: StageTable::default(), current: EnvironmentId::GENERIC, open: BTreeSet::new(), recursive_reads: BTreeSet::new(), reading: None, definitions: BTreeMap::new(), propagation: Propagation::default(), settling: false }
    }

    /// How many instances of one declaration may be open at once: a generic function that calls itself at an ever larger
    /// type is cut there, as a plain recursive call is.
    const OPEN_INSTANCES: usize = 16;

    /// What the current instance environment binds.
    pub(super) fn environment(&self) -> Substitution {
        self.table.environments.bindings(self.current).clone()
    }

    /// The name of the environment that binds the types of `bindings`: what decides which `impl` a call through a bound
    /// reaches. A parameter given no concrete type is left out.
    pub(super) fn environment_of(&mut self, bindings: Substitution) -> EnvironmentId {
        let mut types = Substitution::new();
        for (parameter, value) in bindings.entries() {
            if matches!(value, crate::types::GenericValue::Type(ty) if !ty.has_param()) {
                types.bind(parameter, value.clone());
            }
        }
        let captured = self.table.environments.captured(self.current).cloned();
        self.table.environments.named(types, captured)
    }

    /// The stage of each of `expressions`, and of everything deciding them needed; one that holds a function value is also read for
    /// its content (P2.6).
    pub(in crate::types) fn of_every(mut self, expressions: impl IntoIterator<Item = BodyExpressionId>) -> StageTable {
        for expr in expressions {
            if self.staged(expr).held.iter().any(|(_, held)| held.stage > Stage::Const) {
                let captured = self.captured_parameters(expr);
                self.current = self.table.environments.named(Substitution::new(), Some(captured));
                self.staged(expr);
                self.table.contents.insert(expr, self.current);
                self.current = EnvironmentId::GENERIC;
            }
        }
        self.table
    }

    /// The stage of `expr`, decided once, and raised when what it read rises.
    fn staged(&mut self, expr: BodyExpressionId) -> Staged {
        let key = (self.current, expr);
        let node = StageNode::Expression(self.current, expr);
        self.propagation.read(node, self.reading);
        if let Some(known) = self.table.expressions.get(&key) {
            return known.clone();
        }
        let outer = self.reading.replace(node);
        let staged = Stack::deep(|| self.decide(expr));
        self.reading = outer;
        self.table.expressions.insert(key, staged.clone());
        staged
    }

    /// Takes again every decision scheduled, and those that read one that rises, until none does.
    fn settle(&mut self) {
        let (current, reading) = (self.current, self.reading);
        self.settling = true;
        while let Some(node) = self.propagation.next() {
            self.reading = Some(node);
            match node {
                StageNode::Expression(environment, expr) => self.decide_again(environment, expr),
                StageNode::Value(environment, declaration) => self.value_again(environment, declaration),
            }
        }
        self.settling = false;
        (self.current, self.reading) = (current, reading);
    }

    /// Decides `expr` again in `environment`; an expression still being decided reads what it reads when it gets there.
    fn decide_again(&mut self, environment: EnvironmentId, expr: BodyExpressionId) {
        let Some(known) = self.table.expressions.get(&(environment, expr)).cloned() else { return };
        self.current = environment;
        let fresh = self.decide(expr);
        let raised = known.clone().latest(fresh);
        if raised != known {
            self.table.expressions.insert((environment, expr), raised);
            self.propagation.raised(StageNode::Expression(environment, expr));
        }
    }

    /// Decides the value of `declaration` again in `environment`.
    fn value_again(&mut self, environment: EnvironmentId, declaration: DeclarationId) {
        let key = (environment, declaration);
        let (Some(known), Some(definition)) = (self.table.values.get(&key).cloned(), self.definitions.get(&key).cloned()) else { return };
        self.current = environment;
        let fresh = self.value_of(declaration, &definition);
        let raised = known.clone().raised_by(fresh);
        if raised != known {
            self.table.values.insert(key, raised);
            self.propagation.raised(StageNode::Value(environment, declaration));
        }
    }

    /// The latest stage of what `expr` names or calls and of its parts, and the function values it holds.
    fn decide(&mut self, expr: BodyExpressionId) -> Staged {
        self.table.decisions += 1;
        if let Some(item) = self.item_of_an_instance(expr) {
            return item;
        }
        let design = self.design;
        let mut staged = self.own(expr);
        let limited = self.limited_inputs(expr);
        let kind = &design.expression_node(expr).kind;
        // a function value given a handle that is no parameter reads what that handle carries (`parameter_reads.rs`)
        let as_run = self.gives_a_captured_handle(expr);
        for part in BodyWalk::new(design).expression_children(kind) {
            if self.names_what_the_call_reads(kind, part) {
                continue;
            }
            let mut part_staged = self.staged(part);
            let mut read_in = self.current;
            if as_run {
                part_staged.held = self.staged_as_run(part).held;
                read_in = self.table.environments.as_run(read_in);
            }
            let gives = self.part_gives(kind, (part, read_in), &part_staged, limited.contains(&part));
            staged = staged.latest(gives);
        }
        if let BodyExpressionKind::Loop { body } = kind {
            staged.held.join(&self.break_values(body));
        }
        staged
    }

    /// What the read `expr` of a param of an instance (`g.n`, §8.2.8), or of an item of one placed through a template (§8.4.8), carries:
    /// the item and the indexes that name the instance, and nothing else its placement gives. `None` for any other expression.
    fn item_of_an_instance(&mut self, expr: BodyExpressionId) -> Option<Staged> {
        let read = InstanceItemRead::of(self.design, self.types, expr)?;
        let items = match read.item {
            Some(item) if matches!(self.design.declaration_data(item).kind, DeclarationKind::Param(_)) => vec![item],
            Some(_) => return None,
            None => TemplateItems::new(self.design, self.types, self.bindings).named_by(expr)?,
        };
        let mut staged = Staged::constant();
        for item in items {
            let carried = self.carried(item);
            staged = staged.latest(carried);
        }
        for index in read.indexes {
            let part = self.staged(index).as_part(index);
            staged = staged.latest(part);
        }
        Some(staged)
    }

    /// The function values the `break`s of the `loop` whose body is `body` give it: a `loop` yields the join of the values of
    /// its `break`s, as a block yields its tail.
    fn break_values(&mut self, body: &crate::pom::BlockNode) -> HeldValues {
        let mut held = HeldValues::default();
        for value in BodyWalk::new(self.design).breaks_of_loop(body) {
            let root_held = self.staged(value).held;
            held.join(&self.kept((value, self.current), &root_held, None));
        }
        held
    }

    /// What `part` (of stage `part_staged`) gives the expression of kind `kind` it is a part of: its stage and effect as a
    /// part (a limited input of a call, its effect alone), or for the body of a closure the function value the closure is;
    /// the function values the part holds where the expression yields them, under the step it takes into the part; and for
    /// a call, what a call of each function value it calls or is given reads, and its effect. `read_in` is the environment the
    /// function values the part holds are read in, where the chain of what each reads goes on.
    fn part_gives(&mut self, kind: &BodyExpressionKind, (part, read_in): (BodyExpressionId, EnvironmentId), part_staged: &Staged, limited: bool) -> Staged {
        if matches!(kind, BodyExpressionKind::Closure { .. }) {
            return self.closure_value(part, part_staged);
        }
        let mut gives = part_staged.as_part(part);
        if limited {
            gives = Staged { emits: gives.emits, ..Staged::constant() };
        }
        match FunctionFlow::of(self.design, kind, part) {
            FunctionFlow::Kept(step) => gives.held = self.kept((part, read_in), &part_staged.held, step),
            FunctionFlow::Taken(step) => gives.held = self.taken((part, read_in), &part_staged.held, &[step]),
            FunctionFlow::Called => {
                gives = gives.latest(self.calling((part, read_in), &part_staged.held, Some(PartPaths::WHOLE)));
                gives.held = self.taken((part, read_in), &part_staged.held, &[PartStep::Result]);
            }
            FunctionFlow::Given => gives = gives.latest(self.calling((part, read_in), &part_staged.held, None)),
            FunctionFlow::Dropped => {}
        }
        gives
    }

    /// The function value a closure is, whose body `body` has the stage `body_staged`: its call reads and emits what the
    /// body does, and yields what the body and each of its own `return`s hold, under the step [`PartStep::Result`].
    fn closure_value(&mut self, body: BodyExpressionId, body_staged: &Staged) -> Staged {
        let call = HeldFunction { stage: body_staged.stage, cause: StageCause::Body(body), emits: body_staged.emits.map(|_| EmitCause::Body(body)) };
        let mut held = HeldValues::single(PartPaths::WHOLE, call);
        for root in FunctionFlow::yields_of_closure(self.design, body) {
            let root_held = self.staged(root).held;
            held.join(&self.kept((root, self.current), &root_held, Some(PartStep::Result)));
        }
        Staged { held, ..Staged::constant() }
    }

    /// The function value whose call is `call` (a named function's): its call reads and emits what `call` does, and yields
    /// what `call` holds, under the step [`PartStep::Result`]. A function named as a value reads nothing until it is called.
    fn function_value(&mut self, call: Staged) -> Staged {
        let mut held = HeldValues::single(PartPaths::WHOLE, HeldFunction { stage: call.stage, cause: call.cause, emits: call.emits });
        for (path, value) in call.held.iter() {
            held.join_at(self.table.paths.within(PartStep::Result, path), value);
        }
        Staged { held, ..Staged::constant() }
    }

    /// The function values `part` holds, read in `read_in`, kept by the compound that yields it, each under `step` when the
    /// compound holds the part at a step (a tuple component, a field, an element).
    fn kept(&mut self, (part, read_in): (BodyExpressionId, EnvironmentId), held: &HeldValues, step: Option<PartStep>) -> HeldValues {
        let mut kept = HeldValues::default();
        for (path, value) in held.iter() {
            let at = match &step {
                Some(step) => self.table.paths.within(step.clone(), path),
                None => path,
            };
            kept.join_at(at, HeldFunction { stage: value.stage, cause: StageCause::Held(part, path, read_in), emits: value.emits.map(|_| EmitCause::Held(part, path, read_in)) });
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
                kept.join_at(at, HeldFunction { stage: value.stage, cause: StageCause::Held(right, path, self.current), emits: value.emits.map(|_| EmitCause::Held(right, path, self.current)) });
            }
        }
        kept
    }

    /// The function values `part` holds under `steps`, read in `read_in`, as a read of that part yields them.
    fn taken(&mut self, (part, read_in): (BodyExpressionId, EnvironmentId), held: &HeldValues, steps: &[PartStep]) -> HeldValues {
        let mut taken = HeldValues::default();
        for (path, value) in held.iter() {
            if let Some(rest) = self.table.paths.under(path, steps) {
                taken.join_at(rest, HeldFunction { stage: value.stage, cause: StageCause::Held(part, path, read_in), emits: value.emits.map(|_| EmitCause::Held(part, path, read_in)) });
            }
        }
        taken
    }

    /// What a call reads and emits through the function values `part` holds, read in `read_in`: the one at `called` when the call
    /// calls the part, every one when it is given the part.
    fn calling(&self, (part, read_in): (BodyExpressionId, EnvironmentId), held: &HeldValues, called: Option<PartPath>) -> Staged {
        let mut reads = Staged::constant();
        for (path, value) in held.iter().filter(|(path, _)| called.is_none_or(|called| called == *path)) {
            let call = Staged { emits: value.emits.map(|_| EmitCause::Calls(part, path, read_in)), ..Staged::reading(value.stage, StageCause::Calls(part, path, read_in)) };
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
        let named = self.design.name_or_item(expr).map_or_else(Staged::constant, |declaration| self.read_named(expr, declaration).without_effect());
        let called = self.call_contract(expr);
        named.latest(called)
    }

    /// What the call `expr` carries from the declaration it runs: the `impl` of each instance for a call through a bound,
    /// else the callee under the type arguments the call gives it.
    fn call_contract(&mut self, expr: BodyExpressionId) -> Staged {
        if let Some(targets) = self.bound_targets(expr) {
            return targets.into_iter().fold(Staged::constant(), |found, (function, environment)| {
                let call = self.call_of(expr, function, environment);
                found.latest(call)
            });
        }
        let Some(declaration) = self.called(expr) else { return Staged::constant() };
        let environment = self.callee_environment(expr);
        self.call_of(expr, declaration, environment)
    }

    /// The contract of `declaration` with its body read in `environment`.
    fn contract_in(&mut self, declaration: DeclarationId, environment: EnvironmentId) -> Staged {
        let outer = std::mem::replace(&mut self.current, environment);
        let staged = self.contract(declaration);
        self.current = outer;
        staged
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
                BodyExpressionKind::Call { callee, .. } => self.design.name_or_item(self.design.inside_parentheses(*callee)),
                _ => None,
            },
        }
    }

    /// What naming `declaration` at `expr` carries. A generic function named as a value is the instance the name takes,
    /// whose calls through a bound reach the `impl`s that instance chooses.
    fn read_named(&mut self, expr: BodyExpressionId, declaration: DeclarationId) -> Staged {
        // a signal's own name in its `where` is the value being committed, known as a param is (§5.1.11)
        if self.types.committed_reads.contains(&expr) {
            return Staged::reading(Stage::Param, StageCause::Declared(declaration));
        }
        if matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Fn(_)) && self.types.instantiation(expr).is_some() {
            let environment = self.callee_environment(expr);
            let call = self.contract_in(declaration, environment);
            return self.function_value(call);
        }
        self.carried(declaration)
    }

    /// The stage a read of `declaration` carries, and the function values it holds.
    fn carried(&mut self, declaration: DeclarationId) -> Staged {
        let bindings = self.bindings;
        if let Some(value) = bindings.value_of(declaration) {
            let staged = self.through(declaration, || {
                // a local's value is the join of its initial value and of every value assigned to it (§1.2.11); which of
                // them it holds is decided by the conditions that reach its assignments
                let assigned = bindings.assigned_to(declaration);
                let reaching = bindings.reaching(declaration).iter().copied();
                let roots = std::iter::once(value).chain(assigned.iter().map(|(right, _)| *right)).chain(reaching).collect();
                let yields = std::iter::once(value).chain(assigned.iter().filter(|(_, plain)| *plain).map(|(right, _)| *right)).collect();
                ValueDefinition { roots, yields }
            });
            return self.binding_part(declaration, staged);
        }
        if !bindings.assigned_to(declaration).is_empty() || !bindings.parts_assigned_to(declaration).is_empty() {
            return self.through(declaration, || {
                let assigned = bindings.assigned_to(declaration);
                let roots = assigned.iter().map(|(right, _)| *right).chain(bindings.reaching(declaration).iter().copied()).collect();
                let yields = assigned.iter().filter(|(_, plain)| *plain).map(|(right, _)| *right).collect();
                ValueDefinition { roots, yields }
            });
        }
        match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(_) => Staged::reading(Stage::Param, StageCause::Declared(declaration)),
            DeclarationKind::Const(constant) => constant.value.map_or_else(Staged::constant, |value| self.through(declaration, || ValueDefinition { roots: vec![value], yields: vec![value] })),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => self.carrier(declaration),
            // a function named as a value is a function value, as a closure is: it holds what its call would read and the
            // effect its call has
            DeclarationKind::Fn(_) => {
                let environment = self.environment_of(Substitution::new());
                let call = self.contract_in(declaration, environment);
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
                // the body is walked once, when the value is first decided, never per call
                Some(body) => self.through(declaration, || ValueDefinition { roots: BodyWalk::new(design).block_expressions(body), yields: FunctionFlow::yields_of_block(design, body) }),
                None => Staged::constant(),
            },
            DeclarationKind::Module(module) => module.result.map_or_else(Staged::constant, |result| self.through(declaration, || ValueDefinition { roots: vec![result], yields: vec![result] })),
            _ => Staged::constant(),
        }
    }

    /// The stage of the value of `declaration` as a read of it carries it: the value `define` says it is, decided once; a
    /// declaration being decided carries `const` to the reads inside it until it is decided.
    fn through(&mut self, declaration: DeclarationId, define: impl FnOnce() -> ValueDefinition) -> Staged {
        let key = (self.current, declaration);
        self.propagation.read(StageNode::Value(key.0, key.1), self.reading);
        if !self.table.values.contains_key(&key) {
            // taking a decision again decides nothing new: a value never decided was cut, and stays `const`
            if self.settling {
                return Staged::constant();
            }
            let open: Vec<(EnvironmentId, DeclarationId)> = self.open.iter().copied().filter(|(_, open)| *open == declaration).collect();
            let cut = if open.contains(&key) { Some(key) } else { open.first().copied().filter(|_| open.len() >= Self::OPEN_INSTANCES) };
            if let Some(cut) = cut {
                self.recursive_reads.insert(cut);
                self.propagation.cut(cut, self.reading);
                return Staged::constant();
            }
            self.decide_value(key, define());
        }
        self.table.values.get(&key).map_or_else(Staged::constant, |value| self.read_of(declaration, value))
    }

    /// Decides the value `key`, which `definition` says what it is, and settles its component if it closes here.
    fn decide_value(&mut self, key: (EnvironmentId, DeclarationId), definition: ValueDefinition) {
        let mark = self.propagation.mark();
        self.open.insert(key);
        let outer = std::mem::take(&mut self.recursive_reads);
        let outer_reading = self.reading.replace(StageNode::Value(key.0, key.1));
        let value = self.value_of(key.1, &definition);
        self.reading = outer_reading;
        self.definitions.insert(key, definition);
        self.table.values.insert(key, value);
        self.propagation.decided(key);
        self.open.remove(&key);
        let mut inner = std::mem::replace(&mut self.recursive_reads, outer);
        inner.remove(&key);
        // nothing under this value read one still open above it: every value that reaches another here is decided
        if inner.is_empty() {
            self.propagation.close(mark);
            self.settle();
        }
        self.recursive_reads.extend(inner);
    }

    /// What a read of `declaration`, whose value is `value`, carries in the current environment.
    fn read_of(&self, declaration: DeclarationId, value: &ValueStage) -> Staged {
        let mut held = HeldValues::default();
        for (path, root) in value.held.iter() {
            held.join_at(path, HeldFunction { stage: root.stage, cause: StageCause::Holds(declaration, path, self.current), emits: root.emits.map(|_| EmitCause::Holds(declaration, path, self.current)) });
        }
        let emits = value.emitting_root.map(|_| EmitCause::Through(declaration, self.current));
        let (stage, cause) = match value.stage {
            Stage::Const => (Stage::Const, StageCause::Nothing),
            stage => (stage, StageCause::Through(declaration, self.current)),
        };
        Staged { stage, cause, emits, held }
    }

    /// The value of `declaration`: the latest stage of the roots of `definition`, and the function values of what it
    /// yields (the tail and the `return`s of a body) and of what is assigned to its parts.
    fn value_of(&mut self, declaration: DeclarationId, definition: &ValueDefinition) -> ValueStage {
        self.table.decisions += 1;
        let mut value = ValueStage { stage: Stage::Const, root: None, emitting_root: None, held: HeldValues::default() };
        for &root in &definition.roots {
            let staged = self.staged(root);
            if value.emitting_root.is_none() && staged.emits.is_some() {
                value.emitting_root = Some(root);
            }
            if staged.stage >= value.stage && staged.stage > Stage::Const {
                (value.root, value.stage) = (Some(root), staged.stage);
            }
        }
        for &root in &definition.yields {
            let staged = self.staged(root);
            let kept = self.kept((root, self.current), &staged.held, None);
            value.held.join(&kept);
        }
        let assigned_parts = self.held_by_assigned_parts(declaration);
        value.held.join(&assigned_parts);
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
