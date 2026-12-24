//! The `Elaboration` methods of `elaboration::analog::loop_passes`.

use crate::elaboration::analog::loop_passes::LoopPass;
use crate::elaboration::analog::loop_passes::LoopCount;
use crate::elaboration::analog::loop_passes::ForRange;
use piperine_ir::TypeConstant;
use crate::elaboration::constants::{Bindings, CountedRange};
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind};

impl Elaboration<'_, '_> {
    /// The `for`s over a range with both bounds whose bodies hold `expression`, outermost first.
    pub(in crate::elaboration) fn ranges_around(&self, expression: BodyExpressionId) -> Vec<ForRange> {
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
    pub(in crate::elaboration) fn for_range(&self, expression: BodyExpressionId) -> Option<ForRange> {
        let design = self.state.design;
        let BodyExpressionKind::For { pattern, iter, .. } = &design.expression_node(expression).kind else { return None };
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = &design.expression_node(self.state.design.inside_parentheses(*iter)).kind else { return None };
        let variable = match &design.pattern_node(*pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } if !self.state.types.is_assigned(*binding) => Some(*binding),
            _ => None,
        };
        Some(ForRange { expression, variable, bounds: (*low, *high), inclusive: *inclusive })
    }

    /// The iterations of the loops around `expression`, in order, a loop `pass` counts taken as it counts it, the
    /// bounds read over the params `params`. `None` when a bound does not fold, or the loop is longer than one that unrolls.
    pub(in crate::elaboration) fn passes_around(&mut self, expression: BodyExpressionId, pass: &LoopPass, params: &Bindings) -> Option<Vec<LoopPass>> {
        let mut passes = vec![LoopPass::default()];
        for around in self.ranges_around(expression) {
            let mut inner = Vec::new();
            for outer in &passes {
                match pass.count_of(around.expression) {
                    Some(count) => inner.push(outer.entering(&around, count)),
                    None => inner.extend(self.trips(&around, outer, params)?.into_iter().enumerate().map(|(ordinal, value)| outer.entering(&around, LoopCount { ordinal, value }))),
                }
            }
            passes = inner;
        }
        Some(passes)
    }

    /// The values the loop `around` counts in the iteration `pass` of the loops around it.
    pub(in crate::elaboration) fn trips(&mut self, around: &ForRange, pass: &LoopPass, params: &Bindings) -> Option<Vec<TypeConstant>> {
        let bindings = pass.over(params);
        let (low, high) = around.bounds;
        let bounds = (self.state.constants.value(low, &bindings).ok()?, self.state.constants.value(high, &bindings).ok()?);
        match self.state.constants.counted_range(low, bounds, around.inclusive).ok()? {
            CountedRange::Values(values) => Some(values),
            CountedRange::TooMany(_) => None,
        }
    }
}
