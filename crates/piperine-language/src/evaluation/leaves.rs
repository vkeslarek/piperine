//! Elaboration values (P2.1, P2.2): a value whose type has no `Repr` and is no `fn` pointer (a `str`, a closure, a template, an
//! instance name, an `Iterator<T>`, a range, an `Event`, a reference, or an aggregate with such a part) is a choice among a finite
//! set of **leaves**, each a site of the source. What a run holds of it is the **selector**, which leaf it is, and the
//! **environment** of that leaf, the run-time values the leaf reads (what a closure captures, the operands of a range).
//!
//! [`LeafSets::of`] gives every expression of an elaboration-value type its [`LeafSet`]: the leaves that can reach it. A local
//! assigned in a loop and a parameter of a recursive function reach a fixed point: the sets only grow, over the finite sites of
//! the source, and the walk stops when a pass adds nothing (the least fixed point). The tables are a side table of the
//! evaluator: the POM is read, never written.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BlockNode, BodyPatternKind, DeclarationId, DeclarationKind, Design, PatternId, PomResolution};
use crate::types::{Callee, Capture, CheckedType, Types};

/// What a leaf is: the kind of the source site that makes the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeafKind {
    /// A string literal (§1.2.9): a text leaf, with no environment.
    Text,
    /// A closure expression (§1.2.11): its environment is what it captures.
    Closure,
    /// A function item named as a value (§1.5.10): no environment.
    Function,
    /// A template expression (§8.4.1): a module named as a value.
    Template,
    /// A placement whose value is the instance it names.
    Instance,
    /// An iterator chain (H.7): `iter()`, a range made an iterator, an adaptor.
    Iterator,
    /// A range expression (§1.5.11, H.6): its environment is its bounds.
    Range,
    /// An event source (§13): `cross`, `at`, `changed()`, `settle()` and the events of a carrier.
    Event,
    /// An elaborated carrier or node (§3 rule 7): a reference.
    Reference,
}

/// One leaf: a site of the source and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Leaf {
    /// The expression that makes the value.
    pub site: BodyExpressionId,
    /// What the site makes.
    pub kind: LeafKind,
}

/// The finite, ordered set of leaves that can reach an expression (P2.2), ordered by site.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct LeafSet {
    /// The leaves, each once, in the order of their sites.
    leaves: BTreeSet<Leaf>,
}

impl LeafSet {
    /// The set of the one leaf `leaf`.
    pub fn one(leaf: Leaf) -> LeafSet {
        LeafSet { leaves: BTreeSet::from([leaf]) }
    }

    /// The leaves, in the order of their sites.
    pub fn leaves(&self) -> impl Iterator<Item = &Leaf> {
        self.leaves.iter()
    }

    /// The number of leaves.
    pub fn len(&self) -> usize {
        self.leaves.len()
    }

    /// Whether no leaf reaches the expression yet.
    pub fn is_empty(&self) -> bool {
        self.leaves.is_empty()
    }

    /// The sites of the leaves, in order.
    pub fn sites(&self) -> Vec<BodyExpressionId> {
        self.leaves.iter().map(|leaf| leaf.site).collect()
    }

    /// The index of `site` in the set: the tag of its variant in the lowered enum (P2.2).
    pub fn position(&self, site: BodyExpressionId) -> Option<usize> {
        self.leaves.iter().position(|leaf| leaf.site == site)
    }

    /// Whether `leaf` is one of the set.
    pub fn contains(&self, leaf: &Leaf) -> bool {
        self.leaves.contains(leaf)
    }

    /// Adds the leaves of `other`; gives whether the set grew.
    pub fn absorb(&mut self, other: &LeafSet) -> bool {
        let before = self.leaves.len();
        self.leaves.extend(other.leaves.iter().copied());
        self.leaves.len() > before
    }
}

/// Which leaf a value is (P2.2): fixed when one leaf reaches it, chosen when more than one does. A chosen selector is a value of
/// the stage of what chooses it: a run-time choice is the datum a run holds, and a reading of it dispatches (P2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector {
    /// The one leaf of the set, by its index.
    Fixed(usize),
    /// One of the leaves, chosen by the value the expression evaluates to.
    Chosen,
}

/// The environment of one leaf: the run-time values the leaf reads that are not its own (P2.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeafEnvironment {
    /// The leaf.
    pub leaf: Leaf,
    /// The names a closure captures (§1.5.14), each copied when the closure is made.
    pub captured: Vec<DeclarationId>,
    /// The operands of the site the run evaluates where the value is made (the bounds of a range).
    pub operands: Vec<BodyExpressionId>,
}

/// A value with no `Repr` (P2.2): its leaves, its selector and the environment of each leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElaborationValue {
    /// The leaves that can reach the value.
    pub leaves: LeafSet,
    /// Which leaf the value is.
    pub selector: Selector,
    /// The environment of each leaf, in the order of the leaves.
    pub environment: Vec<LeafEnvironment>,
}

/// Which types are the types of elaboration values: a type with no `Repr` that is no `fn` pointer (P2.1), decided by the type's
/// meaning and never by its spelling.
pub struct ElaborationTypes<'t, 'd> {
    /// The check whose types are asked.
    types: &'t Types<'d>,
}

impl<'t, 'd> ElaborationTypes<'t, 'd> {
    /// The judge of the types of `types`.
    pub fn new(types: &'t Types<'d>) -> Self {
        ElaborationTypes { types }
    }

    /// Whether a value of `ty` is an elaboration value: the type, or one of its parts, has no `Repr` and is no `fn` pointer.
    pub fn holds(&self, ty: &CheckedType) -> bool {
        self.holds_visiting(ty, &mut BTreeSet::new())
    }

    /// [`ElaborationTypes::holds`], `visited` holding the nominal types being walked.
    fn holds_visiting(&self, ty: &CheckedType, visited: &mut BTreeSet<DeclarationId>) -> bool {
        match ty {
            CheckedType::Str | CheckedType::Event | CheckedType::Iterator { .. } | CheckedType::Range { .. } | CheckedType::Module(_) => true,
            CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode => true,
            CheckedType::Fn(_, _, capture) => !matches!(capture, Capture::Pointer),
            CheckedType::Tuple(parts) => parts.iter().any(|part| self.holds_visiting(part, visited)),
            CheckedType::Array(element, _) => self.holds_visiting(element, visited),
            CheckedType::Record(record) => record.fields.iter().any(|field| self.holds_visiting(&field.value_type, visited)),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => visited.insert(nominal.declaration) && self.nominal_holds(nominal, visited),
            _ => false,
        }
    }

    /// Whether a field of the struct `nominal`, or of a variant of the enum `nominal`, holds an elaboration value.
    fn nominal_holds(&self, nominal: &crate::types::Nominal, visited: &mut BTreeSet<DeclarationId>) -> bool {
        let design = self.types.design();
        let own = self.types.instance_fields(nominal.declaration, nominal);
        let variants = design.declaration_data(nominal.declaration).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Variant(_)));
        let fields: Vec<CheckedType> = own.into_iter().chain(variants.flat_map(|variant| self.types.instance_fields(variant, nominal))).map(|field| field.value_type).collect();
        fields.iter().any(|field| self.holds_visiting(field, visited))
    }
}

/// The leaf set of every expression of an elaboration-value type in one checked design, and of every name such a value is bound
/// to: a side table of the evaluator.
#[derive(Debug, Clone, Default)]
pub struct LeafSets {
    /// The leaves of each expression of an elaboration-value type.
    expressions: BTreeMap<BodyExpressionId, LeafSet>,
    /// The leaves of each local, parameter, constant and body `let` an elaboration value is bound or assigned to.
    bindings: BTreeMap<DeclarationId, LeafSet>,
    /// The leaves each function returns.
    results: BTreeMap<DeclarationId, LeafSet>,
}

impl LeafSets {
    /// The leaf sets of `design` checked as `types`: the least fixed point of the flow of leaves through bindings, assignments,
    /// calls and results.
    pub fn of(design: &Design, types: &Types<'_>) -> LeafSets {
        LeafSets::flowed(design, types, false)
    }

    /// [`LeafSets::of`] that also follows every function value, a `fn` pointer included: what the closure groups are
    /// formed from, since a function returns a chosen function value as a pointer.
    pub(super) fn of_functions(design: &Design, types: &Types<'_>) -> LeafSets {
        LeafSets::flowed(design, types, true)
    }

    /// The fixed point of the flow, `pointers` saying whether `fn` pointers are followed.
    fn flowed(design: &Design, types: &Types<'_>, pointers: bool) -> LeafSets {
        let mut flow = LeafFlow { design, types, judge: ElaborationTypes::new(types), pointers, sets: LeafSets::default() };
        while flow.pass() {}
        flow.sets
    }

    /// Every expression of an elaboration-value type with its leaves, in the order of the expressions.
    pub fn expressions(&self) -> impl Iterator<Item = (BodyExpressionId, &LeafSet)> {
        self.expressions.iter().map(|(expression, set)| (*expression, set))
    }

    /// Every name an elaboration value is bound or assigned to, with its leaves.
    pub fn bindings(&self) -> impl Iterator<Item = (DeclarationId, &LeafSet)> {
        self.bindings.iter().map(|(binding, set)| (*binding, set))
    }

    /// The leaves that can reach `expression`; `None` for an expression of a type that is no elaboration value.
    pub fn of_expression(&self, expression: BodyExpressionId) -> Option<&LeafSet> {
        self.expressions.get(&expression)
    }

    /// The leaves a local, parameter, constant or body `let` can hold.
    pub fn of_binding(&self, binding: DeclarationId) -> Option<&LeafSet> {
        self.bindings.get(&binding)
    }

    /// The leaves the function `function` can return.
    pub fn of_result(&self, function: DeclarationId) -> Option<&LeafSet> {
        self.results.get(&function)
    }

    /// The elaboration value `expression` evaluates to: its leaves, its selector and each leaf's environment.
    pub fn value(&self, design: &Design, types: &Types<'_>, expression: BodyExpressionId) -> Option<ElaborationValue> {
        let leaves = self.expressions.get(&expression)?.clone();
        let selector = if leaves.len() == 1 { Selector::Fixed(0) } else { Selector::Chosen };
        let environment = leaves.leaves().map(|leaf| LeafEnvironment::of(design, types, *leaf)).collect();
        Some(ElaborationValue { leaves, selector, environment })
    }
}

impl LeafEnvironment {
    /// The environment of `leaf`: what a closure captures, the bounds of a range; nothing for any other leaf.
    fn of(design: &Design, types: &Types<'_>, leaf: Leaf) -> LeafEnvironment {
        let captured = match leaf.kind {
            LeafKind::Closure => types.closure_captures(leaf.site).map(|names| names.iter().copied().collect()).unwrap_or_default(),
            _ => Vec::new(),
        };
        let operands = match (&design.expression_node(leaf.site).kind, leaf.kind) {
            (BodyExpressionKind::Range { low, high, .. }, LeafKind::Range) => low.iter().chain(high.iter()).copied().collect(),
            _ => Vec::new(),
        };
        LeafEnvironment { leaf, captured, operands }
    }
}

/// One walk of the flow of leaves over a design, growing [`LeafSets`] pass by pass.
struct LeafFlow<'a, 'd> {
    /// The design read.
    design: &'a Design,
    /// Its check.
    types: &'a Types<'d>,
    /// Which types are elaboration values.
    judge: ElaborationTypes<'a, 'd>,
    /// Whether `fn` pointers are followed beside the elaboration values.
    pointers: bool,
    /// The sets found so far.
    sets: LeafSets,
}

impl LeafFlow<'_, '_> {
    /// One pass over every expression and statement of the design; gives whether a set grew.
    fn pass(&mut self) -> bool {
        let mut grew = false;
        for index in 0..self.design.expression_count() {
            grew |= self.expression(BodyExpressionId(index as u32));
        }
        for index in 0..self.design.statement_count() {
            grew |= self.statement(BodyStatementId(index as u32));
        }
        for index in 0..self.design.declaration_count() {
            grew |= self.declaration(DeclarationId(index as u32));
        }
        grew
    }

    /// Whether `expression` has an elaboration-value type.
    fn is_elaboration(&self, expression: BodyExpressionId) -> bool {
        self.types.value_type(expression).is_some_and(|ty| self.judge.holds(ty) || (self.pointers && Self::holds_function(ty)))
    }

    /// Whether `ty` is a function value, or a tuple that holds one at any depth: a tuple of `fn` pointers is no elaboration
    /// value, and what flows into it reaches the parameter it is given whole to all the same.
    fn holds_function(ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Fn(..) => true,
            CheckedType::Tuple(parts) => parts.iter().any(Self::holds_function),
            _ => false,
        }
    }

    /// The leaves found for `expression` so far: none for one not reached yet.
    fn current(&self, expression: BodyExpressionId) -> LeafSet {
        self.sets.expressions.get(&expression).cloned().unwrap_or_default()
    }

    /// Grows the set of `expression` by what flows into it, and what it sends on (an assignment, an argument, a scrutinee).
    fn expression(&mut self, expression: BodyExpressionId) -> bool {
        let mut grew = self.pass_on(expression);
        if self.is_elaboration(expression) {
            let found = self.flows_into(expression);
            grew |= self.sets.expressions.entry(expression).or_default().absorb(&found);
        }
        grew
    }

    /// The leaves that reach `expression` from its operands, the names it reads and the functions it calls.
    fn flows_into(&self, expression: BodyExpressionId) -> LeafSet {
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Try(inner) => self.current(*inner),
            BodyExpressionKind::Path(path) => self.path(expression, self.design.path_node(*path).segments.last().map(|segment| segment.resolution)),
            BodyExpressionKind::Block(block) => self.tail(block),
            BodyExpressionKind::If { then, else_, .. } => self.union([self.tail(then)].into_iter().chain(else_.map(|other| self.current(other)))),
            BodyExpressionKind::Match { arms, .. } => self.union(arms.iter().map(|arm| self.current(arm.body))),
            BodyExpressionKind::Tuple(parts) | BodyExpressionKind::Array(parts) => self.union(parts.iter().map(|part| self.current(*part))),
            BodyExpressionKind::ArrayRepeat { element, .. } => self.current(*element),
            BodyExpressionKind::Struct { fields, .. } => self.union(fields.iter().map(|field| self.current(field.value))),
            BodyExpressionKind::Field { expression: whole, .. } | BodyExpressionKind::Index { expression: whole, .. } if self.is_elaboration(*whole) => self.current(*whole),
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } => self.called(expression),
            _ => self.own(expression),
        }
    }

    /// The union of `sets`.
    fn union(&self, sets: impl IntoIterator<Item = LeafSet>) -> LeafSet {
        let mut union = LeafSet::default();
        for set in sets {
            union.absorb(&set);
        }
        union
    }

    /// The leaves of the value of `block`: those of its last expression when it has no `;`.
    fn tail(&self, block: &BlockNode) -> LeafSet {
        match block.statements.last().map(|last| &self.design.statement_node(*last).kind) {
            Some(BodyStatementKind::Expression { expression, semi: false }) => self.current(*expression),
            _ => LeafSet::default(),
        }
    }

    /// The leaves a path reads: what a binding holds, or the site itself when it names a function, a module or a carrier.
    fn path(&self, expression: BodyExpressionId, resolution: Option<PomResolution>) -> LeafSet {
        match resolution {
            Some(PomResolution::Declaration(declaration)) if self.binds(declaration) => self.sets.bindings.get(&declaration).cloned().unwrap_or_default(),
            _ => self.own(expression),
        }
    }

    /// Whether `declaration` is a name a value is bound or assigned to: a local, a parameter, a constant, a body `let`, a param.
    fn binds(&self, declaration: DeclarationId) -> bool {
        matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Binding(_) | DeclarationKind::FnParam(_) | DeclarationKind::Const(_) | DeclarationKind::Let(_) | DeclarationKind::Param(_))
    }

    /// The leaves of a call: what the function it calls returns, or the call itself as a leaf when it is no function of the
    /// design (a core event, an iterator adaptor, a placement).
    fn called(&self, call: BodyExpressionId) -> LeafSet {
        match self.callee_function(call) {
            Some(function) if self.has_body(function) => self.sets.results.get(&function).cloned().unwrap_or_default(),
            _ => self.own(call),
        }
    }

    /// The function of the design `call` reaches, when it reaches one.
    fn callee_function(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        match self.types.callee(call)? {
            Callee::Function(function) | Callee::Method(function) => Some(function),
            _ => None,
        }
    }

    /// Whether `function` has a body written in the source.
    fn has_body(&self, function: DeclarationId) -> bool {
        matches!(&self.design.declaration_data(function).kind, DeclarationKind::Fn(data) if data.body.is_some())
    }

    /// `expression` as a leaf of its own, its kind read from its type and its form.
    fn own(&self, expression: BodyExpressionId) -> LeafSet {
        match self.types.value_type(expression).and_then(|ty| self.kind_of(expression, ty)) {
            Some(kind) => LeafSet::one(Leaf { site: expression, kind }),
            None => LeafSet::default(),
        }
    }

    /// The kind of leaf `expression` of type `ty` is; `None` for an aggregate, whose leaves are its parts'.
    fn kind_of(&self, expression: BodyExpressionId, ty: &CheckedType) -> Option<LeafKind> {
        let node = &self.design.expression_node(expression).kind;
        Some(match ty {
            CheckedType::Str => LeafKind::Text,
            CheckedType::Fn(..) if matches!(node, BodyExpressionKind::Closure { .. }) => LeafKind::Closure,
            CheckedType::Fn(..) => LeafKind::Function,
            CheckedType::Module(_) if matches!(node, BodyExpressionKind::Call { .. }) => LeafKind::Instance,
            CheckedType::Module(_) => LeafKind::Template,
            CheckedType::Iterator { .. } => LeafKind::Iterator,
            CheckedType::Range { .. } => LeafKind::Range,
            CheckedType::Event => LeafKind::Event,
            CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode => LeafKind::Reference,
            _ => return None,
        })
    }

    /// Sends the leaves of `expression` on: to the name an assignment writes, to the parameters of the function or closure a call
    /// reaches, to the bindings of the arms of a `match` and of an `if let`, and to the result of the function a `return` leaves.
    fn pass_on(&mut self, expression: BodyExpressionId) -> bool {
        match self.design.expression_node(expression).kind.clone() {
            BodyExpressionKind::Assign { op: None, left, right } => self.assign(left, right),
            BodyExpressionKind::Call { callee, arguments, .. } => self.pass_arguments(expression, callee, &arguments),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => self.pass_method_arguments(expression, receiver, &arguments),
            BodyExpressionKind::Match { scrutinee, arms } => arms.iter().fold(false, |grew, arm| self.bind_pattern(arm.pattern, &self.current(scrutinee)) | grew),
            BodyExpressionKind::Let { pattern, expression: value } => self.bind_pattern(pattern, &self.current(value)),
            BodyExpressionKind::Return(Some(value)) => self.return_value(expression, value),
            _ => false,
        }
    }

    /// `left = right`: the name `left` writes holds the leaves of `right` too.
    fn assign(&mut self, left: BodyExpressionId, right: BodyExpressionId) -> bool {
        match self.written_name(left) {
            Some(name) => {
                let found = self.current(right);
                self.sets.bindings.entry(name).or_default().absorb(&found)
            }
            None => false,
        }
    }

    /// The name an assignment target writes: the path itself, or the name under a field or an element.
    fn written_name(&self, target: BodyExpressionId) -> Option<DeclarationId> {
        match &self.design.expression_node(target).kind {
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(declaration)) if self.binds(declaration) => Some(declaration),
                _ => None,
            },
            BodyExpressionKind::Field { expression, .. } | BodyExpressionKind::Index { expression, .. } | BodyExpressionKind::Parenthesized(expression) => self.written_name(*expression),
            _ => None,
        }
    }

    /// The arguments of the call `call` of `callee`: each one's leaves reach the parameter it binds, of the function of the
    /// design the call reaches or of each closure that can be the callee.
    fn pass_arguments(&mut self, call: BodyExpressionId, callee: BodyExpressionId, arguments: &[BodyArgument]) -> bool {
        let values: Vec<BodyExpressionId> = arguments.iter().map(|argument| argument.value).collect();
        let mut grew = match self.callee_function(call) {
            Some(function) => self.bind_parameters(function, &values, 0),
            None => false,
        };
        for leaf in self.current(callee).leaves().copied().collect::<Vec<_>>() {
            grew |= self.bind_closure_parameters(leaf, &values);
        }
        grew
    }

    /// The arguments of the method call `call`: the receiver binds `self`, then each argument the parameter after it.
    fn pass_method_arguments(&mut self, call: BodyExpressionId, receiver: BodyExpressionId, arguments: &[BodyArgument]) -> bool {
        let values: Vec<BodyExpressionId> = std::iter::once(receiver).chain(arguments.iter().map(|argument| argument.value)).collect();
        match self.callee_function(call) {
            Some(function) => self.bind_parameters(function, &values, 0),
            None => false,
        }
    }

    /// The parameters of `function` from the `skip`-th on take the leaves of `values`, in order.
    fn bind_parameters(&mut self, function: DeclarationId, values: &[BodyExpressionId], skip: usize) -> bool {
        let parameters: Vec<DeclarationId> = self.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).skip(skip).collect();
        let mut grew = false;
        for (parameter, value) in parameters.into_iter().zip(values) {
            let found = self.current(*value);
            grew |= self.sets.bindings.entry(parameter).or_default().absorb(&found);
        }
        grew
    }

    /// The parameters of the closure `leaf`, when it is one, take the leaves of `values`, in order.
    fn bind_closure_parameters(&mut self, leaf: Leaf, values: &[BodyExpressionId]) -> bool {
        let BodyExpressionKind::Closure { params, .. } = self.design.expression_node(leaf.site).kind.clone() else { return false };
        let mut grew = false;
        for (param, value) in params.iter().zip(values) {
            grew |= self.bind_pattern(param.pattern, &self.current(*value));
        }
        grew
    }

    /// Every name `pattern` binds holds the leaves of `found` too.
    fn bind_pattern(&mut self, pattern: PatternId, found: &LeafSet) -> bool {
        if found.is_empty() {
            return false;
        }
        let mut names = Vec::new();
        self.pattern_names(pattern, &mut names);
        names.into_iter().fold(false, |grew, name| self.sets.bindings.entry(name).or_default().absorb(found) | grew)
    }

    /// The names `pattern` binds, in order.
    fn pattern_names(&self, pattern: PatternId, names: &mut Vec<DeclarationId>) {
        match &self.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub, resolution: PomResolution::Unresolved, .. } => {
                names.push(*binding);
                sub.iter().for_each(|sub| self.pattern_names(*sub, names));
            }
            BodyPatternKind::Tuple(parts) | BodyPatternKind::Or(parts) | BodyPatternKind::Array(parts) | BodyPatternKind::TupleStruct { patterns: parts, .. } => parts.iter().for_each(|part| self.pattern_names(*part, names)),
            BodyPatternKind::Struct { fields, .. } => fields.iter().for_each(|field| {
                names.extend(field.binding);
                field.pattern.iter().for_each(|part| self.pattern_names(*part, names));
            }),
            _ => {}
        }
    }

    /// `return value`: the function it leaves returns the leaves of `value` too.
    fn return_value(&mut self, at: BodyExpressionId, value: BodyExpressionId) -> bool {
        let function = self.design.expression_node(at).owner;
        let found = self.current(value);
        self.sets.results.entry(function).or_default().absorb(&found)
    }

    /// A `let` statement binds the leaves of its initial value.
    fn statement(&mut self, statement: BodyStatementId) -> bool {
        match self.design.statement_node(statement).kind.clone() {
            BodyStatementKind::Let { pattern, initial_value: Some(value), .. } => self.bind_pattern(pattern, &self.current(value)),
            _ => false,
        }
    }

    /// A function returns the leaves of its body's value; a constant and a body `let` hold those of their value.
    fn declaration(&mut self, declaration: DeclarationId) -> bool {
        match self.design.declaration_data(declaration).kind.clone() {
            DeclarationKind::Fn(data) => match data.body {
                Some(body) => {
                    let found = self.tail(&body);
                    self.sets.results.entry(declaration).or_default().absorb(&found)
                }
                None => false,
            },
            DeclarationKind::Const(data) => self.bind_value(declaration, data.value),
            DeclarationKind::Let(data) => self.bind_pattern(data.pattern, &self.current(data.value)),
            DeclarationKind::Param(data) => self.bind_value(declaration, data.default),
            _ => false,
        }
    }

    /// The name `declaration` holds the leaves of `value`, when it has one.
    fn bind_value(&mut self, declaration: DeclarationId, value: Option<BodyExpressionId>) -> bool {
        let Some(value) = value else { return false };
        let found = self.current(value);
        !found.is_empty() && self.sets.bindings.entry(declaration).or_default().absorb(&found)
    }
}
