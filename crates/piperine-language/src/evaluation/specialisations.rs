//! The specialisation of a function by the leaves of its arguments (P3.3, third class): a function with an elaboration-value
//! type in its signature is one IR function for each tuple of its type arguments, its const arguments and the leaf sets of its
//! elaboration-value arguments. The selector, the environment of the leaf and the `Repr` arguments are run-time arguments of the
//! memoised specialisation.
//!
//! [`CarriedParameters`] are the parameters a leaf set is carried into: those of a generic free function bound by `Fn(A) -> R`
//! whose body only calls them or passes them on to another such parameter. [`LeafArguments`] are the leaf sets one call gives
//! them, which key the specialisation beside the type and const arguments.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, Design, PomResolution};
use crate::types::{Callee, CheckedType, GenericBound, GenericSignature, Types};

/// The leaf sets a call gives the carried parameters of its callee: for each, the group of leaves of the argument. Empty for a
/// call whose arguments are no value chosen at run time, which is the specialisation by type and const arguments alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct LeafArguments {
    /// The parameter and the group of the leaves it takes, in parameter order.
    groups: Vec<(DeclarationId, usize)>,
}

impl LeafArguments {
    /// The arguments that give each parameter of `groups` its group of leaves.
    pub fn new(groups: Vec<(DeclarationId, usize)>) -> LeafArguments {
        LeafArguments { groups }
    }

    /// Whether no parameter takes a leaf set.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The group each parameter takes, by parameter.
    pub fn substitution(&self) -> BTreeMap<DeclarationId, usize> {
        self.groups.iter().copied().collect()
    }
}

/// The parameters of a design that a leaf set is carried into.
#[derive(Debug, Clone, Default)]
pub struct CarriedParameters {
    /// The parameters.
    parameters: BTreeSet<DeclarationId>,
    /// The expressions that read one of them.
    reads: BTreeSet<BodyExpressionId>,
}

impl CarriedParameters {
    /// The carried parameters of `design` checked as `types`: the greatest set of candidates each of whose reads calls the
    /// parameter or passes it to a parameter of the set.
    pub fn of(design: &Design, types: &Types<'_>) -> CarriedParameters {
        let candidates = CarriedCandidates { design, types };
        let mut reads: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = (0..design.declaration_count() as u32).map(DeclarationId).filter(|function| candidates.is_specialised(*function)).flat_map(|function| candidates.callable_parameters(function)).map(|parameter| (parameter, Vec::new())).collect();
        for expression in (0..design.expression_count() as u32).map(BodyExpressionId) {
            if let Some(found) = candidates.read(expression).and_then(|read| reads.get_mut(&read)) {
                found.push(expression);
            }
        }
        let mut carried = CarriedParameters { parameters: reads.keys().copied().collect(), reads: BTreeSet::new() };
        loop {
            let dropped: Vec<DeclarationId> = carried.parameters.iter().copied().filter(|parameter| !reads[parameter].iter().all(|read| carried.passes_on(design, types, *read))).collect();
            if dropped.is_empty() {
                break;
            }
            dropped.iter().for_each(|parameter| {
                carried.parameters.remove(parameter);
            });
        }
        carried.reads = carried.parameters.iter().flat_map(|parameter| reads[parameter].iter().copied()).collect();
        carried
    }

    /// Whether `parameter` is carried.
    pub fn contains(&self, parameter: DeclarationId) -> bool {
        self.parameters.contains(&parameter)
    }

    /// Whether `expression` reads a carried parameter.
    pub fn is_read(&self, expression: BodyExpressionId) -> bool {
        self.reads.contains(&expression)
    }

    /// Whether `argument` stands, in the call `call`, at a carried parameter of the function called.
    pub fn takes(&self, design: &Design, types: &Types<'_>, call: BodyExpressionId, argument: BodyExpressionId) -> bool {
        let Some(Callee::Function(function)) = types.callee(call) else { return false };
        let Some(position) = types.binding(call).and_then(|slots| slots.iter().position(|slot| *slot == Some(argument))) else { return false };
        let parameter = design.declaration_data(function).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).nth(position);
        parameter.is_some_and(|parameter| self.contains(parameter))
    }

    /// Whether the read `read` calls what it reads or passes it to a carried parameter.
    fn passes_on(&self, design: &Design, types: &Types<'_>, read: BodyExpressionId) -> bool {
        if design.enclosing_statement(read).is_some() {
            return false;
        }
        let Some(parent) = design.parent_expression(read) else { return false };
        match &design.expression_node(parent).kind {
            BodyExpressionKind::Call { callee, .. } if *callee == read => true,
            BodyExpressionKind::Call { .. } => self.takes(design, types, parent, read),
            BodyExpressionKind::Parenthesized(_) => self.passes_on(design, types, parent),
            _ => false,
        }
    }
}

/// Which parameters can be carried at all, before their reads are looked at.
struct CarriedCandidates<'a, 'd> {
    /// The design.
    design: &'a Design,
    /// Its types.
    types: &'a Types<'d>,
}

impl CarriedCandidates<'_, '_> {
    /// Whether `function` is lowered as a specialisation of its own: a generic free function with a body that is called, never
    /// inlined where it stands (it emits nothing, takes no text, node, handle or bundle and no named variadic) and gives no `Option`,
    /// whose two halves are functions of their own.
    fn is_specialised(&self, function: DeclarationId) -> bool {
        let data = self.design.declaration_data(function);
        let DeclarationKind::Fn(signature) = &data.kind else { return false };
        let in_impl = data.parent.is_some_and(|owner| matches!(self.design.declaration_data(owner).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)));
        let optional = signature.return_type.and_then(|ret| self.types.written(ret)).is_some_and(|ty| ty.is_optional(self.design));
        let inlined = self.types.emits(function).is_some() || self.design.named_variadic(function).is_some() || self.parameters(function).any(|parameter| matches!(self.types.local(parameter), Some(CheckedType::Str | CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode | CheckedType::Module(_))) || matches!(self.types.local(parameter), Some(CheckedType::Struct(nominal)) if self.design.is_bundle_struct(nominal.declaration)));
        signature.body.is_some() && signature.abi.is_none() && data.generics_span.is_some() && !in_impl && !optional && !inlined
    }

    /// The parameters of `function`, in order.
    fn parameters(&self, function: DeclarationId) -> impl Iterator<Item = DeclarationId> + '_ {
        self.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)))
    }

    /// The parameters of `function` typed by a type parameter bound by `Fn(A) -> R` (§3.8.6), never assigned.
    fn callable_parameters(&self, function: DeclarationId) -> Vec<DeclarationId> {
        let signature = GenericSignature::of(self.design, function);
        let callable = |parameter: &DeclarationId| match self.types.local(*parameter) {
            Some(CheckedType::Param(generic)) => signature.parameters().iter().any(|declared| declared.declaration == *generic && declared.bounds.iter().any(|bound| matches!(bound, GenericBound::Callable { .. }))),
            _ => false,
        };
        self.parameters(function).filter(|parameter| callable(parameter) && !self.types.is_assigned(*parameter)).collect()
    }

    /// The declaration `expression` reads, when it is a path that names one.
    fn read(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expression).kind else { return None };
        match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(declaration)) => Some(declaration),
            _ => None,
        }
    }
}
