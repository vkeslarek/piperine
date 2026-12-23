//! The function values an expression holds, part by part (Part I §3, P4.1 and P4.2): a function named as a value, a closure,
//! or a compound with one inside. Each is kept at the path of the part it sits at, so a read of another part holds nothing,
//! a read of its part holds it, and a call is given every one its arguments hold and calls the one at the path it calls.
//! What a function value holds is what its call would read and its effect; neither reaches an expression until a call
//! calls the value or is given it.

use std::collections::BTreeMap;

use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementKind, Design};

use super::Stage;
use super::inference::{EmitCause, StageCause};

/// One step into a value: a field of a struct or a component of a tuple by its written name, an element of an array
/// (every element at one step, since an index may be known only at run time), or what a call of a function value yields.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::types) enum PartStep {
    /// The field or tuple component of this name (`f`, `0`).
    Field(String),
    /// Any element of an array.
    Element,
    /// The result of a call of the function value: what the call yields, a closure's as a named function's.
    Result,
}

/// The name of one path into a value, the steps from the value to a part; the empty path is the value itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::types) struct PartPath(u32);

/// Every path into a value the inference met, each named once by a [`PartPath`].
#[derive(Debug, Clone)]
pub(in crate::types) struct PartPaths {
    /// The steps of each path, by its number.
    steps: Vec<Vec<PartStep>>,
    /// The number of each path met.
    numbers: BTreeMap<Vec<PartStep>, PartPath>,
}

impl Default for PartPaths {
    fn default() -> Self {
        PartPaths { steps: vec![Vec::new()], numbers: BTreeMap::from([(Vec::new(), PartPath(0))]) }
    }
}

impl PartPaths {
    /// The empty path: the value itself.
    pub(in crate::types) const WHOLE: PartPath = PartPath(0);

    /// The most steps a path holds. A value of a type has no deeper path than its type; a program with a type error
    /// (`a = (a, f)`) would otherwise grow a path at every turn of its cycle and never settle.
    const DEPTH: usize = 16;

    /// The name of the path `steps`.
    pub(in crate::types) fn named(&mut self, steps: Vec<PartStep>) -> PartPath {
        if let Some(path) = self.numbers.get(&steps) {
            return *path;
        }
        let path = PartPath(self.steps.len() as u32);
        self.steps.push(steps.clone());
        self.numbers.insert(steps, path);
        path
    }

    /// The steps of `path`.
    fn steps(&self, path: PartPath) -> &[PartStep] {
        &self.steps[path.0 as usize]
    }

    /// The path `step` then `path`: where a part's own path sits in the compound that holds it at `step`.
    pub(in crate::types) fn within(&mut self, step: PartStep, path: PartPath) -> PartPath {
        let steps = std::iter::once(step).chain(self.steps(path).iter().cloned()).take(Self::DEPTH).collect();
        self.named(steps)
    }

    /// The rest of `path` after the steps `prefix`; `None` when `path` is not under `prefix`.
    pub(in crate::types) fn under(&mut self, path: PartPath, prefix: &[PartStep]) -> Option<PartPath> {
        let rest = self.steps(path).strip_prefix(prefix)?.to_vec();
        Some(self.named(rest))
    }
}

/// One function value held at a path: what its call reads and why, and why its call emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) struct HeldFunction {
    /// The latest stage a call of the value reads.
    pub(in crate::types) stage: Stage,
    /// What set it.
    pub(in crate::types) cause: StageCause,
    /// Why a call of the value emits; `None` when it does not.
    pub(in crate::types) emits: Option<EmitCause>,
}

/// The function values an expression holds, by the path of the part each sits at; several at one path are joined.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::types) struct HeldValues {
    /// The joined function value at each path.
    at: BTreeMap<PartPath, HeldFunction>,
}

impl HeldValues {
    /// One function value, `held`, at `path`.
    pub(in crate::types) fn single(path: PartPath, held: HeldFunction) -> HeldValues {
        HeldValues { at: BTreeMap::from([(path, held)]) }
    }

    /// Holds `held` at `path`, joined with what is held there: the later stage (on a tie the first cause) and the first
    /// effect.
    pub(in crate::types) fn join_at(&mut self, path: PartPath, held: HeldFunction) {
        let joined = match self.at.get(&path) {
            Some(known) if held.stage > known.stage => HeldFunction { emits: known.emits.or(held.emits), ..held },
            Some(known) => HeldFunction { emits: known.emits.or(held.emits), ..*known },
            None => held,
        };
        self.at.insert(path, joined);
    }

    /// Holds everything `other` holds, joined at each path.
    pub(in crate::types) fn join(&mut self, other: &HeldValues) {
        for (path, held) in &other.at {
            self.join_at(*path, *held);
        }
    }

    /// The function value held at `path`, if any.
    pub(in crate::types) fn at(&self, path: PartPath) -> Option<HeldFunction> {
        self.at.get(&path).copied()
    }

    /// Every path that holds a function value, with it.
    pub(in crate::types) fn iter(&self) -> impl Iterator<Item = (PartPath, HeldFunction)> + '_ {
        self.at.iter().map(|(path, held)| (*path, *held))
    }
}

/// What an expression does with the function values one of its parts holds: the one rule of how they flow, read from the
/// expression's form alone (never its type).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::types) enum FunctionFlow {
    /// The expression yields the part, so it holds what the part holds: whole (`None`: a block's tail, an arm of an `if`
    /// or a `match`, a parenthesized expression) or under the step it holds the part at (a tuple component, a field of a
    /// struct literal, an element of an array).
    Kept(Option<PartStep>),
    /// The expression reads the part of the part at the step (a field or tuple component read, an element read), so it
    /// holds what the part holds under that step.
    Taken(PartStep),
    /// The call calls the part: it calls the function value the part is.
    Called,
    /// The call is given the part as an argument, a method's receiver included (`self` is a copy of it, §3.1.10): it is
    /// given every function value the part holds, at any depth.
    Given,
    /// The expression neither yields the part nor calls nor is given it (an operand, a condition, an index).
    Dropped,
}

impl FunctionFlow {
    /// What the expression of kind `kind` does with the function values of its part `part`.
    pub(in crate::types) fn of(design: &Design, kind: &BodyExpressionKind, part: BodyExpressionId) -> FunctionFlow {
        match kind {
            BodyExpressionKind::Tuple(items) => Self::kept_at(items.iter().position(|item| *item == part).map(|index| PartStep::Field(index.to_string()))),
            BodyExpressionKind::Struct { fields, .. } => Self::kept_at(fields.iter().find(|field| field.value == part).map(|field| PartStep::Field(field.name.text.clone()))),
            BodyExpressionKind::Array(items) if items.contains(&part) => FunctionFlow::Kept(Some(PartStep::Element)),
            BodyExpressionKind::ArrayRepeat { element, .. } if *element == part => FunctionFlow::Kept(Some(PartStep::Element)),
            BodyExpressionKind::Field { expression, name, .. } if *expression == part => FunctionFlow::Taken(PartStep::Field(name.text.clone())),
            BodyExpressionKind::Index { expression, .. } if *expression == part => FunctionFlow::Taken(PartStep::Element),
            BodyExpressionKind::Parenthesized(inner) if *inner == part => FunctionFlow::Kept(None),
            BodyExpressionKind::Block(block) if Self::tail(design, block) == Some(part) => FunctionFlow::Kept(None),
            BodyExpressionKind::If { then, else_, .. } if Self::tail(design, then) == Some(part) || *else_ == Some(part) => FunctionFlow::Kept(None),
            BodyExpressionKind::Match { arms, .. } if arms.iter().any(|arm| arm.body == part) => FunctionFlow::Kept(None),
            BodyExpressionKind::Call { callee, .. } if *callee == part => FunctionFlow::Called,
            // a variant constructor builds a value that holds each argument at the variant's field, as a tuple does: it is no call
            // of a function with a body, so it reads nothing of what it holds
            BodyExpressionKind::Call { callee, arguments, .. } if Self::constructs_variant(design, *callee) && arguments.iter().any(|argument| argument.value == part) => {
                Self::kept_at(arguments.iter().position(|argument| argument.value == part).map(|index| PartStep::Field(index.to_string())))
            }
            BodyExpressionKind::MethodCall { receiver, .. } if *receiver == part => FunctionFlow::Given,
            BodyExpressionKind::Call { arguments, .. } | BodyExpressionKind::MethodCall { arguments, .. } if arguments.iter().any(|argument| argument.value == part) => FunctionFlow::Given,
            _ => FunctionFlow::Dropped,
        }
    }

    /// Whether `callee` names a variant of an enum: a call of it constructs a value.
    fn constructs_variant(design: &Design, callee: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return false };
        matches!(design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(crate::pom::PomResolution::Declaration(declaration)) if matches!(design.declaration_data(declaration).kind, crate::pom::DeclarationKind::Variant(_)))
    }

    /// Kept under `step`, or dropped when the part sits at no step.
    fn kept_at(step: Option<PartStep>) -> FunctionFlow {
        step.map_or(FunctionFlow::Dropped, |step| FunctionFlow::Kept(Some(step)))
    }

    /// The value of `block`: the expression of its last statement when no semicolon follows it.
    pub(in crate::types) fn tail(design: &Design, block: &BlockNode) -> Option<BodyExpressionId> {
        match &design.statement_node(*block.statements.last()?).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(*expression),
            _ => None,
        }
    }

    /// What a function body `block` yields: its tail and the value of each `return` written in it, outside the closures
    /// it writes (a `return` in a closure returns from the closure).
    pub(in crate::types) fn yields_of_block(design: &Design, block: &BlockNode) -> Vec<BodyExpressionId> {
        let returns = Self::returns_in(design, crate::pom::BodyWalk::new(design).block_expressions(block));
        Self::tail(design, block).into_iter().chain(returns).collect()
    }

    /// What the closure whose body is `body` yields: the body itself and the value of each `return` written in it, outside
    /// the closures it writes. The same rule as a function body's.
    pub(in crate::types) fn yields_of_closure(design: &Design, body: BodyExpressionId) -> Vec<BodyExpressionId> {
        std::iter::once(body).chain(Self::returns_in(design, vec![body])).collect()
    }

    /// The value of each `break` of the `loop` whose body is `body`: the ones written in it, outside the closures it writes and the
    /// loops inside it (a `break` there ends that loop). A `loop` yields the join of these, as a block yields its tail.
    pub(in crate::types) fn breaks_of_loop(design: &Design, body: &BlockNode) -> Vec<BodyExpressionId> {
        let walk = crate::pom::BodyWalk::new(design);
        let mut pending = walk.block_expressions(body);
        let mut breaks = Vec::new();
        while let Some(expr) = pending.pop() {
            match &design.expression_node(expr).kind {
                BodyExpressionKind::Closure { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } => continue,
                BodyExpressionKind::Break(Some(value)) => breaks.push(*value),
                _ => {}
            }
            pending.extend(walk.expression_children(&design.expression_node(expr).kind));
        }
        breaks
    }

    /// The value of each `return` written in `roots` and their parts, outside the closures they write.
    fn returns_in(design: &Design, roots: Vec<BodyExpressionId>) -> Vec<BodyExpressionId> {
        let walk = crate::pom::BodyWalk::new(design);
        let mut pending = roots;
        let mut returns = Vec::new();
        while let Some(expr) = pending.pop() {
            match &design.expression_node(expr).kind {
                BodyExpressionKind::Closure { .. } => continue,
                BodyExpressionKind::Return(Some(value)) => returns.push(*value),
                _ => {}
            }
            pending.extend(walk.expression_children(&design.expression_node(expr).kind));
        }
        returns
    }
}
