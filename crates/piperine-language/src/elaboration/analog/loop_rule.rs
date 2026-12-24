//! The loop rule of `ddx` (§14.2.3): a `for` whose `ddx` reads, through what the loop carries, a value made from its own result asks a
//! tangent one order higher at each iteration. Such a loop is unrolled, one copy per iteration, so that each `ddx` has its order.
//!
//! The names the loop writes and what each is made from are a graph; the `ddx` of a value made from its own result is an edge of a
//! cycle in it. What a condition reads makes no value, so it adds no edge.

use std::collections::{BTreeMap, BTreeSet};

use super::AnalogLowering;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, DeclarationId};

/// What the names a loop writes are made from.
#[derive(Default)]
struct WrittenNames {
    /// The names read by the values written to each name.
    sources: BTreeMap<DeclarationId, BTreeSet<DeclarationId>>,
    /// Each name read inside a `ddx`, with the name its derivative is written to.
    derivatives: Vec<(DeclarationId, DeclarationId)>,
}

impl WrittenNames {
    /// Whether the value of `name` is made from that of `source`, however many names lie between them.
    fn is_made_from(&self, name: DeclarationId, source: DeclarationId) -> bool {
        let mut met = BTreeSet::from([name]);
        let mut open = vec![name];
        while let Some(next) = open.pop() {
            if next == source {
                return true;
            }
            open.extend(self.sources.get(&next).into_iter().flatten().filter(|read| met.insert(**read)));
        }
        false
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Whether a `ddx` of the loop body `body` reads a value made from its own result.
    pub(super) fn raises_an_order(&self, body: &BlockNode) -> bool {
        let inside = self.body_expressions(body);
        if !inside.iter().any(|expression| self.differentiates(*expression)) {
            return false;
        }
        let mut written = WrittenNames::default();
        for statement in BodyWalk::new(self.state.design).nested_statements(&body.statements) {
            if let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &self.state.design.statement_node(statement).kind {
                for name in self.state.design.pattern_bindings(*pattern) {
                    self.note_written(&mut written, name, *value);
                }
            }
        }
        for expression in inside {
            if let BodyExpressionKind::Assign { left, right, .. } = &self.state.design.expression_node(expression).kind
                && let Some(name) = self.state.design.bindings_read_in(*left).first()
            {
                self.note_written(&mut written, *name, *right);
            }
        }
        // `x` is read in a `ddx` whose result goes to `y`: a cycle when `x` is made from `y`
        written.derivatives.iter().any(|(read, made)| written.is_made_from(*read, *made))
    }

    /// Notes that `value` is written to `name`.
    fn note_written(&self, written: &mut WrittenNames, name: DeclarationId, value: BodyExpressionId) {
        written.sources.entry(name).or_default().extend(self.state.design.bindings_read_in(value));
        let mut inside = vec![value];
        BodyWalk::new(self.state.design).descendants_depth_first(value, &mut inside);
        for call in inside.into_iter().filter(|expression| self.differentiates(*expression)) {
            written.derivatives.extend(self.state.design.bindings_read_in(call).into_iter().map(|read| (read, name)));
        }
    }

    /// Whether `expression` is a call that differentiates what it is given: a `ddx`, or a call of a function that reaches one.
    fn differentiates(&self, expression: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Call { callee, .. } => self.state.types.core_item(expression) == Some(crate::pom::LanguageItem::Ddx) || self.expression_reach(*callee).differentiates || self.calls_a_differentiator(expression),
            BodyExpressionKind::MethodCall { .. } => self.calls_a_differentiator(expression),
            _ => false,
        }
    }

    /// Whether the function `call` calls reaches a `ddx`.
    fn calls_a_differentiator(&self, call: BodyExpressionId) -> bool {
        use crate::types::Callee;
        match self.state.types.callee(call) {
            Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) => self.function_reach(function).differentiates,
            _ => false,
        }
    }
}
