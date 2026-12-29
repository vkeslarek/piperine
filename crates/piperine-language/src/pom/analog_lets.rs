//! The `let`s of the `analog` blocks of a module that a parent reads by the host's path `inst.analog.name` (part III §8.2.8,
//! part IV §11 rule 6): the name a path component under `analog` stands for, and the read such a field expression is.

use super::{BehaviorKind, BodyExpressionKind, BodyPatternKind, BodyStatementKind, DeclarationKind, Design, PomResolution};
use super::ids::{BodyExpressionId, PatternId, DeclarationId};

/// A field read `inst.analog.name` of the `analog` `let` `name` of a child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AnalogLetRead {
    /// `inst`: the instance read.
    pub(crate) instance: BodyExpressionId,
    /// The binding of the `let` that `name` names.
    pub(crate) binding: DeclarationId,
}

impl Design {
    /// The component of a path under which the `analog` `let`s of an instance are named (§21 rule 5).
    pub(crate) const ANALOG_COMPONENT: &'static str = piperine_ir::Observable::ANALOG_COMPONENT;

    /// The binding the path `analog.<name>` names in `module`: a `let` written at the top level of one of its `analog` blocks,
    /// by a single name. A name bound twice is the last binding, in the order of the blocks, as the host lists it (§21 rule 5).
    pub(crate) fn analog_let_named(&self, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        let DeclarationKind::Module(data) = &self.declaration_data(module).kind else { return None };
        data.behaviors.iter().rev().filter_map(|block| self.analog_block_statements(*block)).find_map(|statements| {
            statements.iter().rev().filter_map(|statement| self.single_name_let(*statement)).find(|binding| self.declaration_data(*binding).name.as_ref().is_some_and(|n| n.text == name))
        })
    }

    /// The `analog` block whose top level holds the `let` that binds `binding`; `None` for any other binding, one of a nested
    /// block included.
    pub(crate) fn analog_let_block(&self, binding: DeclarationId) -> Option<DeclarationId> {
        let block = self.declaration_data(binding).parent?;
        let statements = self.analog_block_statements(block)?;
        statements.iter().any(|statement| self.single_name_let(*statement) == Some(binding)).then_some(block)
    }

    /// The initializer of the `analog` `let` that binds `binding`.
    pub(crate) fn analog_let_initializer(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        let block = self.analog_let_block(binding)?;
        self.analog_block_statements(block)?.iter().filter(|statement| self.single_name_let(**statement) == Some(binding)).find_map(|statement| match &self.statement_node(*statement).kind {
            BodyStatementKind::Let { initial_value, .. } => *initial_value,
            _ => None,
        })
    }

    /// What the `let` statement of an `analog` block, at its top or nested, gives `binding`: its initializer, or the item of a
    /// tuple written there for a name of a tuple pattern.
    pub(crate) fn analog_statement_initializer(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        self.analog_block_statements(self.declaration_data(binding).parent?)?;
        let names = |pattern: &PatternId| matches!(&self.pattern_node(*pattern).kind, BodyPatternKind::Identifier { binding: bound, sub: None, .. } if *bound == binding);
        (0..self.statement_count() as u32).map(super::ids::BodyStatementId).find_map(|statement| {
            let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &self.statement_node(statement).kind else { return None };
            if names(pattern) {
                return Some(*value);
            }
            let BodyPatternKind::Tuple(items) = &self.pattern_node(*pattern).kind else { return None };
            let BodyExpressionKind::Tuple(values) = &self.expression_node(self.inside_parentheses(*value)).kind else { return None };
            values.get(items.iter().position(names)?).copied().filter(|_| values.len() == items.len())
        })
    }

    /// The read the field expression `expr` is, when it names the `analog` `let` of a child.
    pub(crate) fn analog_let_read(&self, expr: BodyExpressionId) -> Option<AnalogLetRead> {
        let BodyExpressionKind::Field { expression: component, resolution: PomResolution::Declaration(binding), .. } = &self.expression_node(expr).kind else { return None };
        self.analog_let_block(*binding)?;
        Some(AnalogLetRead { instance: self.analog_component_of(*component)?, binding: *binding })
    }

    /// The instance `component` names the `analog` component of (`inst.analog`), by its spelling: `None` for any other expression.
    pub(crate) fn analog_component_of(&self, component: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Field { expression: instance, name, resolution } = &self.expression_node(component).kind else { return None };
        (name.text == Self::ANALOG_COMPONENT && !matches!(resolution, PomResolution::Declaration(_))).then_some(*instance)
    }

    /// The statements of the behavior block `block` when it is an `analog` block.
    pub(crate) fn analog_block_statements(&self, block: DeclarationId) -> Option<&[super::ids::BodyStatementId]> {
        match &self.declaration_data(block).kind {
            DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog => Some(&behavior.body),
            _ => None,
        }
    }

    /// The binding of `statement` when it is a `let` of a single name.
    pub(crate) fn single_name_let(&self, statement: super::ids::BodyStatementId) -> Option<DeclarationId> {
        let BodyStatementKind::Let { pattern, .. } = &self.statement_node(statement).kind else { return None };
        match &self.pattern_node(*pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(*binding),
            _ => None,
        }
    }
}
