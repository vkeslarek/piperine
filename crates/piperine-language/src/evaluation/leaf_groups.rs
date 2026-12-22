//! Which closures of a design are lowered as an enum over their leaves (P2.2): the groups of closure literals, and of the
//! function items that meet them, that meet in one local of a function, chosen at run time (an `if`, a `match`, an assignment) and called there.
//!
//! A group is the leaves that flow into one another's names and expressions ([`LeafSets`]). It is lowered as an enum when
//! every place it reaches is one the enum stands in: a local `let` of a function, a branch, a block's value, a parenthesis,
//! the right side of an assignment to one of its locals, the callee of a call, or an argument given to a carried parameter
//! ([`CarriedParameters`]), which is specialised for the group. A leaf may capture a local of its own group:
//! its environment then holds a value of its own enum, held indirectly (R-4). A group that flows anywhere else keeps the
//! closure lowering.

use std::collections::{BTreeMap, BTreeSet};

use super::{CarriedParameters, ElaborationTypes, LeafKind, LeafSet, LeafSets};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, Design, PomResolution};
use crate::types::{CheckedType, Types};

/// The groups of a design and where they stand.
#[derive(Debug, Clone, Default)]
pub struct LeafGroups {
    /// The leaves of each group, by index.
    members: Vec<LeafSet>,
    /// The group of each expression that holds one.
    expressions: BTreeMap<BodyExpressionId, usize>,
    /// The group of each local that holds one.
    bindings: BTreeMap<DeclarationId, usize>,
}

impl LeafGroups {
    /// The groups of `design` that are lowered as enums.
    pub fn of(design: &Design, types: &Types<'_>) -> LeafGroups {
        let sets = LeafSets::of(design, types);
        let carried = CarriedParameters::of(design, types);
        let mut found = LeafGroups::default();
        for group in LeafGroups::components(&sets, &carried) {
            let qualification = LeafQualification { design, types, sets: &sets, carried: &carried, group: &group };
            if qualification.holds() {
                found.add(&sets, &carried, group);
            }
        }
        found
    }

    /// The leaves of `sets` joined wherever one set holds two of them: each component is one group. A carried parameter takes
    /// the group of each call apart, so its set, the union over its calls, joins nothing.
    fn components(sets: &LeafSets, carried: &CarriedParameters) -> Vec<LeafSet> {
        let mut components: Vec<LeafSet> = Vec::new();
        let expressions = sets.expressions().filter(|(expression, _)| !carried.is_read(*expression)).map(|(_, set)| set);
        let all = expressions.chain(sets.bindings().filter(|(binding, _)| !carried.contains(*binding)).map(|(_, set)| set));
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
    fn add(&mut self, sets: &LeafSets, carried: &CarriedParameters, group: LeafSet) {
        let index = self.members.len();
        for (expression, set) in sets.expressions().filter(|(expression, _)| !carried.is_read(*expression)) {
            if set.leaves().any(|leaf| group.contains(leaf)) {
                self.expressions.insert(expression, index);
            }
        }
        for (binding, set) in sets.bindings().filter(|(binding, _)| !carried.contains(*binding)) {
            if set.leaves().any(|leaf| group.contains(leaf)) {
                self.bindings.insert(binding, index);
            }
        }
        self.members.push(group);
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
        closures && self.has_one_environment() && bindings.iter().all(|binding| self.is_local(*binding)) && self.expressions().iter().all(|expression| self.stands(*expression, &bindings)) && self.group.sites().iter().all(|site| self.is_plain_leaf(*site, &bindings))
    }

    /// Whether the types of every environment are the same wherever the enum is lowered: every leaf is written in a function,
    /// and a group that reaches the specialisation of another function has no leaf in a generic one, whose captures take the
    /// types of an instance.
    fn has_one_environment(&self) -> bool {
        let owners: BTreeSet<DeclarationId> = self.group.sites().iter().map(|site| self.design.expression_node(*site).owner).collect();
        let is_argument = self.expressions().iter().any(|expression| self.design.parent_expression(*expression).is_some_and(|call| self.carried.takes(self.design, self.types, call, *expression)));
        let crosses = owners.len() > 1 || is_argument;
        owners.iter().all(|owner| {
            let data = self.design.declaration_data(*owner);
            matches!(data.kind, DeclarationKind::Fn(_)) && !(crosses && data.generics_span.is_some())
        })
    }

    /// The names the group is bound or assigned to.
    fn bindings(&self) -> BTreeSet<DeclarationId> {
        self.sets.bindings().filter(|(binding, set)| !self.carried.contains(*binding) && set.leaves().any(|leaf| self.group.contains(leaf))).map(|(binding, _)| binding).collect()
    }

    /// The expressions that hold a value of the group.
    fn expressions(&self) -> Vec<BodyExpressionId> {
        self.sets.expressions().filter(|(expression, set)| !self.carried.is_read(*expression) && set.leaves().any(|leaf| self.group.contains(leaf))).map(|(expression, _)| expression).collect()
    }

    /// Whether `binding` is a `let` of the body of a function.
    fn is_local(&self, binding: DeclarationId) -> bool {
        let data = self.design.declaration_data(binding);
        matches!(data.kind, DeclarationKind::Binding(_)) && data.parent.is_some_and(|owner| matches!(self.design.declaration_data(owner).kind, DeclarationKind::Fn(_)))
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

    /// Whether the expression `parent` passes its child `child` on unchanged or calls it.
    fn passes_on(&self, parent: BodyExpressionId, child: BodyExpressionId, bindings: &BTreeSet<DeclarationId>) -> bool {
        match &self.design.expression_node(parent).kind {
            BodyExpressionKind::Parenthesized(_) => true,
            BodyExpressionKind::If { else_, .. } => *else_ == Some(child),
            BodyExpressionKind::Match { arms, .. } => arms.iter().any(|arm| arm.body == child),
            BodyExpressionKind::Call { callee, .. } if *callee == child => self.names_one_of(child, bindings),
            BodyExpressionKind::Call { .. } => self.carried.takes(self.design, self.types, parent, child),
            BodyExpressionKind::Assign { op: None, left, right } => (*left == child || *right == child) && self.names_one_of(*left, bindings),
            _ => false,
        }
    }

    /// Whether the statement `statement` binds its own expression `child` to a name, or is the value of the block `parent` it
    /// ends: a block expression or the branch of an `if`.
    fn statement_passes_on(&self, statement: BodyStatementId, child: BodyExpressionId, parent: Option<BodyExpressionId>) -> bool {
        match &self.design.statement_node(statement).kind {
            BodyStatementKind::Let { pattern, initial_value, else_: None, .. } => *initial_value == Some(child) && matches!(self.design.pattern_node(*pattern).kind, BodyPatternKind::Identifier { sub: None, .. }),
            BodyStatementKind::Expression { semi: false, .. } => parent.is_some_and(|parent| match &self.design.expression_node(parent).kind {
                BodyExpressionKind::Block(block) | BodyExpressionKind::If { then: block, .. } => block.statements.last() == Some(&statement),
                _ => false,
            }),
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

    /// Whether a value of `ty` is neither an elaboration value nor an `Option`.
    fn is_plain(&self, ty: &CheckedType) -> bool {
        !ElaborationTypes::new(self.types).holds(ty) && !ty.is_optional(self.design)
    }
}
