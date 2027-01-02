//! What the capabilities of a nature give, read from the resolved tree (part II §4, §6, §14.1). A probe is a call of
//! `potential`, of `flow`, or of a function whose body is one such call over its own parameters (`v`, `i`, a model's
//! `volts`); a trait whose supertraits reach `Nature` makes the parameter it bounds a nature (`N: Continuous`); the value
//! the carriers of a discrete nature hold is the `V` of its `impl Discrete<V>`, and the quantities of a continuous
//! nature are the types `Q` of its impls of `Potential<Q>` and `Flow<Q>`.

use std::collections::BTreeMap;

use super::Design;
use super::body::{BodyExpressionKind, BodyPatternKind, BodyStatementKind, BodyTypeKind, ProbeRole};
use super::declaration::{DeclarationKind, DeclaredFieldsForm, FnParamData, GenerationData, GenericParamData};
use super::ids::{BodyExpressionId, BodyTypeId, DeclarationId, PathId, PatternId};
use super::language_items::LanguageItem;
use super::resolution::PomResolution;
use super::{GenericArgumentNode, GenericArgumentsNode};

/// The type the carriers of a discrete nature hold: the type written in its `impl Discrete<V>`, and
/// the generic parameter of the nature that type stands for, when it stands for one (`Bit<T>` holds its `T`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DiscreteValue {
    /// The type as written.
    pub written: BodyTypeId,
    /// The generic parameter of the nature the written type names, `None` when it names a type of its own.
    pub parameter: Option<DeclarationId>,
}

/// What a quantity of a continuous nature is, for the connection of two natures (§4): the type `Q` its impl names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QuantityIdentity {
    /// The declaration of the type `Q` of an `impl Potential<Q>` or `impl Flow<Q>`.
    Declared(DeclarationId),
    /// A type `Q` that names no declaration (a builtin type), by its spelling.
    Spelled(String),
}

impl QuantityIdentity {
    /// Whether two quantities are one: the same declared type, or two types that name no declaration spelt alike.
    pub(crate) fn same(&self, other: &QuantityIdentity) -> bool {
        match (self, other) {
            (QuantityIdentity::Declared(left), QuantityIdentity::Declared(right)) => left == right,
            (QuantityIdentity::Spelled(left), QuantityIdentity::Spelled(right)) => left == right,
            _ => false,
        }
    }
}

impl Design {
    /// The quantity a call of what `resolution` names reads (§14.1): `potential` and `flow`, and a probe function, whose
    /// body is one call of a probe over its own parameters in order (`fn v<N: Potential<Voltage>>(a: N, b: Option<N>) -> f64
    /// { potential(a, b) }`). `None` for any other name.
    pub fn probe_role(&self, resolution: PomResolution) -> Option<ProbeRole> {
        let mut seen = Vec::new();
        let mut at = resolution;
        loop {
            if let Some(role) = self.language_items().probe_role(at) {
                return Some(role);
            }
            let PomResolution::Declaration(function) = at else { return None };
            if seen.contains(&function) {
                return None;
            }
            seen.push(function);
            at = self.passed_on_probe(function)?;
        }
    }

    /// The slots of the parameters of `function`, a function over a carrier (§14 rule 3a), that name its branch: the first, and
    /// the second node, whose type is an option of the type of the first, as `potential` declares them.
    pub fn carrier_parameters(&self, function: DeclarationId) -> Vec<usize> {
        let types = self.parameter_types(function);
        let Some(first) = types.first().map(|written| self.type_resolution(*written)) else { return Vec::new() };
        types.iter().enumerate().filter(|(slot, written)| *slot == 0 || self.optional_type(**written).is_some_and(|held| self.type_resolution(held) == first)).map(|(slot, _)| slot).collect()
    }

    /// The written type of each named parameter of `function`, in order.
    fn parameter_types(&self, function: DeclarationId) -> Vec<BodyTypeId> {
        let written = |child: &DeclarationId| match &self.declaration_data(*child).kind {
            DeclarationKind::FnParam(FnParamData::Named { value_type }) => Some(*value_type),
            _ => None,
        };
        self.declaration_data(function).children.iter().filter_map(written).collect()
    }

    /// The type `T` of a written `T?` or `Option<T>`; `None` for any other type.
    fn optional_type(&self, written: BodyTypeId) -> Option<BodyTypeId> {
        match &self.type_node(written).kind {
            BodyTypeKind::Optional(held) => Some(*held),
            BodyTypeKind::Path(path) if self.language_items().names(self.path_resolution(*path), LanguageItem::Option) => self.first_type_argument(*path),
            _ => None,
        }
    }

    /// The slot of the parameter of `function` named `name`.
    fn parameter_slot(&self, function: DeclarationId, name: &str) -> Option<usize> {
        let mut parameters = self.declaration_data(function).children.iter().filter(|child| matches!(self.declaration_data(**child).kind, DeclarationKind::FnParam(_)));
        parameters.position(|parameter| self.declaration_data(*parameter).name.as_ref().is_some_and(|declared| declared.text == name))
    }

    /// The function over a carrier the call `expression` calls by the name of its declaration (§14 rule 3a),
    /// `None` for any other expression.
    pub fn called_carrier_function(&self, expression: BodyExpressionId) -> Option<LanguageItem> {
        let BodyExpressionKind::Call { callee, .. } = &self.expression_node(expression).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.expression_node(*callee).kind else { return None };
        self.language_items().resolved(self.path_resolution(*path)).filter(|item| item.reads_a_carrier())
    }

    /// The arguments of the call `expression` of a function over a carrier that name its branch, as written: the first one, and the one
    /// that binds the second node. Empty for any other expression.
    pub fn carrier_arguments(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let Some(function) = self.called_carrier_function(expression).and_then(|item| self.language_items().declaration(item)) else { return Vec::new() };
        let BodyExpressionKind::Call { arguments, .. } = &self.expression_node(expression).kind else { return Vec::new() };
        let carriers = self.carrier_parameters(function);
        let names_carrier = |(at, argument): &(usize, &crate::pom::BodyArgument)| match &argument.name {
            Some(name) => self.parameter_slot(function, &name.text).is_some_and(|slot| carriers.contains(&slot)),
            None => carriers.contains(at),
        };
        arguments.iter().enumerate().filter(names_carrier).map(|(_, argument)| argument.value).collect()
    }

    /// Whether a call of what `resolution` names is a probe: `potential`, `flow` or a probe function.
    pub fn names_probe(&self, resolution: PomResolution) -> bool {
        self.probe_role(resolution).is_some()
    }

    /// Whether the call `expression` is a probe: its callee is a path, written with any number of segments, that names a
    /// probe function of `std` or a function that forwards to one (`potential`, `flow`, `v`, `i`). A probe is a call of
    /// the function its path resolves to; it has no class of its own.
    pub fn call_is_probe(&self, expression: BodyExpressionId) -> bool {
        let BodyExpressionKind::Call { callee, .. } = &self.expression_node(expression).kind else { return false };
        let BodyExpressionKind::Path(path) = &self.expression_node(*callee).kind else { return false };
        self.path_node(*path).segments.last().is_some_and(|segment| self.names_probe(segment.resolution))
    }

    /// Whether `resolution` names a probe function written in MSL, not `potential` or `flow` themselves.
    pub fn names_written_probe(&self, resolution: PomResolution) -> bool {
        self.names_probe(resolution) && self.language_items().probe_role(resolution).is_none()
    }

    /// What the callee of the one call the body of `function` is names, when `function` forwards its parameters to it:
    /// one or two parameters, the call's arguments those parameters in order.
    fn passed_on_probe(&self, function: DeclarationId) -> Option<PomResolution> {
        let DeclarationKind::Fn(data) = &self.declaration_data(function).kind else { return None };
        let [statement] = data.body.as_ref()?.statements.as_slice() else { return None };
        let BodyStatementKind::Expression { expression, semi: false } = &self.statement_node(*statement).kind else { return None };
        let BodyExpressionKind::Call { callee, arguments, params: None, .. } = &self.expression_node(*expression).kind else { return None };
        let parameters = self.named_parameters(function)?;
        if arguments.iter().any(|argument| argument.name.is_some() || argument.forward) {
            return None;
        }
        let forwards = match (parameters.as_slice(), arguments.as_slice()) {
            ([first], [a]) => self.names_declaration(a.value, *first),
            ([first, second], [a, b]) => self.names_declaration(a.value, *first) && self.names_declaration(b.value, *second),
            _ => false,
        };
        let BodyExpressionKind::Path(path) = &self.expression_node(*callee).kind else { return None };
        forwards.then(|| self.path_resolution(*path))
    }

    /// The named parameters of `function` in order; `None` when it has `self` or a variadic one.
    fn named_parameters(&self, function: DeclarationId) -> Option<Vec<DeclarationId>> {
        let mut found = Vec::new();
        for child in &self.declaration_data(function).children {
            match &self.declaration_data(*child).kind {
                DeclarationKind::FnParam(FnParamData::Named { .. }) => found.push(*child),
                DeclarationKind::FnParam(_) => return None,
                _ => {}
            }
        }
        Some(found)
    }

    /// How many references a reference is followed through (`let s = r;`, a function that returns its argument): what a chain longer
    /// than this names is not known, for the reverse tables, the checker and the elaborator alike.
    pub(crate) const DEEPEST_REFERENCE: usize = 32;

    /// The generation `for`s around the declaration `declaration` in its module, outermost first.
    pub(crate) fn generation_loops(&self, declaration: DeclarationId) -> Vec<DeclarationId> {
        let mut loops = Vec::new();
        let mut at = self.declaration_data(declaration).parent;
        while let Some(current) = at {
            let data = self.declaration_data(current);
            match data.kind {
                DeclarationKind::Generation(GenerationData::For { .. }) => loops.push(current),
                DeclarationKind::Module(_) => break,
                _ => {}
            }
            at = data.parent;
        }
        loops.reverse();
        loops
    }

    /// Whether `function` is declared in a trait.
    pub(crate) fn is_trait_function(&self, function: DeclarationId) -> bool {
        self.declaration_data(function).parent.is_some_and(|parent| matches!(self.declaration_data(parent).kind, DeclarationKind::Trait(_)))
    }

    /// Whether `module` declares a result (`-> T`): the value an instance of it feeds back (§8.3.5). A placement of it is then an
    /// operator, its code lowered in the body that places it (Appendix C.1.1); every other module has a body of its own.
    pub(crate) fn declares_result(&self, module: DeclarationId) -> bool {
        matches!(&self.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_some())
    }

    /// Whether `pattern` is the rest of an array pattern: `..` or `name @ ..`.
    pub(crate) fn is_rest_pattern(&self, pattern: PatternId) -> bool {
        match self.pattern_node(pattern).kind {
            BodyPatternKind::Rest => true,
            BodyPatternKind::Identifier { sub: Some(sub), .. } => matches!(self.pattern_node(sub).kind, BodyPatternKind::Rest),
            _ => false,
        }
    }

    /// Whether `pattern` reads no more of an enum value than which variant it holds (§8.1.2): `_`, a variant with nothing of
    /// its fields bound or tested, or an or-pattern of these.
    pub(crate) fn reads_the_variant_alone(&self, pattern: PatternId) -> bool {
        let is_variant = |resolution: PomResolution| matches!(resolution, PomResolution::Declaration(declaration) if matches!(self.declaration_data(declaration).kind, DeclarationKind::Variant(_)));
        let ignored = |part: PatternId| matches!(self.pattern_node(part).kind, BodyPatternKind::Wild | BodyPatternKind::Rest);
        match &self.pattern_node(pattern).kind {
            BodyPatternKind::Wild => true,
            BodyPatternKind::Path(path) => is_variant(self.path_resolution(*path)),
            BodyPatternKind::Identifier { sub: None, resolution, .. } => is_variant(*resolution),
            BodyPatternKind::TupleStruct { path, patterns } => is_variant(self.path_resolution(*path)) && patterns.iter().all(|part| ignored(*part)),
            BodyPatternKind::Struct { path, fields, .. } => is_variant(self.path_resolution(*path)) && fields.iter().all(|field| field.binding.is_none() && field.pattern.is_some_and(ignored)),
            BodyPatternKind::Or(alternatives) => alternatives.iter().all(|alternative| self.reads_the_variant_alone(*alternative)),
            _ => false,
        }
    }

    /// Whether some variant of the enum `declaration` has fields, so that which variant a value holds is less than the value.
    pub(crate) fn enum_carries_a_payload(&self, declaration: DeclarationId) -> bool {
        self.declaration_data(declaration).children.iter().any(|child| matches!(&self.declaration_data(*child).kind, DeclarationKind::Variant(variant) if variant.form != DeclaredFieldsForm::Unit))
    }

    /// Whether `expr` is a path that names the declaration `wanted`.
    fn names_declaration(&self, expr: BodyExpressionId, wanted: DeclarationId) -> bool {
        matches!(&self.expression_node(expr).kind, BodyExpressionKind::Path(path) if self.path_resolution(*path) == PomResolution::Declaration(wanted))
    }

    /// The expression that carries the value of `expr` when `expr` only passes it on: through parentheses and through a block
    /// whose one statement is its value (`(m)`, `{ m }`). What an expression is read as, not how it is written.
    pub fn same_value(&self, expr: BodyExpressionId) -> BodyExpressionId {
        let mut at = expr;
        loop {
            match &self.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Block(block) => match block.statements.as_slice() {
                    [only] => match &self.statement_node(*only).kind {
                        BodyStatementKind::Expression { expression, semi: false } => at = *expression,
                        _ => return at,
                    },
                    _ => return at,
                },
                _ => return at,
            }
        }
    }

    /// Whether `expr` is the value `Option::None`: a `max` left out.
    pub fn names_none(&self, expr: BodyExpressionId) -> bool {
        let value = self.same_value(expr);
        matches!(&self.expression_node(value).kind, BodyExpressionKind::Path(path) if self.language_items().names(self.path_resolution(*path), LanguageItem::OptionNone))
    }

    /// Whether `resolution` names the constructor of the present value of the optional enum (`Some`).
    pub fn names_some_constructor(&self, resolution: PomResolution) -> bool {
        self.language_items().names(resolution, LanguageItem::OptionSome)
    }

    /// What `expr` gives `Some`, when it is the present value of an optional written in place (`Some(a)`).
    pub fn given_to_some(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Call { callee, arguments, .. } = &self.expression_node(self.same_value(expr)).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.expression_node(*callee).kind else { return None };
        let [argument] = arguments.as_slice() else { return None };
        self.names_some_constructor(self.path_resolution(*path)).then_some(argument.value)
    }

    /// The value input of the enclosing module that `expr` forwards: a port of a value type that `expr` is, once what only
    /// passes a value on is looked through. A param, a `let` or a `const` is no value input.
    pub fn input_it_forwards(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let value = self.same_value(expr);
        let BodyExpressionKind::Path(path) = &self.expression_node(value).kind else { return None };
        let PomResolution::Declaration(declaration) = self.path_resolution(*path) else { return None };
        let DeclarationKind::Port(port) = &self.declaration_data(declaration).kind else { return None };
        (self.nature_of(port.value_type).is_none() && !self.is_bundle_owner(declaration)).then_some(declaration)
    }

    /// The value inputs of the enclosing module read anywhere in `expr` (itself included), each once: what a caller's
    /// argument stands for there (the argument map of the placements).
    pub fn inputs_read_in(&self, expr: BodyExpressionId) -> std::collections::BTreeSet<DeclarationId> {
        let mut below = Vec::new();
        crate::pom::BodyWalk::new(self).descendants_depth_first(expr, &mut below);
        below.into_iter().filter_map(|at| self.input_it_forwards(at)).collect()
    }

    /// The names the pattern `pattern` binds.
    pub fn pattern_bindings(&self, pattern: PatternId) -> Vec<DeclarationId> {
        let mut bound = Vec::new();
        let mut open = vec![pattern];
        while let Some(at) = open.pop() {
            match &self.pattern_node(at).kind {
                BodyPatternKind::Identifier { sub, binding, .. } => {
                    bound.push(*binding);
                    open.extend(sub);
                }
                BodyPatternKind::Tuple(items) | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) | BodyPatternKind::TupleStruct { patterns: items, .. } => open.extend(items),
                BodyPatternKind::Struct { fields, .. } => {
                    bound.extend(fields.iter().filter_map(|field| field.binding));
                    open.extend(fields.iter().filter_map(|field| field.pattern));
                }
                BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
            }
        }
        bound
    }

    /// The names the pattern `pattern` binds, each with the declaration a read of it resolves to. The alternatives of an
    /// or-pattern bind the same names (§1.6.8), each with a declaration of its own: a read resolves to that of the last one.
    pub fn names_read_from(&self, pattern: PatternId) -> BTreeMap<String, DeclarationId> {
        let mut read = BTreeMap::new();
        let mut open = vec![pattern];
        // the last pattern pushed is the first taken, so the first declaration found of a name is the last one written
        while let Some(at) = open.pop() {
            match &self.pattern_node(at).kind {
                BodyPatternKind::Identifier { name, sub, binding, resolution } => {
                    open.extend(sub);
                    if matches!(resolution, PomResolution::Unresolved) {
                        read.entry(name.text.clone()).or_insert(*binding);
                    }
                }
                BodyPatternKind::Tuple(items) | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) | BodyPatternKind::TupleStruct { patterns: items, .. } => open.extend(items),
                BodyPatternKind::Struct { fields, .. } => {
                    for field in fields {
                        if let Some(binding) = field.binding {
                            read.entry(field.name.text.clone()).or_insert(binding);
                        }
                        open.extend(field.pattern);
                    }
                }
                BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => {}
            }
        }
        read
    }

    /// The names the pattern `pattern` defines, in source order, each with the declaration a read of it resolves to: a name that is
    /// the path of a constant, a unit variant or a unit struct defines none (§1 rule 14), and one the alternatives of an or-pattern
    /// all bind is one name (§1.6.8), that of the last alternative. A name bound twice where no alternative stands between
    /// (§1.6.10), or by some alternatives alone, stays as often as it is written there.
    pub fn names_defined_by(&self, pattern: PatternId) -> Vec<(String, DeclarationId)> {
        match &self.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { name, sub, binding, resolution: PomResolution::Unresolved } => {
                let inside = sub.iter().flat_map(|sub| self.names_defined_by(*sub));
                std::iter::once((name.text.clone(), *binding)).chain(inside).collect()
            }
            BodyPatternKind::Tuple(items) | BodyPatternKind::Array(items) | BodyPatternKind::TupleStruct { patterns: items, .. } => items.iter().flat_map(|item| self.names_defined_by(*item)).collect(),
            BodyPatternKind::Struct { fields, .. } => fields
                .iter()
                .flat_map(|field| {
                    let own = field.binding.map(|binding| (field.name.text.clone(), binding));
                    own.into_iter().chain(field.pattern.iter().flat_map(|inner| self.names_defined_by(*inner)))
                })
                .collect(),
            BodyPatternKind::Or(alternatives) => self.names_of_alternatives(alternatives),
            BodyPatternKind::Identifier { .. } | BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Range { .. } => Vec::new(),
        }
    }

    /// The names the or-pattern of `alternatives` defines: those of the last one, then each an earlier one binds that no later one
    /// does, or binds more often.
    fn names_of_alternatives(&self, alternatives: &[PatternId]) -> Vec<(String, DeclarationId)> {
        let mut defined: Vec<(String, DeclarationId)> = Vec::new();
        for alternative in alternatives.iter().rev() {
            let bound = self.names_defined_by(*alternative);
            let times = |names: &[(String, DeclarationId)], name: &str| names.iter().filter(|(other, _)| other == name).count();
            let more: Vec<(String, DeclarationId)> = bound.iter().enumerate().filter(|(at, (name, _))| times(&bound[..*at], name) >= times(&defined, name)).map(|(_, entry)| entry.clone()).collect();
            defined.extend(more);
        }
        defined
    }

    /// Whether the bound `path` names a trait that is `Nature` or reaches it through its supertraits, however far
    /// (`Continuous: Nature`, `Flow<Q>: Continuous`): the parameter it bounds stands for a nature (§3.7.3, §4).
    pub fn bound_gives_nature(&self, path: PathId) -> bool {
        let mut pending = vec![self.path_resolution(path)];
        let mut seen = Vec::new();
        while let Some(resolution) = pending.pop() {
            match resolution {
                resolution if self.language_items().names(resolution, LanguageItem::NatureBound) => return true,
                PomResolution::Declaration(declaration) if !seen.contains(&declaration) => {
                    seen.push(declaration);
                    if let DeclarationKind::Trait(data) = &self.declaration_data(declaration).kind {
                        pending.extend(data.supertraits.iter().map(|supertrait| self.path_resolution(*supertrait)));
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// The type the carriers of the discrete nature `nature` hold, once resolution has finished.
    pub(crate) fn discrete_value(&self, nature: DeclarationId) -> Option<DiscreteValue> {
        self.discrete_value_of_impls(nature, &self.impls_of(nature))
    }

    /// [`Design::discrete_value`] while resolution still writes the self types: the impls found by a scan.
    pub(crate) fn discrete_value_while_resolving(&self, nature: DeclarationId) -> Option<DiscreteValue> {
        self.discrete_value_of_impls(nature, &self.impls_while_resolving(nature))
    }

    /// The type the carriers of `nature` hold: the `V` of its `impl Discrete<V>` among `impls`.
    fn discrete_value_of_impls(&self, nature: DeclarationId, impls: &[DeclarationId]) -> Option<DiscreteValue> {
        if !matches!(self.declaration_data(nature).kind, DeclarationKind::Nature(_)) {
            return None;
        }
        let (implementation, trait_path) = self.capability_impl(impls, LanguageItem::DiscreteCapability)?;
        let written = self.first_type_argument(trait_path)?;
        let parameter = match self.type_resolution(written) {
            PomResolution::Declaration(parameter) if self.is_generic_parameter_of(parameter, implementation) => self.nature_parameter_written_as(implementation, nature, parameter),
            _ => None,
        };
        Some(DiscreteValue { written, parameter })
    }

    /// The quantity of `role` of the continuous nature `nature`, for a connection (§4): the type `Q` of its impl of
    /// `Potential<Q>` or `Flow<Q>`.
    pub(crate) fn quantity_identity(&self, nature: DeclarationId, role: ProbeRole) -> Option<QuantityIdentity> {
        if !matches!(self.declaration_data(nature).kind, DeclarationKind::Nature(_)) {
            return None;
        }
        let capability = if role == ProbeRole::Potential { LanguageItem::PotentialCapability } else { LanguageItem::FlowCapability };
        let (_, trait_path) = self.capability_impl(&self.impls_of(nature), capability)?;
        let quantity = self.first_type_argument(trait_path)?;
        Some(match self.type_resolution(quantity) {
            PomResolution::Declaration(declaration) => QuantityIdentity::Declared(declaration),
            _ => QuantityIdentity::Spelled(self.type_spelling(quantity)),
        })
    }

    /// The last name of the path the type `ty` is written as, or nothing for another form.
    fn type_spelling(&self, ty: BodyTypeId) -> String {
        match &self.type_node(ty).kind {
            BodyTypeKind::Path(path) => self.path_node(*path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone()),
            _ => String::new(),
        }
    }

    /// The probe function that reads the quantity `quantity` through the capability `capability` (`v` for `Potential<Voltage>`):
    /// a function whose first parameter is of a type parameter bounded by `capability<quantity>`. Of several, the one declared
    /// beside the quantity, else the first declared. It names the quantity's access in the IR.
    pub fn probe_function_of(&self, capability: LanguageItem, quantity: DeclarationId) -> Option<DeclarationId> {
        let readers: Vec<DeclarationId> = (0..self.declaration_count())
            .map(|index| DeclarationId(index as u32))
            .filter(|function| matches!(self.declaration_data(*function).kind, DeclarationKind::Fn(_)) && self.reads_through(*function, capability, quantity))
            .collect();
        let beside = self.declaration_data(quantity).parent;
        readers.iter().copied().find(|function| self.declaration_data(*function).parent == beside).or_else(|| readers.first().copied())
    }

    /// Whether `function` is a probe function whose first parameter's type parameter is bounded by `capability<quantity>`.
    fn reads_through(&self, function: DeclarationId, capability: LanguageItem, quantity: DeclarationId) -> bool {
        if !self.names_written_probe(PomResolution::Declaration(function)) {
            return false;
        }
        let Some(parameters) = self.named_parameters(function) else { return false };
        let Some(ty) = parameters.first().and_then(|first| self.declared_type(*first)) else { return false };
        let PomResolution::Declaration(parameter) = self.type_resolution(ty) else { return false };
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &self.declaration_data(parameter).kind else { return false };
        bounds.iter().any(|bound| {
            self.language_items().names(self.path_resolution(*bound), capability)
                && self.first_type_argument(*bound).is_some_and(|argument| self.type_resolution(argument) == PomResolution::Declaration(quantity))
        })
    }

    /// The first of `impls` that implements the capability `item`, with the path of the trait it writes.
    fn capability_impl(&self, impls: &[DeclarationId], item: LanguageItem) -> Option<(DeclarationId, PathId)> {
        impls.iter().find_map(|candidate| {
            let DeclarationKind::Impl(data) = &self.declaration_data(*candidate).kind else { return None };
            let path = data.trait_?;
            self.language_items().names(self.path_resolution(path), item).then_some((*candidate, path))
        })
    }

    /// The first type argument written on the last segment of `path` (`Q` of `Potential<Q>`).
    fn first_type_argument(&self, path: PathId) -> Option<BodyTypeId> {
        match &self.path_node(path).segments.last()?.arguments {
            Some(GenericArgumentsNode::Angle { arguments, .. }) => arguments.iter().find_map(|argument| if let GenericArgumentNode::Type(ty) = argument { Some(*ty) } else { None }),
            _ => None,
        }
    }

    /// Whether `parameter` is a generic type parameter declared by `owner`.
    fn is_generic_parameter_of(&self, parameter: DeclarationId, owner: DeclarationId) -> bool {
        matches!(self.declaration_data(parameter).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. })) && self.declaration_data(parameter).parent == Some(owner)
    }

    /// The generic parameter of `nature` that the parameter `parameter` of `implementation` is written in place of in the
    /// impl's self type (`impl<T: Repr> Discrete<T> for Bit<T>`: the `T` of `Bit`).
    fn nature_parameter_written_as(&self, implementation: DeclarationId, nature: DeclarationId, parameter: DeclarationId) -> Option<DeclarationId> {
        let DeclarationKind::Impl(data) = &self.declaration_data(implementation).kind else { return None };
        let BodyTypeKind::Path(path) = &self.type_node(data.self_value_type).kind else { return None };
        let Some(GenericArgumentsNode::Angle { arguments, .. }) = &self.path_node(*path).segments.last()?.arguments else { return None };
        let position = arguments.iter().position(|argument| matches!(argument, GenericArgumentNode::Type(ty) if self.type_resolution(*ty) == PomResolution::Declaration(parameter)))?;
        self.declaration_data(nature).children.iter().copied().filter(|child| matches!(self.declaration_data(*child).kind, DeclarationKind::GenericParam(_))).nth(position)
    }
}
