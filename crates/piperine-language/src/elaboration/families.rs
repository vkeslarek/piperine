//! The family table of the evaluator's landing (P3, phase 6): per position family, whether the code that lowers it calls
//! [`Evaluator`](crate::evaluation::Evaluator) or the path it replaces. The evaluator lands by position family; each later step
//! of phase 6 flips the row of its family and rewrites the old path (the last step of the phase deletes this table). Until then the table says, in
//! one place, which families the evaluator does not yet reach.
//!
//! The families partition the 24 rows of T1 ([`POSITIONS`](crate::types::POSITIONS)): every row stands in exactly one family.
//! A family on the old path may hold rows whose value code already goes through `Evaluator::residual` (a definition, row 12, and
//! the inputs of a core module, row 20): the row lists them in `through_evaluator`, and what stays on the old path is the
//! lowering of the structure around that code.

/// Whether the lowering of a family calls the evaluator or the path the evaluator replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyLowering {
    /// The lowering of the family still runs on the code the evaluator replaces.
    OldPath,
    /// The lowering of the family calls the evaluator.
    Evaluator,
}

/// A family of positions: the positions of T1 that one lowering handles alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PositionFamily {
    /// A `const`, a length, a const argument, a stream name, an `include_str` argument.
    ConstContexts,
    /// The trip count of a loop whose body places or contributes.
    LoopUnroll,
    /// Definitions and the delay of their `after`.
    Definitions,
    /// Guards and event arguments: the argument of an `in` port and of `at`.
    GuardsAndEventArguments,
    /// The selector of a contribution to a branch.
    Selectors,
    /// The inputs of the core modules and the body `let`s that feed them.
    CoreModuleInputs,
    /// The conditions, ranges and indexes that choose structure, and the connections of carriers.
    Generation,
    /// Bound param values, param defaults, initial values and the `where` of params and signals.
    ParamsAndInitialValues,
    /// The value code of a reaction, the `analog` block and a function body.
    ValueBodies,
}

impl PositionFamily {
    /// Every family, in the order phase 6 lands them.
    pub const ALL: [PositionFamily; 9] = [
        PositionFamily::ConstContexts,
        PositionFamily::LoopUnroll,
        PositionFamily::Definitions,
        PositionFamily::GuardsAndEventArguments,
        PositionFamily::Selectors,
        PositionFamily::CoreModuleInputs,
        PositionFamily::Generation,
        PositionFamily::ParamsAndInitialValues,
        PositionFamily::ValueBodies,
    ];
}

/// One row of the family table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FamilyRow {
    /// The family.
    pub family: PositionFamily,
    /// The numbers of the rows of T1 the family holds.
    pub position_rows: &'static [u8],
    /// Whether the family calls the evaluator.
    pub lowering: FamilyLowering,
    /// The rows of the family whose value code already goes through the evaluator, whatever its own lowering says.
    pub through_evaluator: &'static [u8],
    /// The file, under `src/`, of the path the evaluator replaces; empty for a family that already calls it.
    pub old_path: &'static str,
    /// The task of spec-closure that flips the row.
    pub flipped_by: &'static str,
}

/// The table: one row per family.
#[derive(Debug, Clone, Copy)]
pub struct FamilyTable;

impl FamilyTable {
    /// The rows, in the order of [`PositionFamily::ALL`].
    pub const ROWS: [FamilyRow; 9] = [
        FamilyRow { family: PositionFamily::ConstContexts, position_rows: &[1, 2, 5, 6], through_evaluator: &[], lowering: FamilyLowering::OldPath, old_path: "elaboration/constants/evaluator.rs", flipped_by: "T253" },
        FamilyRow { family: PositionFamily::LoopUnroll, position_rows: &[18], through_evaluator: &[], lowering: FamilyLowering::OldPath, old_path: "elaboration/analog/unroll.rs", flipped_by: "T266" },
        FamilyRow { family: PositionFamily::Definitions, position_rows: &[12], through_evaluator: &[12], lowering: FamilyLowering::OldPath, old_path: "elaboration/digital/drives.rs", flipped_by: "T269" },
        FamilyRow { family: PositionFamily::GuardsAndEventArguments, position_rows: &[13, 14], through_evaluator: &[], lowering: FamilyLowering::OldPath, old_path: "elaboration/digital/events.rs", flipped_by: "T270" },
        FamilyRow { family: PositionFamily::Selectors, position_rows: &[16], through_evaluator: &[], lowering: FamilyLowering::OldPath, old_path: "elaboration/analog/selectors.rs", flipped_by: "T290" },
        FamilyRow { family: PositionFamily::CoreModuleInputs, position_rows: &[15, 19, 20], through_evaluator: &[20], lowering: FamilyLowering::OldPath, old_path: "elaboration/analog/noise.rs", flipped_by: "T291" },
        FamilyRow { family: PositionFamily::Generation, position_rows: &[3, 4, 21], through_evaluator: &[], lowering: FamilyLowering::OldPath, old_path: "elaboration/structure/generation.rs", flipped_by: "T294" },
        FamilyRow { family: PositionFamily::ParamsAndInitialValues, position_rows: &[7, 8, 9, 10, 11, 17], through_evaluator: &[], lowering: FamilyLowering::OldPath, old_path: "elaboration/structure/body.rs", flipped_by: "T295" },
        FamilyRow { family: PositionFamily::ValueBodies, position_rows: &[22, 23, 24], through_evaluator: &[22, 23, 24], lowering: FamilyLowering::Evaluator, old_path: "", flipped_by: "T242" },
    ];
}
