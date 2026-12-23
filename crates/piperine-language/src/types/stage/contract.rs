//! The contract of an intrinsic item (Part I §3 rule 10, Part VII §22.8): what its `#[stage]` declarations say and nothing
//! else. The stage of its result is the one `#[stage(S)]` on the item writes, and an item without it has the latest stage of
//! its arguments; each parameter's own `#[stage(S)]` is the limit its argument may not exceed, never a stage of the result.
//! No rule is read from the namespace that declares the item.

use crate::pom::{DeclarationId, DeclarationKind, Design};

use super::Stage;

/// Where a core primitive may stand, as far as its own stage says (§14, Appendix B.2.1): a stopgap read of the declared
/// result stage until each row of the table judges its own position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementClass {
    /// A result no later than `discrete`: constant during an analysis, allowed where a run evaluates a value.
    Constant,
    /// A function whose result reads the solve: continuous and solve-reading.
    Solve,
    /// A result of stage `linearized`: allowed wherever the module computes a run-time value, a reaction excepted (§14.2.1).
    Analog,
    /// A module whose result reads the solve: placed where instances go and an `analog` block reads them.
    Structure,
}

/// The stage contract of one declaration of `std`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageContract {
    /// The stage `#[stage(S)]` on the item gives its result; `None` when it writes none.
    result: Option<Stage>,
    /// Whether the item is a module (placed) and not a function (called).
    is_module: bool,
    /// The limit each parameter or port with a `#[stage(S)]` writes, in declaration order.
    limits: Vec<(DeclarationId, Stage)>,
}

impl StageContract {
    /// The contract `declaration` writes: its result stage and the limit of each of its parameters.
    pub fn of(design: &Design, declaration: DeclarationId) -> StageContract {
        let data = design.declaration_data(declaration);
        let limits = data.children.iter().filter_map(|child| Stage::declared_by(design, *child).map(|limit| (*child, limit))).collect();
        StageContract { result: Stage::declared_by(design, declaration), is_module: matches!(data.kind, DeclarationKind::Module(_)), limits }
    }

    /// The stage of the result, `None` when the item writes none and the result has the latest stage of its arguments.
    pub fn result(&self) -> Option<Stage> {
        self.result
    }

    /// The latest stage the argument of `parameter` may have; `None` when its declaration writes no limit.
    pub fn limit(&self, parameter: DeclarationId) -> Option<Stage> {
        self.limits.iter().find(|(declared, _)| *declared == parameter).map(|(_, limit)| *limit)
    }

    /// Where a call or a placement of the item may stand, derived from its result stage alone.
    pub fn placement(&self) -> PlacementClass {
        match self.result {
            Some(Stage::Linearized) => PlacementClass::Analog,
            Some(stage) if stage.reads_the_solve() && self.is_module => PlacementClass::Structure,
            Some(stage) if stage.reads_the_solve() => PlacementClass::Solve,
            _ => PlacementClass::Constant,
        }
    }
}
