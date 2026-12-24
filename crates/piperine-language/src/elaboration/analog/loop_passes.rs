//! The iterations of the `for` loops around a place of an `analog` block: a place written once in a loop that unrolls stands for one
//! place in each iteration, where the loop variables are constants. What is asked of the source before the loops are unrolled (which
//! element a contribution defines, which branch a flow read names) is asked of each iteration.

use piperine_ir::TypeConstant;

use crate::elaboration::constants::{Bindings, CountedRange};
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId};

/// The iteration a loop is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoopCount {
    /// How many iterations of the loop ran before it.
    ordinal: usize,
    /// The integer of the range it counts.
    value: TypeConstant,
}

/// One iteration of the `for` loops around a place.
#[derive(Debug, Clone, Default)]
pub(super) struct LoopPass {
    /// Each loop, outermost first, with its iteration.
    counts: Vec<(BodyExpressionId, LoopCount)>,
    /// The loop variables, bound.
    variables: Bindings,
}

impl LoopPass {
    /// The params `params` and the loop variables of this iteration.
    pub(super) fn over(&self, params: &Bindings) -> Bindings {
        params.overlaid(&self.variables)
    }

    /// Whether `name` is a loop variable of this iteration.
    pub(super) fn binds(&self, name: DeclarationId) -> bool {
        self.variables.get(name).is_some()
    }

    /// This iteration and, inside it, the iteration `count` of `around`.
    fn entering(&self, around: &ForRange, count: LoopCount) -> LoopPass {
        let mut inner = self.clone();
        inner.counts.push((around.expression, count));
        if let Some(variable) = around.variable {
            inner.variables.bind(variable, count.value);
        }
        inner
    }

    /// The iteration the loop `expression` is in here.
    fn count_of(&self, expression: BodyExpressionId) -> Option<LoopCount> {
        self.counts.iter().find(|(counted, _)| *counted == expression).map(|(_, count)| *count)
    }

    /// Whether the loops of `outer` count here what they count there.
    pub(super) fn is_within(&self, outer: &LoopPass) -> bool {
        outer.counts.iter().all(|(expression, count)| self.count_of(*expression) == Some(*count))
    }

    /// Whether `unrolled`, the loop variables where code is lowered, are those of this iteration.
    pub(super) fn holds_in(&self, unrolled: &Bindings) -> bool {
        self.variables.constants().all(|(variable, value)| unrolled.get(variable) == Some(value))
    }

    /// Whether this iteration is one of the loops as `unrolled` holds them: each of its variables counts there what it counts here, or
    /// is not bound there.
    pub(super) fn agrees_with(&self, unrolled: &Bindings) -> bool {
        self.variables.constants().all(|(variable, value)| unrolled.get(variable).is_none_or(|bound| bound == value))
    }

    /// How a place in this iteration and one in `other` stand by the loops around both: `Less` when an earlier iteration of one of
    /// them holds this place, `Equal` when the same iteration holds both.
    pub(super) fn order(&self, other: &LoopPass) -> std::cmp::Ordering {
        let shared = self.counts.iter().zip(&other.counts).take_while(|((mine, _), (theirs, _))| mine == theirs);
        shared.map(|((_, mine), (_, theirs))| mine.ordinal.cmp(&theirs.ordinal)).find(|order| order.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
    }
}

/// A `for` over a range with both bounds.
pub(super) struct ForRange {
    /// The `for`.
    expression: BodyExpressionId,
    /// Its variable, unless the pattern is `_` or the body assigns it, which leaves it no constant of the iteration.
    pub(super) variable: Option<DeclarationId>,
    /// The two bounds.
    bounds: (BodyExpressionId, BodyExpressionId),
    /// Whether the high bound is counted.
    inclusive: bool,
}

impl Elaboration<'_, '_> {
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
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = &design.expression_node(self.state.design.inside_parentheses(*iter)).kind else { return None };
        let variable = match &design.pattern_node(*pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } if !self.state.types.is_assigned(*binding) => Some(*binding),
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
                    Some(count) => inner.push(outer.entering(&around, count)),
                    None => inner.extend(self.trips(&around, outer, params)?.into_iter().enumerate().map(|(ordinal, value)| outer.entering(&around, LoopCount { ordinal, value }))),
                }
            }
            passes = inner;
        }
        Some(passes)
    }

    /// The values the loop `around` counts in the iteration `pass` of the loops around it.
    fn trips(&mut self, around: &ForRange, pass: &LoopPass, params: &Bindings) -> Option<Vec<TypeConstant>> {
        let bindings = pass.over(params);
        let (low, high) = around.bounds;
        let bounds = (self.state.constants.value(low, &bindings).ok()?, self.state.constants.value(high, &bindings).ok()?);
        match self.state.constants.counted_range(low, bounds, around.inclusive).ok()? {
            CountedRange::Values(values) => Some(values),
            CountedRange::TooMany(_) => None,
        }
    }
}
