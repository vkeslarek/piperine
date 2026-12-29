//! The questions the elaboration asks of the nodes of a module to tell the explicit ones (`analog/explicit_nodes.rs`).

use std::collections::BTreeSet;
use crate::elaboration::analog::core_sites::CoreSite;
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};
use crate::types::{Callee, CheckedType};
use crate::elaboration::analog::explicit_nodes::*;

impl Elaboration<'_, '_> {
    /// The `analog` blocks of `module`; none for a declaration that is no module.
    pub(in crate::elaboration) fn analog_blocks(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let is_analog = |block: &DeclarationId| matches!(&design.declaration_data(*block).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog);
        match &design.declaration_data(module).kind {
            DeclarationKind::Module(data) => data.behaviors.iter().copied().filter(is_analog).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the node argument `argument` is the reference.
    pub(in crate::elaboration) fn is_reference(&self, argument: BodyExpressionId) -> bool {
        let design = self.state.design;
        let argument = self.state.design.inside_parentheses(argument);
        matches!(&design.expression_node(argument).kind, BodyExpressionKind::Path(path) if matches!(design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Ground)))
    }

    /// Whether `owner` reads the potential of its node `node`, the port of a module or the parameter of a function, and does nothing
    /// else with it. `visited` holds the nodes being asked about: a module that places itself is refused elsewhere (`E0341`), and a
    /// function that calls itself reads no more than its body does.
    pub(in crate::elaboration) fn only_reads(&self, owner: DeclarationId, node: DeclarationId, visited: &mut BTreeSet<DeclarationId>) -> bool {
        if !visited.insert(node) {
            return true;
        }
        let uses = NodeUses::of(self, owner);
        uses.uses.get(&node).is_none_or(|uses| uses.iter().all(|(_, named)| match named {
            NodeUse::Read => true,
            NodeUse::Passed { module: owner, port: node } | NodeUse::Given { function: owner, parameter: node } => self.only_reads(*owner, *node, visited),
            NodeUse::Target(_) | NodeUse::Node => false,
        }))
    }

    /// Whether `node` is given to a port of an operator that another module reads by its name (`c.op.p`), directly or through the
    /// operators that port is given to: the reader finds a node of the body there (`reach/slots.rs`). `visited` holds the ports asked about.
    pub(in crate::elaboration) fn is_given_to_a_reached_port(&self, uses: &NodeUses, node: DeclarationId, reached: &ReachedItems, visited: &mut BTreeSet<DeclarationId>) -> bool {
        uses.uses.get(&node).into_iter().flatten().any(|(_, named)| match named {
            NodeUse::Passed { module, port } if visited.insert(*port) => reached.names_item(self.state.design, *port) || self.is_given_to_a_reached_port(&NodeUses::of(self, *module), *port, reached, visited),
            _ => false,
        })
    }

    /// Whether `value` itself holds a placement of a module, or a core form that has one place in the block.
    pub(in crate::elaboration) fn makes_a_place(&self, value: BodyExpressionId) -> bool {
        self.expressions_in(value).into_iter().any(|expression| match self.state.types.callee(expression) {
            Some(Callee::Module(_)) => true,
            Some(Callee::Core(item)) => CoreSite::of(Some(item)).is_some_and(CoreSite::has_one_place),
            // a function, or a closure a `let` names, that limits: its site is of the block that calls it
            Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) => self.function_reach(function).limits,
            // one the run chooses may be such a closure
            None if let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(expression).kind && self.is_numbered(callee) => true,
            None => self.state.design.path_declaration(expression).is_some_and(|name| self.is_limiting_closure(name)),
        })
    }

    /// Whether `name` is a `let` that binds a closure whose body limits.
    fn is_limiting_closure(&self, name: DeclarationId) -> bool {
        if !matches!(self.typed_local(name), Some(CheckedType::Fn(..))) {
            return false;
        }
        let Some(value) = self.let_initializer(name).map(|value| self.state.design.inside_parentheses(value)) else { return false };
        matches!(self.state.design.expression_node(value).kind, BodyExpressionKind::Closure { .. }) && self.expression_reach(value).limits
    }

    /// Whether `name` is a `let` of the block around the contribution `definition`: neither one of the module's body nor one the
    /// expression binds itself.
    pub(in crate::elaboration) fn is_block_let(&self, name: DeclarationId, definition: &NodeDefinition) -> bool {
        let design = self.state.design;
        let data = design.declaration_data(name);
        let expression = design.expression_node(definition.value).span;
        let own = expression.start <= data.span.start && data.span.end <= expression.end;
        matches!(data.kind, DeclarationKind::Binding(_)) && !own && self.body_let_value(name).is_none()
    }

    /// The arguments of the call `call` as the checker bound them, those left out omitted.
    pub(in crate::elaboration) fn call_arguments(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        match (self.state.types.binding(call), &self.state.design.expression_node(call).kind) {
            (Some(slots), _) => slots.iter().flatten().copied().collect(),
            (None, BodyExpressionKind::Call { arguments, .. }) => arguments.iter().map(|argument| argument.value).collect(),
            (None, _) => Vec::new(),
        }
    }

    /// The expression that names an element, or a sub-array, of the array the path `path` names, and its indexes, outermost first: the
    /// path itself and no index where none is written.
    pub(in crate::elaboration) fn element_named(&self, path: BodyExpressionId) -> (BodyExpressionId, Vec<BodyExpressionId>) {
        let design = self.state.design;
        let (mut named, mut indexes, mut at) = (path, Vec::new(), path);
        while let Some(around) = design.parent_expression(at) {
            match &design.expression_node(around).kind {
                BodyExpressionKind::Index { expression, index } if *expression == at => {
                    indexes.push(*index);
                    named = around;
                }
                BodyExpressionKind::Parenthesized(_) => {}
                _ => break,
            }
            at = around;
        }
        (named, indexes)
    }
}
