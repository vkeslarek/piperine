//! Which function values are held as a number (§1.5.14, §14.2.1). A closure or a function that takes a node (§3 rule 7), holds a site
//! (`ac_stim`, `bound_step`, `limit`, a function over a carrier), writes a record in `analog` code or differentiates belongs to the code
//! that calls it, so it is no function of the IR. Where a name the elaboration follows stands for it, its body is written out at the call
//! (`analog/intrinsic_reach.rs`, `digital/emitting_callables.rs`). Where it is a value of the run instead (chosen, assigned, stored,
//! returned), every value of its function type is held as the number of the function it is (`numbered_functions.rs`), and a call
//! runs the body that number names. The types are found once, before any type of the IR is built.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use super::ValueLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, BodyPatternKind, BodyStatementKind, DeclarationId, DeclarationKind, PatternId, PomResolution};
use crate::types::{Callee, CheckedType, Nominal, Types};

/// The function types whose values are held as a number.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct NumberedFunctionTypes {
    /// The types, each once.
    signatures: Vec<CheckedType>,
}

impl NumberedFunctionTypes {
    /// Whether no function value of the design is held as a number.
    pub(in crate::elaboration) fn is_empty(&self) -> bool {
        self.signatures.is_empty()
    }

    /// Whether a value of the function type `ty` is held as a number: it is one of the types found, or it takes or gives a value that
    /// holds one, which only code that knows the functions can read.
    pub(in crate::elaboration) fn holds(&self, types: &Types<'_>, ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Fn(..)) && self.mentions(types, ty)
    }

    /// Whether a value of `ty` is or holds a function value held as a number, or is a function that takes or gives one.
    pub(in crate::elaboration) fn mentions(&self, types: &Types<'_>, ty: &CheckedType) -> bool {
        !self.is_empty() && self.mentions_visiting(types, ty, &mut BTreeSet::new())
    }

    /// [`Self::mentions`], `visited` holding the nominal types being walked.
    fn mentions_visiting(&self, types: &Types<'_>, ty: &CheckedType, visited: &mut BTreeSet<DeclarationId>) -> bool {
        match ty {
            CheckedType::Fn(parameters, result, _) => self.signatures.iter().any(|signature| Self::is_one_type(signature, ty)) || parameters.iter().chain([result.as_ref()]).any(|part| self.mentions_visiting(types, part, visited)),
            CheckedType::Tuple(parts) => parts.iter().any(|part| self.mentions_visiting(types, part, visited)),
            CheckedType::Array(element, _) => self.mentions_visiting(types, element, visited),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => visited.insert(nominal.declaration) && Self::field_types(types, nominal).iter().any(|field| self.mentions_visiting(types, field, visited)),
            _ => false,
        }
    }

    /// The types of the fields of the struct `nominal`, or of every variant of the enum `nominal`.
    fn field_types(types: &Types<'_>, nominal: &Nominal) -> Vec<CheckedType> {
        let design = types.design();
        let variants = design.declaration_data(nominal.declaration).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Variant(_)));
        std::iter::once(nominal.declaration).chain(variants).flat_map(|owner| types.instance_fields(owner, nominal)).map(|field| field.value_type).collect()
    }

    /// Whether the function types `left` and `right` are one: equal, what they capture apart, or, for one of a generic function, which
    /// an instance settles, of one number of parameters.
    fn is_one_type(left: &CheckedType, right: &CheckedType) -> bool {
        match (left, right) {
            (CheckedType::Fn(taken, ..), CheckedType::Fn(given, ..)) if left.has_param() || right.has_param() => taken.len() == given.len(),
            _ => left == right,
        }
    }

    /// Adds `signature` when it is not there yet.
    fn add(&mut self, signature: &CheckedType) {
        if !self.signatures.contains(signature) {
            self.signatures.push(signature.clone());
        }
    }
}

/// The search for the function values that stand as a value of the run.
#[derive(Default)]
struct StandingFunctions {
    /// Every path that names each declaration, listed on the first use.
    paths: OnceCell<BTreeMap<DeclarationId, Vec<BodyExpressionId>>>,
    /// The names followed for the function value asked about.
    followed: BTreeSet<DeclarationId>,
}

impl ValueLowering<'_, '_, '_> {
    /// Finds the function types whose values are held as a number, before any type of the IR is built.
    pub(in crate::elaboration) fn find_numbered_function_types(&mut self) {
        let mut found = NumberedFunctionTypes::default();
        let mut search = StandingFunctions::default();
        let in_analog = OnceCell::new();
        let types = self.state.types;
        for expression in (0..self.state.design.expression_count() as u32).map(BodyExpressionId) {
            let Some(signature) = types.value_type(expression).filter(|found| matches!(found, CheckedType::Fn(..))) else { continue };
            search.followed.clear();
            if self.belongs_to_its_caller(expression, &in_analog) && self.stands_as_a_value(&mut search, expression) {
                found.add(signature);
            }
        }
        self.state.values.numbered_types = found;
    }

    /// Whether `expression` is a closure or the name of a function that is no function of the IR: it takes a node, which only the call
    /// names (§3 rule 7), it holds a site, it writes a record in code where a closure writes none, or it is a closure that
    /// differentiates, whose tangents are those of its caller.
    fn belongs_to_its_caller(&mut self, expression: BodyExpressionId, in_analog: &OnceCell<BTreeSet<DeclarationId>>) -> bool {
        let is_closure = matches!(self.state.design.expression_node(expression).kind, BodyExpressionKind::Closure { .. });
        let reach = match self.function_named(expression) {
            Some(function) => self.function_reach(function),
            None if is_closure => self.expression_reach(expression),
            None => return false,
        };
        self.runs_where_a_node_is_named(expression) || reach.holds_site() || is_closure && reach.differentiates || self.writes_records_of_its_caller(expression, in_analog)
    }

    /// Whether the function value `expression` takes a node and gives a value of the run: one that gives hardware is chosen at elaboration
    /// (§1.4.7).
    fn runs_where_a_node_is_named(&mut self, expression: BodyExpressionId) -> bool {
        let Some(CheckedType::Fn(_, result, _)) = self.typed(expression) else { return false };
        !matches!(result.innermost(), CheckedType::Module(_)) && !self.analog().is_no_value_of_a_run(&result) && self.analog().takes_a_node(expression)
    }

    /// The function the path `expression` names.
    fn function_named(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expression).kind else { return None };
        let PomResolution::Declaration(named) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)).then_some(named)
    }

    /// Whether the function value `expression` writes a record and is written in code where no closure of the IR writes one: `analog`
    /// code, a function it reaches, or a recursion that emits (`digital/emitting_callables.rs`).
    fn writes_records_of_its_caller(&mut self, expression: BodyExpressionId, in_analog: &OnceCell<BTreeSet<DeclarationId>>) -> bool {
        let design = self.state.design;
        let owner = design.expression_node(expression).owner;
        let data = design.declaration_data(owner);
        let file = data.file;
        let is_analog = match &data.kind {
            DeclarationKind::Behavior(behavior) => behavior.kind == BehaviorKind::Analog,
            DeclarationKind::Let(_) => true,
            DeclarationKind::Fn(_) => in_analog.get_or_init(|| self.functions_of_analog_code()).contains(&owner) || self.functions().call_reach(owner).recursive,
            _ => false,
        };
        is_analog && self.functions().expression_emits(&ElaboratorScope::new(file), expression)
    }

    /// Every function the `analog` blocks and the body `let`s of the design reach.
    fn functions_of_analog_code(&self) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let is_analog = |owner: DeclarationId| match &design.declaration_data(owner).kind {
            DeclarationKind::Behavior(behavior) => behavior.kind == BehaviorKind::Analog,
            DeclarationKind::Let(_) => true,
            _ => false,
        };
        let written: Vec<BodyExpressionId> = (0..design.expression_count() as u32).map(BodyExpressionId).filter(|expression| is_analog(design.expression_node(*expression).owner)).collect();
        self.functions_reached_from(&written)
    }

    // ---- where a function value goes -----------------------------------------------------------

    /// Whether the function value `expression` is a value of the run somewhere: any use but a call of it, a `let` or a parameter that
    /// is never assigned, whose own uses are followed, and an argument of a core form.
    fn stands_as_a_value(&self, search: &mut StandingFunctions, expression: BodyExpressionId) -> bool {
        let design = self.state.design;
        let mut at = expression;
        loop {
            if let Some(statement) = design.enclosing_statement(at) {
                return match &design.statement_node(statement).kind {
                    BodyStatementKind::Let { pattern, initial_value, .. } if *initial_value == Some(at) => self.pattern_stands_as_a_value(search, *pattern),
                    _ => true,
                };
            }
            let Some(parent) = design.parent_expression(at) else {
                return match &design.declaration_data(design.expression_node(at).owner).kind {
                    DeclarationKind::Let(data) => data.value != at || self.pattern_stands_as_a_value(search, data.pattern),
                    // a `const` that holds a function value is read as its expression (§3.9.2)
                    DeclarationKind::Const(_) => true,
                    // the default of a param is read at elaboration
                    _ => false,
                };
            };
            match &design.expression_node(parent).kind {
                BodyExpressionKind::Parenthesized(_) => at = parent,
                BodyExpressionKind::Call { callee, .. } if *callee == at => return false,
                BodyExpressionKind::Call { params: Some(fields), .. } if fields.iter().any(|field| field.value == at) => return self.param_stands_as_a_value(search, fields, at),
                BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } => return self.argument_stands_as_a_value(search, parent, at),
                _ => return true,
            }
        }
    }

    /// Whether the function value bound by `pattern` is a value of the run somewhere: one a pattern takes out of a whole is.
    fn pattern_stands_as_a_value(&self, search: &mut StandingFunctions, pattern: PatternId) -> bool {
        match self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => self.name_stands_as_a_value(search, binding),
            _ => true,
        }
    }

    /// Whether the function value the name `name` holds is a value of the run somewhere: the run assigns the name, or a read of it is.
    fn name_stands_as_a_value(&self, search: &mut StandingFunctions, name: DeclarationId) -> bool {
        if !search.followed.insert(name) {
            return false;
        }
        if self.state.types.is_assigned(name) {
            return true;
        }
        let reads = search.paths.get_or_init(|| self.paths_by_declaration()).get(&name).cloned().unwrap_or_default();
        reads.into_iter().any(|read| self.stands_as_a_value(search, read))
    }

    /// Every path of the design by the declaration it names.
    fn paths_by_declaration(&self) -> BTreeMap<DeclarationId, Vec<BodyExpressionId>> {
        let design = self.state.design;
        let mut paths: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for expression in (0..design.expression_count() as u32).map(BodyExpressionId) {
            let BodyExpressionKind::Path(path) = &design.expression_node(expression).kind else { continue };
            if let Some(PomResolution::Declaration(named)) = design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                paths.entry(named).or_default().push(expression);
            }
        }
        paths
    }

    /// Whether the function value `given` binds to a module param through `fields` is a value of the run in the module.
    fn param_stands_as_a_value(&self, search: &mut StandingFunctions, fields: &[BodyFieldInitializer], given: BodyExpressionId) -> bool {
        fields.iter().filter(|field| field.value == given).any(|field| match field.resolution {
            PomResolution::Declaration(param) => self.name_stands_as_a_value(search, param),
            _ => true,
        })
    }

    /// Whether the function value `argument` of the call `call` is a value of the run: the parameter it binds is, or what it is given
    /// to is no function whose body the call writes out.
    fn argument_stands_as_a_value(&self, search: &mut StandingFunctions, call: BodyExpressionId, argument: BodyExpressionId) -> bool {
        match self.state.types.callee(call) {
            Some(Callee::Function(function) | Callee::Method(function)) => self.parameter_stands_as_a_value(search, function, (call, argument)),
            Some(Callee::Bound { item }) => {
                let mut candidates = self.implementations_named(item);
                candidates.push(item);
                candidates.into_iter().any(|function| self.parameter_stands_as_a_value(search, function, (call, argument)))
            }
            // the argument of a core form or of a placement is read at elaboration
            Some(Callee::Core(_) | Callee::Module(_)) => false,
            // a row of Appendix H runs a closure written in it where the row stands (`iterators.rs`)
            None => !matches!((&self.state.design.expression_node(call).kind, &self.state.design.expression_node(argument).kind), (BodyExpressionKind::MethodCall { .. }, BodyExpressionKind::Closure { .. })),
        }
    }

    /// Whether the parameter of `function` that takes `argument` in the call `call` is a value of the run somewhere.
    fn parameter_stands_as_a_value(&self, search: &mut StandingFunctions, function: DeclarationId, (call, argument): (BodyExpressionId, BodyExpressionId)) -> bool {
        let design = self.state.design;
        let written: Vec<BodyExpressionId> = match &design.expression_node(call).kind {
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => std::iter::once(*receiver).chain(arguments.iter().map(|given| given.value)).collect(),
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|given| given.value).collect(),
            _ => Vec::new(),
        };
        let bound = self.state.types.binding(call).and_then(|slots| slots.iter().position(|slot| *slot == Some(argument)));
        let Some(position) = bound.or_else(|| written.iter().position(|given| *given == argument)) else { return true };
        let parameter = design.declaration_data(function).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).nth(position);
        parameter.is_none_or(|parameter| self.name_stands_as_a_value(search, parameter))
    }
}
