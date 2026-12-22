//! The class of a position (P3.3): how the evaluator treats an expression, decided by its row of T1 and its stage and never by
//! what the evaluator happens to know. Four classes: required (evaluated to a known value; a panic is `E0104`), conditional
//! (reduced exactly when its stage is `const`), specialised (a call made once per tuple of types, const arguments and leaf sets)
//! and residual (lowered as written, no value substituted).

use crate::types::{Admits, PositionRow, Stage};

/// What stands at a position, as far as its class depends on it: the shape of the expression, never a value it could compute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionContent {
    /// An expression with no shape of its own: the row alone decides.
    Plain,
    /// The condition of an `if` or the scrutinee of a `match`, whose arms make structure when `arms_make_structure` (they
    /// place, contribute or declare an item).
    Condition {
        /// Whether an arm makes structure.
        arms_make_structure: bool,
    },
    /// A call of a function whose signature has an elaboration-value type, as a parameter or as its result, when
    /// `elaboration_value_signature`.
    Call {
        /// Whether the callee's signature has an elaboration-value type.
        elaboration_value_signature: bool,
    },
}

/// How the evaluator treats an expression in a position (P3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionClass {
    /// The position admits only `const`: the expression is evaluated to a known value, and a panic there is `E0104`.
    Required,
    /// The condition of an `if` or `match` whose arm makes structure: reduced exactly when its stage is `const`; later, nothing is
    /// reduced and every arm exists. It asks nothing of its condition and makes no param structural.
    Conditional,
    /// A call of a function with an elaboration-value type in its signature: specialised once per tuple of type arguments, const
    /// arguments and leaf sets, and the memoised specialisation is called.
    Specialised,
    /// Everything else: lowered as written, and a value the evaluator could compute is not substituted for it.
    Residual,
}

impl PositionClass {
    /// The class of the row alone: required when it admits nothing later than `const`, residual otherwise.
    pub fn of_row(row: &PositionRow) -> PositionClass {
        match row.admits {
            Admits::Stage(Stage::Const) => PositionClass::Required,
            _ => PositionClass::Residual,
        }
    }

    /// The class of what stands at `row`: the row decides first, then the shape of the content.
    pub fn of(row: &PositionRow, content: PositionContent) -> PositionClass {
        match (PositionClass::of_row(row), content) {
            (PositionClass::Required, _) => PositionClass::Required,
            (_, PositionContent::Condition { arms_make_structure: true }) => PositionClass::Conditional,
            (_, PositionContent::Call { elaboration_value_signature: true }) => PositionClass::Specialised,
            _ => PositionClass::Residual,
        }
    }

    /// Whether an expression of `stage` in this class is reduced to a value at elaboration.
    pub fn is_reduced_at(self, stage: Stage) -> bool {
        match self {
            PositionClass::Required => true,
            PositionClass::Conditional => stage == Stage::Const,
            PositionClass::Specialised | PositionClass::Residual => false,
        }
    }

    /// Whether the class asks a known value of its expression: only the required class does.
    pub fn asks_known(self) -> bool {
        self == PositionClass::Required
    }

    /// The code of a panic in a position of this class: `E0104` in a required one; none elsewhere, where a panic is the run's
    /// (`E0105`) if the run reaches it.
    pub fn panic_code(self) -> Option<&'static str> {
        self.asks_known().then_some("E0104")
    }
}
