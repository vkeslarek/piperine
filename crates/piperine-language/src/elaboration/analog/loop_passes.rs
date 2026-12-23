//! The iterations of the `for` loops around a place of an `analog` block: a place written once in a loop that unrolls stands for one
//! place in each iteration, where the loop variables are constants. What is asked of the source before the loops are unrolled (which
//! branch a flow read names) is asked of each iteration.

use std::ops::Range;

use piperine_ir::TypeConstant;

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, PomResolution};

/// One iteration of the `for` loops around a place.
#[derive(Debug, Clone, Default)]
pub(super) struct LoopPass {
    /// Each loop, outermost first, with the value it counts.
    counts: Vec<(BodyExpressionId, i128)>,
    /// The loop variables, bound.
    variables: Bindings,
}

impl LoopPass {
    /// The params `params` and the loop variables of this iteration.
    pub(super) fn over(&self, params: &Bindings) -> Bindings {
        params.overlaid(&self.variables)
    }

    /// This iteration and, inside it, the one of `around` that counts `value`.
    fn entering(&self, around: &ForRange, value: i128) -> LoopPass {
        let mut inner = self.clone();
        inner.counts.push((around.expression, value));
        if let Some(variable) = around.variable {
            inner.variables.bind(variable, TypeConstant::Integer(value));
        }
        inner
    }

    /// The value the loop `expression` counts in this iteration.
    fn count_of(&self, expression: BodyExpressionId) -> Option<i128> {
        self.counts.iter().find(|(counted, _)| *counted == expression).map(|(_, value)| *value)
    }
}

/// A `for` over a range with both bounds.
pub(super) struct ForRange {
    /// The `for`.
    expression: BodyExpressionId,
    /// Its variable, unless the pattern is `_`.
    pub(super) variable: Option<DeclarationId>,
    /// The two bounds.
    bounds: (BodyExpressionId, BodyExpressionId),
    /// Whether the high bound is counted.
    inclusive: bool,
}

impl Elaboration<'_, '_> {
    /// The arguments of the call `call` as the checker bound them, those left out omitted.
    pub(super) fn call_arguments(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        match (self.state.types.binding(call), &self.state.design.expression_node(call).kind) {
            (Some(slots), _) => slots.iter().flatten().copied().collect(),
            (None, BodyExpressionKind::Call { arguments, .. }) => arguments.iter().map(|argument| argument.value).collect(),
            (None, _) => Vec::new(),
        }
    }

    /// The declaration the path `expression` stands for; `None` for any other expression.
    pub(super) fn declaration_of_path(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expression).kind else { return None };
        match self.state.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }

    /// The `for`s over a range with both bounds whose bodies hold `expression`, outermost first.
    pub(super) fn ranges_around(&self, expression: BodyExpressionId) -> Vec<ForRange> {
        let design = self.state.design;
        let mut ranges = Vec::new();
        let mut at = expression;
        while let Some(around) = design.parent_expression(at) {
            // the range of a loop is read outside its body
            if let BodyExpressionKind::For { iter, .. } = &design.expression_node(around).kind
                && *iter != at
            {
                ranges.extend(self.for_range(around));
            }
            at = around;
        }
        ranges.reverse();
        ranges
    }

    /// The loop `expression` when it is a `for` over a range with both bounds.
    pub(super) fn for_range(&self, expression: BodyExpressionId) -> Option<ForRange> {
        let design = self.state.design;
        let BodyExpressionKind::For { pattern, iter, .. } = &design.expression_node(expression).kind else { return None };
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = &design.expression_node(self.peel_parentheses(*iter)).kind else { return None };
        let variable = match &design.pattern_node(*pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(*binding),
            _ => None,
        };
        Some(ForRange { expression, variable, bounds: (*low, *high), inclusive: *inclusive })
    }

    /// The iterations of the loops around `expression`, in order, a loop `pass` counts taken as it counts it, the
    /// bounds read over the params `params`. `None` when a bound does not fold, or the loop is longer than one that unrolls.
    pub(super) fn passes_around(&mut self, expression: BodyExpressionId, pass: &LoopPass, params: &Bindings) -> Option<Vec<LoopPass>> {
        let mut passes = vec![LoopPass::default()];
        for around in self.ranges_around(expression) {
            let mut inner = Vec::new();
            for outer in &passes {
                match pass.count_of(around.expression) {
                    Some(value) => inner.push(outer.entering(&around, value)),
                    None => inner.extend(self.trips(&around, outer, params)?.map(|value| outer.entering(&around, value))),
                }
            }
            passes = inner;
        }
        Some(passes)
    }

    /// The values the loop `around` counts in the iteration `pass` of the loops around it.
    fn trips(&mut self, around: &ForRange, pass: &LoopPass, params: &Bindings) -> Option<Range<i128>> {
        let bindings = pass.over(params);
        let mut bound = |bound| match self.state.constants.value(bound, &bindings) {
            Ok(TypeConstant::Integer(value)) => Some(value),
            _ => None,
        };
        let (first, last) = (bound(around.bounds.0)?, bound(around.bounds.1)?);
        let end = if around.inclusive { last + 1 } else { last };
        (end - first <= super::unroll::TRIPS).then_some(first..end)
    }
}
