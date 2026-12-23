//! Which closures of a design are lowered as an enum over their leaves (P2.2): the groups of closure literals, and of the
//! function items that meet them, that meet in one local of a function, chosen at run time (an `if`, a `match`, an assignment) and called there.
//!
//! A group is the leaves that flow into one another's names and expressions ([`LeafSets`]). It is lowered as an enum when
//! every place it reaches is one the enum stands in: a local `let` of a function or of a behaviour body, a branch, a block's
//! value, a parenthesis, the right side of an assignment to one of its locals, the callee of a call, an argument given to a
//! carried parameter ([`CarriedParameters`]), which is specialised for the group, a part of a tuple, itself perhaps a part of
//! a tuple, bound by a `let` or given whole to a parameter of a plain function with one function part, or the result of a
//! function that is only called. A leaf may capture a local of its own group:
//! its environment then holds a value of its own enum, held indirectly (R-4). A group that flows anywhere else keeps the
//! closure lowering.

use std::collections::{BTreeMap, BTreeSet};

use super::{CarriedParameters, ElaborationTypes, LeafKind, LeafSet, LeafSets};
use crate::pom::{BehaviorKind, BlockNode, BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, Design, LanguageItem, PomResolution};
use crate::types::{Callee, CheckedType, Types};

/// The groups of a design and where they stand.
#[derive(Debug, Clone, Default)]
pub struct LeafGroups {
    /// The leaves of each group, by index.
    members: Vec<LeafSet>,
    /// The group of each expression that holds one.
    expressions: BTreeMap<BodyExpressionId, usize>,
    /// The group of each local that holds one.
    bindings: BTreeMap<DeclarationId, usize>,
    /// The part and the group of each tuple parameter that holds one.
    parts: BTreeMap<DeclarationId, (usize, usize)>,
}

impl LeafGroups {
    /// The groups of `design` that are lowered as enums.
    pub fn of(design: &Design, types: &Types<'_>) -> LeafGroups {
        let sets = LeafSets::of_functions(design, types);
        let carried = CarriedParameters::of(design, types);
        let mut found = LeafGroups::default();
        for group in LeafGroups::components(design, types, &sets, &carried) {
            let qualification = LeafQualification { design, types, sets: &sets, carried: &carried, group: &group };
            if qualification.holds() {
                found.add(design, types, &sets, &carried, group);
            }
        }
        found
    }

    /// Whether `ty` is the type of a function value: what the enum of a group stands for. An aggregate that holds one has a
    /// type of its own, built from its parts.
    fn is_function(ty: Option<&CheckedType>) -> bool {
        matches!(ty, Some(CheckedType::Fn(..)))
    }

    /// The part of the tuple parameter `binding` that is a function, when `binding` is one a group can be given whole to:
    /// a parameter of a written function with a body and no generic parameter, typed as a tuple with one function part.
    fn tuple_part(design: &Design, types: &Types<'_>, binding: DeclarationId) -> Option<usize> {
        let data = design.declaration_data(binding);
        let DeclarationKind::FnParam(_) = data.kind else { return None };
        let owner = design.declaration_data(data.parent?);
        let DeclarationKind::Fn(signature) = &owner.kind else { return None };
        let ty = types.local(binding)?;
        let CheckedType::Tuple(parts) = ty else { return None };
        if signature.body.is_none() || signature.abi.is_some() || owner.generics_span.is_some() || ty.has_param() {
            return None;
        }
        let mut functions = parts.iter().enumerate().filter(|(_, part)| LeafGroups::is_function(Some(part)));
        match (functions.next(), functions.next()) {
            (Some((part, _)), None) => Some(part),
            _ => None,
        }
    }

    /// The leaves of `sets` joined wherever one set holds two of them: each component is one group. A carried parameter takes
    /// the group of each call apart, so its set, the union over its calls, joins nothing.
    fn components(design: &Design, types: &Types<'_>, sets: &LeafSets, carried: &CarriedParameters) -> Vec<LeafSet> {
        let mut components: Vec<LeafSet> = Vec::new();
        let expressions = sets.expressions().filter(|(expression, _)| !carried.is_read(*expression) && LeafGroups::is_function(types.value_type(*expression))).map(|(_, set)| set);
        // a tuple parameter joins what its calls give its function part
        let all = expressions.chain(sets.bindings().filter(|(binding, _)| !carried.contains(*binding) && (LeafGroups::is_function(types.local(*binding)) || LeafGroups::tuple_part(design, types, *binding).is_some())).map(|(_, set)| set));
        for set in all.filter(|set| set.leaves().any(|leaf| leaf.kind == LeafKind::Closure)) {
            let mut joined = set.clone();
            components.retain(|component| {
                let meets = component.leaves().any(|leaf| joined.contains(leaf));
                if meets {
                    joined.absorb(component);
                }
                !meets
            });
            components.push(joined);
        }
        components
    }

    /// Adds `group`, with every expression and local it reaches.
    fn add(&mut self, design: &Design, types: &Types<'_>, sets: &LeafSets, carried: &CarriedParameters, group: LeafSet) {
        let index = self.members.len();
        for (expression, set) in sets.expressions().filter(|(expression, _)| !carried.is_read(*expression) && LeafGroups::is_function(types.value_type(*expression))) {
            if set.leaves().any(|leaf| group.contains(leaf)) {
                self.expressions.insert(expression, index);
            }
        }
        for (binding, set) in sets.bindings().filter(|(binding, _)| !carried.contains(*binding) && LeafGroups::is_function(types.local(*binding))) {
            if set.leaves().any(|leaf| group.contains(leaf)) {
                self.bindings.insert(binding, index);
            }
        }
        for (binding, set) in sets.bindings() {
            if let Some(part) = LeafGroups::tuple_part(design, types, binding)
                && set.leaves().any(|leaf| group.contains(leaf))
            {
                self.parts.insert(binding, (part, index));
            }
        }
        self.members.push(group);
    }

    /// The part and the group of the tuple parameter `binding`.
    pub fn of_tuple_binding(&self, binding: DeclarationId) -> Option<(usize, usize)> {
        self.parts.get(&binding).copied()
    }

    /// The group the expression `expression` holds.
    pub fn of_expression(&self, expression: BodyExpressionId) -> Option<usize> {
        self.expressions.get(&expression).copied()
    }

    /// The group the local `binding` holds.
    pub fn of_binding(&self, binding: DeclarationId) -> Option<usize> {
        self.bindings.get(&binding).copied()
    }

    /// The leaves of `group`, in the order of their sites.
    pub fn leaves(&self, group: usize) -> &LeafSet {
        &self.members[group]
    }
}

/// Whether one group is lowered as an enum: what [`LeafGroups::of`] asks of it.
struct LeafQualification<'q, 'd> {
    /// The design.
    design: &'q Design,
    /// Its types.
    types: &'q Types<'d>,
    /// The leaf sets of the design.
    sets: &'q LeafSets,
    /// The parameters a leaf set is carried into.
    carried: &'q CarriedParameters,
    /// The group asked about.
    group: &'q LeafSet,
}

impl LeafQualification<'_, '_> {
    /// Whether the group is chosen among closures and function items, stands only where its enum can, and has leaves whose
    /// environments hold plain values.
    fn holds(&self) -> bool {
        let closures = self.group.len() > 1 && self.group.leaves().all(|leaf| matches!(leaf.kind, LeafKind::Closure | LeafKind::Function));
        let bindings = self.bindings();
        closures && self.has_one_environment() && bindings.iter().all(|binding| self.is_local(*binding)) && self.expressions().iter().all(|expression| self.stands(*expression, &bindings) && self.is_fed(*expression)) && self.group.sites().iter().all(|site| self.is_plain_leaf(*site, &bindings)) && self.aggregates_stand()
    }

    /// Whether the types of every environment are the same wherever the enum is lowered: every leaf is written in a function
    /// or every one in the same behaviour body, and a group that reaches another function has no leaf of a generic one whose
    /// types name a parameter, since those take the types of an instance.
    fn has_one_environment(&self) -> bool {
        let owners: BTreeSet<DeclarationId> = self.group.sites().iter().map(|site| self.design.expression_node(*site).owner).collect();
        let is_argument = self.expressions().iter().any(|expression| self.design.parent_expression(*expression).is_some_and(|call| self.carried.takes(self.design, self.types, call, *expression)));
        let is_given_whole = self.sets.bindings().any(|(binding, set)| LeafGroups::tuple_part(self.design, self.types, binding).is_some() && self.meets(set));
        let crosses = owners.len() > 1 || is_argument || is_given_whole;
        owners.iter().all(|owner| {
            let data = self.design.declaration_data(*owner);
            match data.kind {
                DeclarationKind::Fn(_) => !(crosses && data.generics_span.is_some() && self.names_a_parameter(*owner)),
                // an `analog` block with a `ddx` holds its function values as such: they stand in `ddx` values, which hold no
                // local, and the differentiator carries the tangent of what each captured
                DeclarationKind::Behavior(ref behavior) => !crosses && (matches!(behavior.kind, BehaviorKind::Digital) || !self.writes_a_derivative(*owner)),
                DeclarationKind::Reaction(_) => !crosses,
                _ => false,
            }
        })
    }

    /// Whether a `ddx` is written in `owner`.
    fn writes_a_derivative(&self, owner: DeclarationId) -> bool {
        (0..self.design.expression_count() as u32)
            .map(BodyExpressionId)
            .any(|expression| self.design.expression_node(expression).owner == owner && self.types.core_item(expression) == Some(LanguageItem::Ddx))
    }

    /// Whether a leaf written in `owner` has a type, its own or that of a name it captures, that names a generic parameter.
    fn names_a_parameter(&self, owner: DeclarationId) -> bool {
        self.group.sites().iter().filter(|site| self.design.expression_node(**site).owner == owner).any(|site| {
            let captures = self.types.closure_captures(*site).cloned().unwrap_or_default();
            self.types.value_type(*site).is_some_and(CheckedType::has_param) || captures.iter().any(|captured| self.types.local(*captured).is_some_and(CheckedType::has_param))
        })
    }

    /// The names the group is bound or assigned to.
    fn bindings(&self) -> BTreeSet<DeclarationId> {
        self.sets.bindings().filter(|(binding, set)| !self.carried.contains(*binding) && LeafGroups::is_function(self.types.local(*binding)) && self.meets(set)).map(|(binding, _)| binding).collect()
    }

    /// The expressions that hold a value of the group.
    fn expressions(&self) -> Vec<BodyExpressionId> {
        self.sets.expressions().filter(|(expression, set)| !self.carried.is_read(*expression) && LeafGroups::is_function(self.types.value_type(*expression)) && self.meets(set)).map(|(expression, _)| expression).collect()
    }

    /// Whether `set` holds a leaf of the group.
    fn meets(&self, set: &LeafSet) -> bool {
        set.leaves().any(|leaf| self.group.contains(leaf))
    }

    /// Whether `expression` holds a value of the group.
    fn is_member(&self, expression: BodyExpressionId) -> bool {
        self.sets.of_expression(expression).is_some_and(|set| self.meets(set))
    }

    /// Whether every value `expression` can take from a branch is a value of the group: an arm that yields a function value
    /// of no known leaf would not be of the enum.
    fn is_fed(&self, expression: BodyExpressionId) -> bool {
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::If { then, else_, .. } => self.is_block_fed(then) && else_.is_none_or(|other| self.yields_member(other)),
            BodyExpressionKind::Match { arms, .. } => arms.iter().all(|arm| self.yields_member(arm.body)),
            BodyExpressionKind::Block(block) => self.is_block_fed(block),
            _ => true,
        }
    }

    /// Whether `expression` yields a value of the group, or none at all.
    fn yields_member(&self, expression: BodyExpressionId) -> bool {
        self.is_member(expression) || matches!(self.types.value_type(expression), Some(CheckedType::Never))
    }

    /// Whether the value of `block`, when it ends with one, is a value of the group.
    fn is_block_fed(&self, block: &BlockNode) -> bool {
        match block.statements.last().map(|last| &self.design.statement_node(*last).kind) {
            Some(BodyStatementKind::Expression { expression, semi: false }) => self.yields_member(*expression),
            _ => true,
        }
    }

    /// Whether every aggregate that holds a value of the group is a tuple the lowering can type by its parts: one written as
    /// the value of a `let` or as a part of such a tuple, or the name a `let` or a parameter bound to one, never assigned,
    /// read by a field, taken apart by a `let`, or given whole to a parameter of a function that is only called.
    fn aggregates_stand(&self) -> bool {
        // a plain part read out of such a tuple holds nothing of the group, whatever flowed into the tuple
        let is_aggregate = |expression: BodyExpressionId| !self.types.value_type(expression).is_some_and(|ty| matches!(ty, CheckedType::Fn(..)) || self.is_plain(ty));
        let expressions = self.sets.expressions().filter(|(expression, set)| is_aggregate(*expression) && self.meets(set)).all(|(expression, _)| self.tuple_stands(expression));
        let bindings = self.sets.bindings().filter(|(binding, set)| !self.carried.contains(*binding) && matches!(self.types.local(*binding), Some(CheckedType::Tuple(_))) && self.meets(set)).all(|(binding, _)| (self.is_local(binding) || self.is_tuple_parameter(binding)) && !self.types.is_assigned(binding));
        expressions && bindings
    }

    /// Whether `binding` is a tuple parameter a group can be given whole to, of a function that is only called.
    fn is_tuple_parameter(&self, binding: DeclarationId) -> bool {
        LeafGroups::tuple_part(self.design, self.types, binding).is_some() && self.design.declaration_data(binding).parent.is_some_and(|function| self.is_only_called(function))
    }

    /// Whether the tuple `expression`, or the name of one, stands where its parts keep the enum.
    fn tuple_stands(&self, expression: BodyExpressionId) -> bool {
        if !matches!(self.types.value_type(expression), Some(CheckedType::Tuple(_))) {
            return false;
        }
        let kind = &self.design.expression_node(expression).kind;
        if !matches!(kind, BodyExpressionKind::Tuple(_) | BodyExpressionKind::Path(_) | BodyExpressionKind::Field { .. }) {
            return false;
        }
        if let Some(statement) = self.design.enclosing_statement(expression) {
            return matches!(&self.design.statement_node(statement).kind, BodyStatementKind::Let { initial_value: Some(value), else_: None, .. } if *value == expression);
        }
        let Some(parent) = self.design.parent_expression(expression) else { return false };
        match &self.design.expression_node(parent).kind {
            BodyExpressionKind::Tuple(_) => self.tuple_stands(parent),
            BodyExpressionKind::Field { .. } => !matches!(kind, BodyExpressionKind::Tuple(_)),
            BodyExpressionKind::Call { .. } => self.takes_tuple(parent, expression),
            _ => false,
        }
    }

    /// Whether `argument` stands, in the call `call`, at a tuple parameter of the function called.
    fn takes_tuple(&self, call: BodyExpressionId, argument: BodyExpressionId) -> bool {
        let Some(Callee::Function(function)) = self.types.callee(call) else { return false };
        let Some(position) = self.types.binding(call).and_then(|slots| slots.iter().position(|slot| *slot == Some(argument))) else { return false };
        let parameter = self.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).nth(position);
        parameter.is_some_and(|parameter| self.is_tuple_parameter(parameter))
    }

    /// Whether `binding` is a `let` of the body of a function or of a behaviour body.
    fn is_local(&self, binding: DeclarationId) -> bool {
        let data = self.design.declaration_data(binding);
        matches!(data.kind, DeclarationKind::Binding(_)) && data.parent.is_some_and(|owner| matches!(self.design.declaration_data(owner).kind, DeclarationKind::Fn(_) | DeclarationKind::Behavior(_) | DeclarationKind::Reaction(_)))
    }

    /// Whether the expression `expression` stands where the enum can: the statement it is the expression of binds it or ends a
    /// block with it, or its parent passes it on unchanged to a place of the group, or calls it.
    fn stands(&self, expression: BodyExpressionId, bindings: &BTreeSet<DeclarationId>) -> bool {
        match (self.design.enclosing_statement(expression), self.design.parent_expression(expression)) {
            (Some(statement), parent) => self.statement_passes_on(statement, expression, parent),
            (None, Some(parent)) => self.passes_on(parent, expression, bindings),
            (None, None) => false,
        }
    }

    /// Whether `function` can return the enum: a function with a body, free, generic or of an `impl`, whose result type is
    /// written `fn(..) -> R` with no generic parameter in it, only ever called, every value it returns a value of the group.
    fn is_returnable(&self, function: DeclarationId) -> bool {
        let data = self.design.declaration_data(function);
        let DeclarationKind::Fn(signature) = &data.kind else { return false };
        let Some(body) = &signature.body else { return false };
        let in_trait = data.parent.is_some_and(|owner| matches!(self.design.declaration_data(owner).kind, DeclarationKind::Trait(_)));
        let result = signature.return_type.and_then(|ret| self.types.written(ret));
        let returns_function = LeafGroups::is_function(result) && result.is_some_and(|ty| !ty.has_param());
        signature.abi.is_none() && !in_trait && returns_function && self.is_block_fed(body) && self.returns(function).all(|value| self.is_member(value)) && self.is_only_called(function)
    }

    /// The values of the `return`s of `function`.
    fn returns(&self, function: DeclarationId) -> impl Iterator<Item = BodyExpressionId> + '_ {
        (0..self.design.expression_count() as u32).map(BodyExpressionId).filter(move |expression| self.design.expression_node(*expression).owner == function).filter_map(move |expression| match self.design.expression_node(expression).kind {
            BodyExpressionKind::Return(value) => value,
            _ => None,
        })
    }

    /// Whether every name of `function` in the design is the callee of a call.
    fn is_only_called(&self, function: DeclarationId) -> bool {
        (0..self.design.expression_count() as u32).map(BodyExpressionId).all(|expression| {
            let BodyExpressionKind::Path(path) = &self.design.expression_node(expression).kind else { return true };
            let names = matches!(self.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(declaration)) if declaration == function);
            !names || self.design.parent_expression(expression).is_some_and(|parent| matches!(&self.design.expression_node(parent).kind, BodyExpressionKind::Call { callee, .. } if *callee == expression))
        })
    }

    /// Whether the expression `parent` passes its child `child` on unchanged or calls it.
    fn passes_on(&self, parent: BodyExpressionId, child: BodyExpressionId, bindings: &BTreeSet<DeclarationId>) -> bool {
        match &self.design.expression_node(parent).kind {
            BodyExpressionKind::Parenthesized(_) => true,
            BodyExpressionKind::If { else_, .. } => *else_ == Some(child),
            BodyExpressionKind::Match { arms, .. } => arms.iter().any(|arm| arm.body == child),
            BodyExpressionKind::Call { callee, .. } if *callee == child => self.names_one_of(child, bindings),
            BodyExpressionKind::Call { .. } => self.carried.takes(self.design, self.types, parent, child) || self.takes_tuple(parent, child),
            BodyExpressionKind::Tuple(_) => self.is_member(parent) && self.tuple_stands(parent),
            BodyExpressionKind::Return(_) => self.is_returnable(self.design.expression_node(parent).owner) && !self.is_inside_a_closure(parent),
            BodyExpressionKind::Assign { op: None, left, right } => (*left == child || *right == child) && self.names_one_of(*left, bindings),
            _ => false,
        }
    }

    /// Whether `expression` is written in the body of a closure, which a `return` there leaves.
    fn is_inside_a_closure(&self, expression: BodyExpressionId) -> bool {
        std::iter::successors(self.design.parent_expression(expression), |parent| self.design.parent_expression(*parent)).any(|parent| matches!(self.design.expression_node(parent).kind, BodyExpressionKind::Closure { .. }))
    }

    /// Whether the statement `statement` binds its own expression `child` to a name, or is the value of the block `parent` it
    /// ends (a block expression or the branch of an `if`), or ends the body of a function that can return the enum.
    fn statement_passes_on(&self, statement: BodyStatementId, child: BodyExpressionId, parent: Option<BodyExpressionId>) -> bool {
        match &self.design.statement_node(statement).kind {
            BodyStatementKind::Let { pattern, initial_value, else_: None, .. } => *initial_value == Some(child) && matches!(self.design.pattern_node(*pattern).kind, BodyPatternKind::Identifier { sub: None, .. }),
            BodyStatementKind::Expression { semi: false, .. } => match parent {
                Some(parent) => match &self.design.expression_node(parent).kind {
                    BodyExpressionKind::Block(block) | BodyExpressionKind::If { then: block, .. } => block.statements.last() == Some(&statement),
                    _ => false,
                },
                None => {
                    let owner = self.design.expression_node(child).owner;
                    let ends = matches!(&self.design.declaration_data(owner).kind, DeclarationKind::Fn(signature) if signature.body.as_ref().is_some_and(|body| body.statements.last() == Some(&statement)));
                    ends && self.is_returnable(owner)
                }
            },
            _ => false,
        }
    }

    /// Whether `expression` is a name of one of `bindings`.
    fn names_one_of(&self, expression: BodyExpressionId, bindings: &BTreeSet<DeclarationId>) -> bool {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expression).kind else { return false };
        matches!(self.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(declaration)) if bindings.contains(&declaration))
    }

    /// Whether the closure at `site` takes names of plain values, returns a plain value, and captures plain values or the locals
    /// of its own group, `bindings`; or `site` names a plain function item.
    fn is_plain_leaf(&self, site: BodyExpressionId, bindings: &BTreeSet<DeclarationId>) -> bool {
        let BodyExpressionKind::Closure { params, .. } = &self.design.expression_node(site).kind else { return self.is_plain_function(site) };
        let plain_params = params.iter().all(|param| match self.design.pattern_node(param.pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => !self.types.is_assigned(binding) && self.types.local(binding).is_some_and(|ty| self.is_plain(ty)),
            _ => false,
        });
        let plain_result = matches!(self.types.value_type(site), Some(CheckedType::Fn(_, result, _)) if self.is_plain(result));
        let captures = self.types.closure_captures(site).cloned().unwrap_or_default();
        let plain_captures = captures.iter().all(|captured| bindings.contains(captured) || self.is_plain_capture(*captured));
        plain_params && plain_result && plain_captures
    }

    /// Whether `site` names a function with a body and no generic parameter, of plain parameters and a plain result.
    fn is_plain_function(&self, site: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(site).kind else { return false };
        let Some(PomResolution::Declaration(function)) = self.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return false };
        let data = self.design.declaration_data(function);
        let written = matches!(&data.kind, DeclarationKind::Fn(signature) if signature.body.is_some() && signature.abi.is_none()) && data.generics_span.is_none();
        written && matches!(self.types.value_type(site), Some(CheckedType::Fn(parameters, result, _)) if parameters.iter().all(|parameter| self.is_plain(parameter)) && self.is_plain(result))
    }

    /// Whether the captured name `captured` is a local or a parameter of a function holding a plain value.
    fn is_plain_capture(&self, captured: DeclarationId) -> bool {
        !self.carried.contains(captured) && matches!(self.design.declaration_data(captured).kind, DeclarationKind::Binding(_) | DeclarationKind::FnParam(_)) && self.types.local(captured).is_some_and(|ty| self.is_plain(ty))
    }

    /// Whether a value of `ty` is not an elaboration value.
    fn is_plain(&self, ty: &CheckedType) -> bool {
        !ElaborationTypes::new(self.types).holds(ty)
    }
}
