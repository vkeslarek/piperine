//! Stages (Part I §3, P4.1): when a value is fixed, on one ordered list. Every typed expression has a stage, the latest stage
//! of its parts and of what it names or calls; where a stage comes from is a declaration of `std` (`#[stage(S)]` on an
//! intrinsic item, or on a trait a carrier's nature implements), a param, or a value read through (a `let`, a `const`, a
//! function's body, a module's result). The compiler knows no item by its name or its namespace.
//!
//! Each concern of the stage is a file of its own and adds one `mod` line here: `inference.rs` (the one rule) and
//! `bindings.rs` (the value a binding stands for), `content.rs` (the content stage of an elaboration value) and `contract.rs` (what an intrinsic's `#[stage]` says), `effect.rs` (the one effect, *emits*), `positions.rs` (the table of Appendix B.2.1 as data), `judge.rs` (one code per position), `input_positions.rs` (what a callee's position reads through a value input, judged at the argument), `purity.rs` (the purity of a `resolve` and a continuous result read in a const context, judged at the end), `structural.rs` (the params the † rows make structural) and `recorded_positions.rs` (the positions recorded from a whole call or body).

mod bindings;
mod content;
mod contract;
mod delay_row;
mod effect;
mod environments;
mod fixed_point;
mod held;
mod inference;
mod input_positions;
mod instance_item_read;
mod judge;
mod optional_values;
mod positions;
mod purity;
mod recorded_positions;
mod structural;
mod structural_arguments;
mod structural_sites;

pub(in crate::types) use bindings::BindingValues;
pub(in crate::types) use content::ContentStage;
pub use contract::{PlacementClass, StageContract};
pub(in crate::types) use inference::{StageInference, StageTable};
pub(in crate::types) use judge::{PositionJudge, PositionSites};
pub(in crate::types) use optional_values::{OptionalValue, OptionalValues};
pub(in crate::types) use structural::{InstanceReads, StructuralParams};
pub(in crate::types) use structural_sites::StructuralSites;
pub(in crate::types) use delay_row::DelayArguments;
pub(in crate::types) use recorded_positions::{ContinuousInputs, FunctionBodyPositions, MisplacedPlacement, ReactionBody, StagedArguments};
pub use inference::StageLink;
pub use positions::{Admits, Emits, InstancePlacement, PositionRow, POSITIONS};

use crate::pom::{DeclarationId, Design};

/// When a value is fixed (P4.1). The order of the variants is the language's: a later stage is fixed later, and a position
/// that admits a stage admits every earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// Known at elaboration: a literal, a `const`, a function of them.
    Const,
    /// Fixed once per run: a param.
    Param,
    /// Fixed by the analysis in progress: `temperature()`, `simparam(..)`, `analysis(..)`, `multiplicity()`.
    Analysis,
    /// Changes at discrete events only: a read of a discrete carrier, `prev()`, `others()`.
    Discrete,
    /// Read from the solve at an instant: `now()`, `freq()`, `gmin()`, `last_accepted(..)`.
    Solve,
    /// A continuous quantity: a probe, `ddt`, `delay`, `noise`.
    Continuous,
    /// A continuous quantity with a small-signal linearization: `ddx`, `ac_stim`, `bound_step`.
    Linearized,
}

impl Stage {
    /// Every stage, from the earliest to the latest.
    const ALL: [Stage; 7] = [Stage::Const, Stage::Param, Stage::Analysis, Stage::Discrete, Stage::Solve, Stage::Continuous, Stage::Linearized];

    /// The name `#[stage(S)]` writes for this stage, the variant's name in lower case.
    pub fn spelling(self) -> String {
        format!("{self:?}").to_ascii_lowercase()
    }

    /// The stage a name spells, as `#[stage(S)]` writes it (a variant's name in lower case); `None` for a name that is no
    /// stage.
    pub fn named(name: &str) -> Option<Stage> {
        Self::ALL.into_iter().find(|stage| format!("{stage:?}").eq_ignore_ascii_case(name))
    }

    /// The stage `#[stage(S)]` on the declaration of `std` gives it; `None` when it writes none, or names no stage (the
    /// attribute catalogue reports that form).
    pub fn declared_by(design: &Design, declaration: DeclarationId) -> Option<Stage> {
        design.written_stage(declaration).and_then(Stage::named)
    }

    /// The later of the two stages: the stage of an expression with both as parts.
    pub fn latest(self, other: Stage) -> Stage {
        self.max(other)
    }

    /// Whether a value of this stage reads the solve: `solve`, `continuous` and `linearized` (§8.2).
    pub fn reads_the_solve(self) -> bool {
        self >= Stage::Solve
    }
}
