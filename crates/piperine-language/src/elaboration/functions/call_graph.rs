//! [`CallGraph`]: what a call reaches, instance by instance. A call names its callee outright, or leaves it to the types of the
//! instance it stands in: a method through a bound, a function of a trait through a type parameter. So a function calls one set of
//! functions at one list of generic arguments and another set at another, and what a call reaches (an `emit`, a session parameter, a
//! site, an event source, itself) is asked of the function at its arguments, never of the function alone.
//!
//! The functions a call names and those it only holds as values (`apply(note, x)`) are followed alike: a function value may be called
//! wherever it goes. What a closure calls is called by the function that writes it.

use std::collections::{BTreeMap, BTreeSet};

use super::FunctionLowering;
use crate::elaboration::analog::core_sites::CoreSite;
use crate::elaboration::elaborator::{ElaboratorScope, IntrinsicReach};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem};
use crate::types::{Callee, GenericValue, Substitution};

/// What a call of a function at its generic arguments reaches, itself and through every function it calls.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::elaboration) struct CallReach {
    /// It writes a record (§19).
    pub(in crate::elaboration) emits: bool,
    /// It reads a session parameter.
    pub(in crate::elaboration) reads_session: bool,
    /// It has a site of its own in an `analog` block (§3 rule 12).
    pub(in crate::elaboration) makes_structure: bool,
    /// The analog intrinsics it reaches.
    pub(in crate::elaboration) intrinsics: IntrinsicReach,
    /// It gives a `cross` or an `at` (§13 rule 10).
    pub(in crate::elaboration) gives_event: bool,
    /// It places an `at`, which is an instance (§13 rule 10).
    pub(in crate::elaboration) places_at: bool,
    /// It is on a call cycle, or calls a function that is.
    pub(in crate::elaboration) recursive: bool,
}

impl CallReach {
    /// Adds what `other` reaches.
    fn join(&mut self, other: CallReach) {
        self.emits |= other.emits;
        self.reads_session |= other.reads_session;
        self.makes_structure |= other.makes_structure;
        self.intrinsics.join(other.intrinsics);
        self.gives_event |= other.gives_event;
        self.places_at |= other.places_at;
        self.recursive |= other.recursive;
    }
}

/// One function at one list of generic arguments.
#[derive(Debug)]
struct CalledFunction {
    /// The function.
    function: DeclarationId,
    /// Its own generic arguments.
    under: Substitution,
    /// What its body does itself.
    own: CallReach,
    /// The functions its body calls or names, by number.
    called: Vec<usize>,
    /// Whether it can call itself, once asked.
    cyclic: Option<bool>,
    /// What it reaches, once asked.
    reached: Option<CallReach>,
}

/// The functions of a run the calls lowered so far reach, each at its generic arguments, with what it calls.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct CallGraph {
    /// The functions, by number.
    functions: Vec<CalledFunction>,
    /// The numbers of each function, by its list of arguments: a chain of a thousand instances finds each without comparing it with the
    /// ones before.
    numbers: BTreeMap<DeclarationId, BTreeMap<ArgumentList, usize>>,
}

/// The generic arguments of an instance, each beside its parameter.
type ArgumentList = Vec<(DeclarationId, GenericValue)>;

impl CallGraph {
    /// The number of `function` at the arguments `under`.
    fn number(&self, function: DeclarationId, under: &Substitution) -> Option<usize> {
        self.numbers.get(&function)?.get(&Self::argument_list(under)).copied()
    }

    /// The arguments `under` binds.
    fn argument_list(under: &Substitution) -> ArgumentList {
        under.entries().map(|(parameter, value)| (parameter, value.clone())).collect()
    }

    /// The number of `function` at the arguments `under`, added when it is new. A function at more lists of arguments than a run may
    /// specialise it for, or at one that makes a type with more parts than one may have (`is_endless`), calls itself with other arguments without end
    /// (Appendix C.2): it stands for the first of them, so the chain is the cycle it is, and lowering it reports the limit.
    fn added(&mut self, function: DeclarationId, under: Substitution, is_endless: impl Fn(usize) -> bool) -> usize {
        if let Some(known) = self.number(function, &under) {
            return known;
        }
        let numbers = self.numbers.entry(function).or_default();
        if !numbers.is_empty() && is_endless(numbers.len() + 1)
            && let Some(first) = numbers.values().min()
        {
            return *first;
        }
        let number = self.functions.len();
        numbers.insert(Self::argument_list(&under), number);
        self.functions.push(CalledFunction { function, under, own: CallReach::default(), called: Vec::new(), cyclic: None, reached: None });
        number
    }

    /// The numbers `from` reaches, itself included.
    fn reachable(&self, from: impl IntoIterator<Item = usize>) -> BTreeSet<usize> {
        let mut open: Vec<usize> = from.into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(next) = open.pop() {
            if seen.insert(next) {
                open.extend(self.functions[next].called.iter().copied());
            }
        }
        seen
    }

    /// Whether the function `number` can call itself, directly or through others.
    fn is_cyclic(&mut self, number: usize) -> bool {
        if let Some(known) = self.functions[number].cyclic {
            return known;
        }
        let cyclic = self.reachable(self.functions[number].called.iter().copied()).contains(&number);
        self.functions[number].cyclic = Some(cyclic);
        cyclic
    }

    /// What the function `number` reaches.
    fn reach(&mut self, number: usize) -> CallReach {
        if let Some(known) = self.functions[number].reached {
            return known;
        }
        let mut reached = CallReach::default();
        for next in self.reachable([number]) {
            reached.join(self.functions[next].own);
            reached.recursive |= self.is_cyclic(next);
        }
        self.functions[number].reached = Some(reached);
        reached
    }
}

/// What some code does itself, and the functions it calls or names, each at the arguments given there.
#[derive(Default)]
struct FoundCalls {
    /// What the code does itself.
    own: CallReach,
    /// The functions.
    called: Vec<(DeclarationId, Substitution)>,
}

impl FunctionLowering<'_, '_, '_> {
    /// What a call of `function` reaches, its generic arguments those of the substitution in force.
    pub(in crate::elaboration) fn call_reach(&mut self, function: DeclarationId) -> CallReach {
        let number = self.instance_number(function);
        self.state.functions.calls.reach(number)
    }

    /// Whether `function` can call itself at the generic arguments of the substitution in force, directly or through others.
    pub(in crate::elaboration) fn is_on_a_cycle(&mut self, function: DeclarationId) -> bool {
        let number = self.instance_number(function);
        self.state.functions.calls.is_cyclic(number)
    }

    /// Whether the code of `expression`, the body of a closure in it included, writes a record: it calls or names a function that does,
    /// or a name that holds a function value that does (`digital/emitting_callables.rs`).
    pub(in crate::elaboration) fn expression_emits(&mut self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        let mut inside = vec![expression];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        if inside.iter().any(|read| self.state.design.path_declaration(*read).is_some_and(|name| scope.digital.emitting.contains_key(&name))) {
            return true;
        }
        let found = self.found_calls(&inside);
        found.called.into_iter().any(|(function, under)| {
            let outer = self.state.constants.set_substitution(under);
            let reach = self.call_reach(function);
            self.state.constants.set_substitution(outer);
            reach.emits
        })
    }

    /// Whether the call `expression` gives a `cross` or an `at` in the instance being lowered: it is one, or it runs a function that
    /// gives one (§13 rule 10).
    pub(in crate::elaboration) fn gives_event(&mut self, expression: BodyExpressionId) -> bool {
        matches!(self.state.types.core_item(expression), Some(LanguageItem::Cross | LanguageItem::At)) || self.run_reach(expression).is_some_and(|reach| reach.gives_event)
    }

    /// Whether the call `expression` places an `at` in the instance being lowered: it is one, or it runs a function that places one.
    pub(in crate::elaboration) fn places_at(&mut self, expression: BodyExpressionId) -> bool {
        self.state.types.core_item(expression) == Some(LanguageItem::At) || self.run_reach(expression).is_some_and(|reach| reach.places_at)
    }

    /// What the function the call `expression` runs in the instance being lowered reaches; `None` for a call that runs none.
    fn run_reach(&mut self, expression: BodyExpressionId) -> Option<CallReach> {
        let (function, under) = self.called_instance(expression)?;
        let outer = self.state.constants.set_substitution(under);
        let reach = self.call_reach(function);
        self.state.constants.set_substitution(outer);
        Some(reach)
    }

    /// The function the call or the operator `expression` runs where it stands and the generic arguments it runs it for: the one it
    /// names, the method of its receiver's type, or the one the `impl` of the instance gives a call through a bound. `None` for an
    /// expression that calls no function of the design. It reports nothing: the lowering of the call does.
    pub(in crate::elaboration) fn called_instance(&mut self, expression: BodyExpressionId) -> Option<(DeclarationId, Substitution)> {
        let reported = self.state.diagnostics.len();
        let found = self.resolved_callee(expression);
        self.state.diagnostics.truncate(reported);
        found
    }

    /// The number of `function` at the arguments of the substitution in force, every function it reaches added and read.
    fn instance_number(&mut self, function: DeclarationId) -> usize {
        let under = self.own_arguments(function, self.state.constants.substitution());
        if let Some(known) = self.state.functions.calls.number(function, &under) {
            return known;
        }
        let known = self.state.functions.calls.functions.len();
        let first = self.added(function, under);
        if first < known {
            return first;
        }
        let outer = self.state.constants.substitution().clone();
        let mut next = first;
        while let Some(read) = self.state.functions.calls.functions.get(next) {
            // one first met at arguments that make a type past the limit is refused where it is lowered: what it calls is not followed
            if self.state.types.instance_has_more_parts_than(self.state.constants.limits().type_parts, read.function, &read.under) {
                next += 1;
                continue;
            }
            let (function, under) = (read.function, read.under.clone());
            self.state.constants.set_substitution(under);
            let found = self.found_in_function(function);
            let mut called = Vec::new();
            for (callee, arguments) in found.called {
                let own = self.own_arguments(callee, &arguments);
                called.push(self.added(callee, own));
            }
            let read = &mut self.state.functions.calls.functions[next];
            (read.own, read.called) = (found.own, called);
            next += 1;
        }
        self.state.constants.set_substitution(outer);
        first
    }

    /// The number of `function` at its own arguments `under`, added when it is new.
    fn added(&mut self, function: DeclarationId, under: Substitution) -> usize {
        let limits = self.state.constants.limits();
        let is_too_large = self.state.types.instance_has_more_parts_than(limits.type_parts, function, &under);
        self.state.functions.calls.added(function, under, |count| is_too_large || limits.passed_by_specialisations(count))
    }

    /// Of `under`, what the body of `function` reads: its own parameters and those of the `impl` or the trait it is written in, `Self`
    /// of a trait among them.
    fn own_arguments(&self, function: DeclarationId, under: &Substitution) -> Substitution {
        let owner = self.state.design.declaration_data(function).parent;
        let mut own = Substitution::new();
        for (parameter, value) in under.entries() {
            let written_in = self.state.design.declaration_data(parameter).parent;
            if written_in == Some(function) || owner.is_some_and(|owner| parameter == owner || written_in == Some(owner)) {
                own.bind(parameter, value.clone());
            }
        }
        own
    }

    /// What the body of `function` does itself and calls. The writer of a record is one with no body to read.
    fn found_in_function(&mut self, function: DeclarationId) -> FoundCalls {
        let writes = self.state.design.language_items().item(function).is_some_and(|item| item == LanguageItem::Emit || item.reserved_stream().is_some());
        let body = match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(declared) => declared.body.clone(),
            _ => None,
        };
        let mut found = match body {
            Some(body) => {
                let inside = self.body_expressions(&body);
                self.found_calls(&inside)
            }
            None => FoundCalls::default(),
        };
        found.own.emits |= writes;
        found
    }

    /// What `expressions` do themselves, and the functions they call or name.
    fn found_calls(&mut self, expressions: &[BodyExpressionId]) -> FoundCalls {
        let mut found = FoundCalls::default();
        let callees: BTreeSet<BodyExpressionId> = expressions
            .iter()
            .filter_map(|expression| match &self.state.design.expression_node(*expression).kind {
                BodyExpressionKind::Call { callee, .. } => Some(*callee),
                _ => None,
            })
            .collect();
        for expression in expressions {
            let item = self.state.types.core_item(*expression);
            found.own.intrinsics.note(item);
            found.own.reads_session |= item == Some(LanguageItem::Simparam);
            found.own.makes_structure |= CoreSite::of(item).is_some() || matches!(item, Some(LanguageItem::AcStim | LanguageItem::BoundStep));
            found.own.gives_event |= matches!(item, Some(LanguageItem::Cross | LanguageItem::At));
            found.own.places_at |= item == Some(LanguageItem::At);
            if let Some(called) = self.called_instance(*expression) {
                found.called.push(called);
            } else if !callees.contains(expression)
                && let Some(named) = self.named_instance(*expression)
            {
                found.called.push(named);
            }
        }
        found
    }

    /// The function the path `expression` names as a value and the generic arguments it names it for; `None` for any other expression.
    pub(in crate::elaboration) fn named_instance(&mut self, expression: BodyExpressionId) -> Option<(DeclarationId, Substitution)> {
        let named = self.state.design.path_declaration(expression)?;
        matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)).then(|| {
            let reported = self.state.diagnostics.len();
            let instance = self.recorded_instance(expression, named);
            self.state.diagnostics.truncate(reported);
            instance
        })
    }

    /// [`Self::called_instance`], reporting what it meets.
    fn resolved_callee(&mut self, expression: BodyExpressionId) -> Option<(DeclarationId, Substitution)> {
        // `T::f(..)`, `Self::f(..)`, `S::f(..)`: the item the instance dispatches to, as its call does (`methods.rs`)
        if let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(expression).kind
            && let Ok(Some(dispatched)) = self.state.constants.associated_item(callee)
            && matches!(self.state.design.declaration_data(dispatched.item).kind, DeclarationKind::Fn(_))
        {
            return Some((dispatched.item, dispatched.substitution));
        }
        let function = match self.state.types.callee(expression)? {
            Callee::Function(function) => return Some(self.recorded_instance(expression, function)),
            Callee::Method(function) => function,
            Callee::Bound { item } => {
                let receiver = self.receiver_of(expression)?;
                let receiver_type = self.typed(receiver)?;
                self.values().bound_implementation(expression, item, &receiver_type)?
            }
            Callee::Core(_) | Callee::Module(_) => return None,
        };
        let receiver = self.receiver_of(expression)?;
        let scope = ElaboratorScope::new(self.state.design.declaration_data(self.state.design.expression_node(expression).owner).file);
        let arguments = self.values().method_instance(&scope, expression, function, receiver).unwrap_or_default();
        Some((function, self.instance_substitution(function, &arguments)))
    }

    /// `function` at the generic arguments the check recorded where `expression` calls or names it, read under the substitution in force.
    fn recorded_instance(&mut self, expression: BodyExpressionId, function: DeclarationId) -> (DeclarationId, Substitution) {
        let Some(recorded) = self.state.types.instantiation(expression).cloned() else { return (function, Substitution::new()) };
        let node = self.state.design.expression_node(expression);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        // the function's own parameters after those of its generic `impl` (§3.8.5)
        let own = self.state.types.method_arguments(expression).map(<[_]>::to_vec).unwrap_or_default();
        let arguments = recorded.arguments.iter().chain(&own).map(|value| self.concrete_argument(value, file, span)).collect::<Option<Vec<_>>>().unwrap_or_default();
        (function, self.instance_substitution(function, &arguments))
    }

    /// What the method or the operator `expression` calls is called on: its receiver, its first argument when it is called by path, its
    /// left operand.
    fn receiver_of(&self, expression: BodyExpressionId) -> Option<BodyExpressionId> {
        match &self.state.design.expression_node(expression).kind {
            BodyExpressionKind::MethodCall { receiver, .. } => Some(*receiver),
            BodyExpressionKind::Call { arguments, .. } => arguments.first().map(|argument| argument.value),
            BodyExpressionKind::Binary { left, .. } | BodyExpressionKind::Assign { left, .. } => Some(*left),
            BodyExpressionKind::Unary { expression: operand, .. } | BodyExpressionKind::Try(operand) => Some(*operand),
            _ => None,
        }
    }
}
