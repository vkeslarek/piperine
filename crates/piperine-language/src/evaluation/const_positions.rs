//! The const positions (P3.5): the positions of T1 rows 1, 2, 5 and 6, the family the evaluator lowers first. A
//! `const` initializer, an array length or repeat, the bound of a range index, a const generic argument, a discriminant,
//! the `where` of a `fn`, an integer or float width, the stream name of `emit` and the argument of `include_str` admit only
//! `const`, so each is a required position (P3.3): its expression is evaluated to its known value by [`Evaluator::known`]
//! and by nothing else. No position keeps an evaluator of its own, so a form or an Appendix H method legal in a reaction is
//! legal at each of them (an `if`, a block, `checked_add`, `bool::then`, the `f64` methods), with the value a run gives it.
//!
//! The checker asks for a length, a bound, a discriminant, a const argument or a width while it checks (demand order,
//! P3.2); the elaborator asks for a const argument of an instance and the `where` of a `fn`. Both ask
//! [`ConstPosition::evaluate`], naming the position; a `const` item and the text of one are read through
//! [`Evaluator::constant`] and [`Evaluator::constant_text`], the initializer evaluated once.

use crate::elaboration::{Bindings, ConstFault};
use crate::pom::BodyExpressionId;
use crate::types::PositionRow;

use super::{EvaluationEnvironment, Evaluator, KnownValue, PositionClass};

/// A const position: where an expression stands whose value is required at elaboration (T1 rows 1, 2, 5 and 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstPosition {
    /// The initializer of a `const` item.
    ConstInitializer,
    /// The length of an array type or of an array repeat.
    ArrayLength,
    /// A bound of a range index (`a[lo..hi]`).
    RangeIndexBound,
    /// A const generic argument.
    ConstArgument,
    /// The discriminant of an enum variant.
    Discriminant,
    /// The `where` of a `fn`.
    FunctionWhere,
    /// The width of an integer or float type.
    Width,
    /// The stream name of `emit`.
    StreamName,
    /// The argument of `include_str`.
    IncludeStrArgument,
}

impl ConstPosition {
    /// Every const position, in the order of T1.
    pub const ALL: [ConstPosition; 9] = [
        ConstPosition::ConstInitializer,
        ConstPosition::ArrayLength,
        ConstPosition::RangeIndexBound,
        ConstPosition::ConstArgument,
        ConstPosition::Discriminant,
        ConstPosition::FunctionWhere,
        ConstPosition::Width,
        ConstPosition::StreamName,
        ConstPosition::IncludeStrArgument,
    ];

    /// The row of T1 the position stands in: the width is row 2, the stream name row 5, the argument of `include_str` row 6,
    /// every other one row 1.
    pub fn row(self) -> &'static PositionRow {
        match self {
            ConstPosition::Width => PositionRow::numbered(2),
            ConstPosition::StreamName => &PositionRow::STREAM_NAME,
            ConstPosition::IncludeStrArgument => PositionRow::numbered(6),
            _ => PositionRow::numbered(1),
        }
    }

    /// The position as a message names it.
    pub fn described(self) -> &'static str {
        match self {
            ConstPosition::ConstInitializer => "the initializer of a `const`",
            ConstPosition::ArrayLength => "the length of an array",
            ConstPosition::RangeIndexBound => "the bound of a range index",
            ConstPosition::ConstArgument => "a const generic argument",
            ConstPosition::Discriminant => "a discriminant",
            ConstPosition::FunctionWhere => "the `where` of a `fn`",
            ConstPosition::Width => "a width",
            ConstPosition::StreamName => "the stream name of `emit`",
            ConstPosition::IncludeStrArgument => "the argument of `include_str`",
        }
    }

    /// The known value `evaluator` gives `expression` standing at this position, in `environment`: the one evaluation every
    /// const position asks, whatever the form of the expression.
    pub fn evaluate(self, evaluator: &mut Evaluator<'_, '_, '_>, expression: BodyExpressionId, environment: &EvaluationEnvironment) -> Result<KnownValue, ConstFault> {
        debug_assert!(PositionClass::of_row(self.row()).asks_known(), "{} is a required position", self.described());
        evaluator.known(expression, environment)
    }

    /// [`ConstPosition::evaluate`] of `expression` standing in the instance `evaluator` evaluates in now (its generic
    /// arguments), with the params of `bindings`: the elaborator's call.
    pub fn evaluate_here(self, evaluator: &mut Evaluator<'_, '_, '_>, expression: BodyExpressionId, bindings: &Bindings) -> Result<KnownValue, ConstFault> {
        let environment = EvaluationEnvironment::with_bindings(bindings.clone()).substituted(evaluator.engine.substitution().clone());
        self.evaluate(evaluator, expression, &environment)
    }
}

