//! The iterations of the `for` loops around a place of an `analog` block: a place written once in a loop that unrolls stands for one
//! place in each iteration, where the loop variables are constants. What is asked of the source before the loops are unrolled (which
//! element a contribution defines, which branch a flow read names) is asked of each iteration.

use piperine_ir::TypeConstant;

use crate::elaboration::constants::Bindings;
use crate::pom::{BodyExpressionId, DeclarationId};

/// The iteration a loop is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) struct LoopCount {
    /// How many iterations of the loop ran before it.
    pub(in crate::elaboration) ordinal: usize,
    /// The integer of the range it counts.
    pub(in crate::elaboration) value: TypeConstant,
}

/// One iteration of the `for` loops around a place.
#[derive(Debug, Clone, Default)]
pub(in crate::elaboration) struct LoopPass {
    /// Each loop, outermost first, with its iteration.
    pub(in crate::elaboration) counts: Vec<(BodyExpressionId, LoopCount)>,
    /// The loop variables, bound.
    pub(in crate::elaboration) variables: Bindings,
}

impl LoopPass {
    /// The params `params` and the loop variables of this iteration.
    pub(in crate::elaboration) fn over(&self, params: &Bindings) -> Bindings {
        params.overlaid(&self.variables)
    }

    /// Whether `name` is a loop variable of this iteration.
    pub(in crate::elaboration) fn binds(&self, name: DeclarationId) -> bool {
        self.variables.get(name).is_some()
    }

    /// This iteration and, inside it, the iteration `count` of `around`.
    pub(in crate::elaboration) fn entering(&self, around: &ForRange, count: LoopCount) -> LoopPass {
        let mut inner = self.clone();
        inner.counts.push((around.expression, count));
        if let Some(variable) = around.variable {
            inner.variables.bind(variable, count.value);
        }
        inner
    }

    /// The iteration the loop `expression` is in here.
    pub(in crate::elaboration) fn count_of(&self, expression: BodyExpressionId) -> Option<LoopCount> {
        self.counts.iter().find(|(counted, _)| *counted == expression).map(|(_, count)| *count)
    }

    /// Whether the loops of `outer` count here what they count there.
    pub(in crate::elaboration) fn is_within(&self, outer: &LoopPass) -> bool {
        outer.counts.iter().all(|(expression, count)| self.count_of(*expression) == Some(*count))
    }

    /// Whether `unrolled`, the loop variables where code is lowered, are those of this iteration.
    pub(in crate::elaboration) fn holds_in(&self, unrolled: &Bindings) -> bool {
        self.variables.constants().all(|(variable, value)| unrolled.get(variable) == Some(value))
    }

    /// Whether this iteration is one of the loops as `unrolled` holds them: each of its variables counts there what it counts here, or
    /// is not bound there.
    pub(in crate::elaboration) fn agrees_with(&self, unrolled: &Bindings) -> bool {
        self.variables.constants().all(|(variable, value)| unrolled.get(variable).is_none_or(|bound| bound == value))
    }

    /// How a place in this iteration and one in `other` stand by the loops around both: `Less` when an earlier iteration of one of
    /// them holds this place, `Equal` when the same iteration holds both.
    pub(in crate::elaboration) fn order(&self, other: &LoopPass) -> std::cmp::Ordering {
        let shared = self.counts.iter().zip(&other.counts).take_while(|((mine, _), (theirs, _))| mine == theirs);
        shared.map(|((_, mine), (_, theirs))| mine.ordinal.cmp(&theirs.ordinal)).find(|order| order.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
    }
}

/// A `for` over a range with both bounds.
pub(in crate::elaboration) struct ForRange {
    /// The `for`.
    pub(in crate::elaboration) expression: BodyExpressionId,
    /// Its variable, unless the pattern is `_` or the body assigns it, which leaves it no constant of the iteration.
    pub(in crate::elaboration) variable: Option<DeclarationId>,
    /// The two bounds.
    pub(in crate::elaboration) bounds: (BodyExpressionId, BodyExpressionId),
    /// Whether the high bound is counted.
    pub(in crate::elaboration) inclusive: bool,
}
