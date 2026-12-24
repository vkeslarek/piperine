//! The `Elaboration` methods of `elaboration::analog::explicit_elements`.

use std::collections::{BTreeMap, BTreeSet};
use piperine_ir::IrOrigin;
use crate::elaboration::analog::explicit_nodes::{NodeDefinition, ExplicitSearch, NodeUses, ReachedItems};
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, ProbeRole};

impl Elaboration<'_, '_> {
    /// `expression` and every expression below it.
    pub(in crate::elaboration) fn expressions_in(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        inside
    }

    /// The arrays among `arrays`, all of `module`, that another module reads: by name, through a `let` of `module` one reads, or as a port
    /// of an operator `uses` give one to.
    pub(in crate::elaboration) fn arrays_read_by_others(&self, module: DeclarationId, arrays: &[DeclarationId], uses: &NodeUses, reached: &ReachedItems) -> BTreeSet<DeclarationId> {
        let mut search = ExplicitSearch::over(self, module, NodeUses::none());
        search.read_blocks();
        let mut read = search.read_by_others(reached);
        let is_read = |array: &DeclarationId| reached.names_item(self.state.design, *array) || search.is_given_to_a_reached_port(uses, *array, reached, &mut BTreeSet::new());
        read.extend(arrays.iter().copied().filter(is_read));
        read
    }

    /// Whether `owner` reads the potential of `node`, its node port or its parameter, and does nothing else with it.
    pub(in crate::elaboration) fn only_reads_node(&self, owner: DeclarationId, node: DeclarationId) -> bool {
        ExplicitSearch::over(self, owner, NodeUses::none()).only_reads(owner, node, &mut BTreeSet::new())
    }

    /// Whether `value` places a module or holds a core form that has one place in the block.
    pub(in crate::elaboration) fn value_makes_a_place(&self, value: BodyExpressionId) -> bool {
        ExplicitSearch::over(self, self.state.design.expression_node(value).owner, NodeUses::none()).makes_a_place(value)
    }

    /// Whether the node argument `argument` is the reference.
    pub(in crate::elaboration) fn is_reference(&self, argument: BodyExpressionId) -> bool {
        ExplicitSearch::over(self, self.state.design.expression_node(argument).owner, NodeUses::none()).is_ground(argument)
    }

    /// Whether `target`, the left side of a contribution, is the potential of its first node against the reference.
    pub(in crate::elaboration) fn contributes_a_potential_alone(&self, target: BodyExpressionId) -> bool {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(target).kind else { return false };
        let nodes = self.call_arguments(target);
        let to_ground = match nodes[..] {
            [_] => true,
            [first, second] => !self.is_reference(first) && self.is_reference(second),
            _ => false,
        };
        to_ground && self.quantity_role(*callee) == Some(ProbeRole::Potential)
    }

    /// The path under the indexes written on `expression`, and the indexes, outermost first.
    pub(in crate::elaboration) fn array_path(&self, expression: BodyExpressionId) -> (BodyExpressionId, Vec<BodyExpressionId>) {
        let mut at = self.state.design.inside_parentheses(expression);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression, index } = &self.state.design.expression_node(at).kind {
            indexes.push(*index);
            at = self.state.design.inside_parentheses(*expression);
        }
        indexes.reverse();
        (at, indexes)
    }

    /// The contributions of the `analog` blocks of `module` that every iteration of the loops around them makes, by their left side: at
    /// the top level of the block, or in a `for` over a range there that nothing leaves early.
    pub(in crate::elaboration) fn contributions_of_each_iteration(&self, module: DeclarationId) -> BTreeMap<BodyExpressionId, NodeDefinition> {
        let design = self.state.design;
        let mut found = BTreeMap::new();
        for block in ExplicitSearch::over(self, module, NodeUses::none()).blocks {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(block).kind else { continue };
            let mut open: Vec<BodyStatementId> = behavior.body.clone();
            while let Some(statement) = open.pop() {
                let node = design.statement_node(statement);
                match &node.kind {
                    BodyStatementKind::Contribution { left, right } => {
                        found.insert(*left, NodeDefinition { block, target: *left, value: *right, span: node.span });
                    }
                    BodyStatementKind::Expression { expression, .. } => open.extend(self.statements_of_each_iteration(*expression)),
                    _ => {}
                }
            }
        }
        found
    }

    /// The statements of the body of `expression` when it is a `for` over a range that nothing leaves early.
    pub(in crate::elaboration) fn statements_of_each_iteration(&self, expression: BodyExpressionId) -> Vec<BodyStatementId> {
        let expression = self.state.design.inside_parentheses(expression);
        let BodyExpressionKind::For { body, .. } = &self.state.design.expression_node(expression).kind else { return Vec::new() };
        let leaves = |expression: &BodyExpressionId| matches!(self.state.design.expression_node(*expression).kind, BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Return(_));
        if self.for_range(expression).is_none() || self.body_expressions(body).iter().any(leaves) {
            return Vec::new();
        }
        body.statements.clone()
    }

    /// The left sides of the potential contributions of `module`, wherever its `analog` blocks write them.
    pub(in crate::elaboration) fn potential_contributions(&self, module: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        let blocks = ExplicitSearch::over(self, module, NodeUses::none()).blocks;
        let statements = blocks.iter().filter_map(|block| match &design.declaration_data(*block).kind {
            DeclarationKind::Behavior(behavior) => Some(BodyWalk::new(design).nested_statements(&behavior.body)),
            _ => None,
        });
        let potential = |statement: BodyStatementId| match &design.statement_node(statement).kind {
            BodyStatementKind::Contribution { left, .. } => match &design.expression_node(*left).kind {
                BodyExpressionKind::Call { callee, .. } if self.quantity_role(*callee) == Some(ProbeRole::Potential) => Some(*left),
                _ => None,
            },
            _ => None,
        };
        statements.flatten().filter_map(potential).collect()
    }

    /// Every expression that gives a `let` of a block of `module` a value: what a pattern takes apart, and each assignment.
    pub(in crate::elaboration) fn writes_of_block_lets(&mut self, module: DeclarationId) -> BTreeMap<DeclarationId, Vec<BodyExpressionId>> {
        let design = self.state.design;
        let mut writes: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for block in ExplicitSearch::over(self, module, NodeUses::none()).blocks {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(block).kind else { continue };
            for statement in BodyWalk::new(design).nested_statements(&behavior.body) {
                let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &design.statement_node(statement).kind else { continue };
                for binding in design.pattern_bindings(*pattern) {
                    writes.entry(binding).or_default().push(*value);
                }
            }
        }
        for (binding, written) in self.analog().assignments_of_lets(module) {
            writes.entry(binding).or_default().push(written);
        }
        writes
    }

    /// The name of the value `key` names in the tables of one entry per `let`: that of the declaration, `q[1]` for an element.
    pub(in crate::elaboration) fn name_of_value(&self, key: DeclarationId) -> String {
        let node = self.state.digital.structure.explicit_nodes.keyed(key);
        let declaration = node.map_or(key, |node| node.signal.declaration);
        let declared = self.state.design.declaration_data(declaration).name.as_ref().map_or("", |name| name.text.as_str());
        let subscripts = node.and_then(|node| node.signal.element.as_ref()).map_or("", |element| element.subscripts.as_str());
        format!("{declared}{subscripts}")
    }

    /// Where the value `key` names is declared.
    pub(in crate::elaboration) fn origin_of_value(&self, key: DeclarationId) -> IrOrigin {
        let declaration = self.state.digital.structure.explicit_nodes.keyed(key).map_or(key, |node| node.signal.declaration);
        self.state.locator.declaration(declaration)
    }
}
