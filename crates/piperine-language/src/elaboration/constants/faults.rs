//! Why an expression has no constant value: [`ConstFault`] and the [`FaultExit`] it can carry.

use super::super::value::files::FileFault;
use crate::pom::{DeclarationId, BodyExpressionId};

/// Why an expression has no constant value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstFault {
    /// A read of a param with no binding: the caller says what it is there, a param read in place or a param no value was given
    /// to.
    UnboundParam {
        /// The parameter read.
        expression: BodyExpressionId,
        /// The unbound parameter declaration.
        param: DeclarationId,
    },
    /// Something only a run can give: a probe, an environment function, a node, a module.
    Dynamic {
        /// The expression requiring a run-time value.
        expression: BodyExpressionId,
        /// A description of the run-time value.
        what: String,
    },
    /// A `const` item with no value (a declaration in a trait): nothing to fold.
    NoValue {
        /// The constant declaration without an initializer.
        declaration: DeclarationId,
    },
    /// A panic of the evaluation (§1 rule 11): an integer division or remainder by zero, a shift
    /// by a negative amount, a `clamp` whose bounds are crossed. `E0104` at elaboration.
    Panic {
        /// The expression whose evaluation panicked.
        expression: BodyExpressionId,
        /// A description of the panic.
        what: String,
    },
    /// The initializer of the `const` item `constant` reads, at `expr`, something only a run gives
    /// (`what`): the `const` is not a const expression (§3.9.2, `E0188`).
    NotConstant {
        /// The expression requiring a run-time value.
        expression: BodyExpressionId,
        /// The constant whose initializer is being folded.
        constant: DeclarationId,
        /// A description of the run-time value.
        what: String,
    },
    /// A `const` read, at `expr`, while its own initializer is being folded: it depends on itself
    /// (§3.9.5, `E0188`, the message naming the chain).
    Cyclic {
        /// The cyclic constant read.
        expression: BodyExpressionId,
        /// The constant already being folded.
        constant: DeclarationId,
        /// The constants from the first demand of `constant` back to it.
        chain: crate::evaluation::DemandChain,
    },
    /// The file an `include_str!` at `expr` names has no text (§20 errors: `E0612`, `E0613`).
    File {
        /// The `include_str!` expression.
        expression: BodyExpressionId,
        /// The file access fault.
        fault: FileFault,
    },
    /// A fault with a diagnostic code of its own: the text `parse_table` or `parse_hex` reads does not fit the type it is read at
    /// (`E0614`) or is not in the format (`E0706`, §22.6.4), `message` naming the source and the row; or an item read through
    /// `Self` that no `impl` writes for the instance's arguments (`E0161`, §3.7.8).
    Coded {
        /// The expression the fault sits on.
        expression: BodyExpressionId,
        /// The diagnostic code.
        code: &'static str,
        /// The diagnostic message.
        message: String,
        /// The label at the expression.
        label: &'static str,
    },
    /// A read of a `let` written in a generation arm the evaluation does not take (§8.2.24, `E0342`): `message` names it.
    Ungenerated {
        /// The read of the ungenerated binding.
        expression: BodyExpressionId,
        /// The diagnostic message naming the binding.
        message: String,
    },
    /// A read of an item of an instance, met while the values of such reads are being found (§8.2.8), whose own is not found yet: the
    /// finder reads it again. Never reaches the lowering of a body.
    Waiting {
        /// The read.
        expression: BodyExpressionId,
    },
    /// An invariant of the evaluator broken at `expression` (a bug in it, not in the model): `P0004` naming `what`.
    Internal {
        /// The expression whose evaluation found the broken invariant.
        expression: BodyExpressionId,
        /// What is broken.
        what: String,
    },
    /// A `break`, `continue` or `return` on its way to the loop or function it leaves; the value it
    /// carries waits in the evaluator. Never reaches a caller of [`ConstEval::value`].
    Leaves {
        /// The expression that leaves the loop or function.
        expression: BodyExpressionId,
        /// The kind of exit.
        exit: FaultExit,
    },
}

/// Which exit a [`ConstFault::Leaves`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultExit {
    /// `break`, with or without a value.
    Break,
    /// `continue`.
    Continue,
    /// `return`, with or without a value.
    Return,
}

impl ConstFault {
    /// The code of an expression that has no constant value.
    pub const NO_VALUE: &'static str = "E0104";

    /// The code of an evaluation past a limit of Appendix C.2.
    pub const PAST_A_LIMIT: &'static str = "E0106";

    /// What an `unwrap` of a `None` says (H.4 rule 2), at elaboration and in the run alike.
    pub const UNWRAPPED_NONE: &'static str = "called `Option::unwrap()` on a `None` value";

    /// The panic of the `clamp` `expr` whose bounds are crossed (H.1 rule 3), in the words of the run's.
    pub fn crossed_clamp(expr: BodyExpressionId, low: &str, high: &str) -> ConstFault {
        ConstFault::Panic { expression: expr, what: format!("`clamp` with a lower bound {low} above the upper bound {high}") }
    }

    /// The panic of the `clamp` `expr` of a float, whose bounds are crossed or one of them NaN (H.2 rule 4), in the words of the
    /// run's.
    pub fn crossed_float_clamp(expr: BodyExpressionId, low: &str, high: &str) -> ConstFault {
        ConstFault::Panic { expression: expr, what: format!("`clamp` with a lower bound {low} above the upper bound {high}, or a NaN bound") }
    }

    /// The fault of a value of a type its position does not take, reached at `expr` (`what`): the program is wrong, the check let
    /// it through, and the evaluation says it as the type error it is, `E0180`. A form the evaluator cannot do is never this
    /// fault: it is [`internal`](Self::internal), for the check accepts what the evaluator has a row for.
    pub fn mistyped(expr: BodyExpressionId, what: &str) -> ConstFault {
        let message = format!("{what}: a value of a type its position does not take reaches the evaluation (§1.5)");
        ConstFault::Coded { expression: expr, code: "E0180", message, label: "a value of the wrong type" }
    }

    /// The panic of the evaluation at `expr` (§1 rule 11): `E0104` in a required evaluation, naming `what`.
    pub fn panicked(expr: BodyExpressionId, what: &str) -> ConstFault {
        ConstFault::Panic { expression: expr, what: what.to_string() }
    }

    /// The evaluation at `expr` past a bound of Appendix C.2 (`what`): `E0106`.
    pub fn past_bound(expr: BodyExpressionId, what: &str) -> ConstFault {
        let message = format!("{what}: the evaluation passes a bound of Appendix C.2");
        ConstFault::Coded { expression: expr, code: Self::PAST_A_LIMIT, message, label: "past the bound" }
    }

    /// The code of a placement without end (Appendix C.2).
    const ENDLESS_PLACEMENT: &'static str = "E0341";

    /// The fault of the read `expr` of an instance deeper than the `depth` instances one may be in (Appendix C.2): `E0341`.
    pub(in crate::elaboration) fn endless_placement(expr: BodyExpressionId, depth: usize) -> ConstFault {
        let message = format!("this read is of an instance deeper than {depth} instances (Appendix C.2): a module places itself without end");
        ConstFault::Coded { expression: expr, code: Self::ENDLESS_PLACEMENT, message, label: "recursive placement" }
    }

    /// Whether the fault is that of [`endless_placement`](Self::endless_placement).
    pub(in crate::elaboration) fn is_endless_placement(&self) -> bool {
        matches!(self, ConstFault::Coded { code: Self::ENDLESS_PLACEMENT, .. })
    }

    /// A form the check accepted that the evaluator has no row for (`what`): a defect of the evaluator, `P0004`, never a
    /// refusal of the model.
    pub fn without_row(expr: BodyExpressionId, what: &str) -> ConstFault {
        ConstFault::internal(expr, &format!("the evaluator has no row for {what}"))
    }

    /// The fault of a broken invariant of the evaluator at `expr`: `P0004` naming `what`.
    pub fn internal(expr: BodyExpressionId, what: &str) -> ConstFault {
        ConstFault::Internal { expression: expr, what: what.to_string() }
    }

    /// The expression the fault sits on; none for a `const` item without a value.
    pub fn expression(&self) -> Option<BodyExpressionId> {
        match self {
            ConstFault::UnboundParam { expression: expr, .. } | ConstFault::Dynamic { expression: expr, .. } | ConstFault::Panic { expression: expr, .. } | ConstFault::Cyclic { expression: expr, .. } | ConstFault::NotConstant { expression: expr, .. } | ConstFault::File { expression: expr, .. } | ConstFault::Coded { expression: expr, .. } | ConstFault::Ungenerated { expression: expr, .. } | ConstFault::Waiting { expression: expr } | ConstFault::Leaves { expression: expr, .. } | ConstFault::Internal { expression: expr, .. } => Some(*expr),
            ConstFault::NoValue { .. } => None,
        }
    }
}
