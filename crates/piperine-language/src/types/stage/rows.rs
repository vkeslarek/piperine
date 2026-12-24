//! The rules of the rows of T1 (Appendix B.2.1) that say more than the table's data: the code of a clause of a row chosen by
//! the stage of the excess, and whether a row judges an excess written in place. Each row family is a file of its own under
//! `rows/`, one `mod` line and one entry of `RowRules::ALL` here, so the judge (`judge.rs`) never changes when a row lands.

mod analysis_reads;
mod const_rows;
mod cross_tolerances;
mod continuous_rows;
mod core_inputs;
mod delay_row;
mod discrete_rows;
mod function_bodies;
mod include_str;
mod param_default;
mod param_rows;
mod port_rows;
mod selector_rows;
mod structure_rows;

use super::judge::PositionSite;
use super::Stage;

pub(in crate::types) use const_rows::ConstArguments;
pub(in crate::types) use core_inputs::AnalysisArguments;
pub(in crate::types) use continuous_rows::{ContinuousInputs, MisplacedPlacement, ReactionBody};
pub(in crate::types) use function_bodies::FunctionBodyPositions;
pub(in crate::types) use cross_tolerances::CrossToleranceArguments;
pub(in crate::types) use delay_row::DelayArguments;
pub(super) use delay_row::DelayPresence;

/// What one row family of T1 adds to the judge of a position. A trait, not a table of data, because each family is a file of
/// its own that the judge reads through it; the families land one by one, so it may have a single implementor for a while.
pub(in crate::types) trait RowRule {
    /// The numbers of the rows of T1 the rule speaks for.
    fn rows(&self) -> &'static [u8];

    /// The code of an excess of stage `stage` at `site` when the rule names a clause of the row other than the site's own;
    /// `None` leaves the site's code.
    fn code(&self, _site: &PositionSite, _stage: Stage) -> Option<&'static str> {
        None
    }

    /// Whether the judge reports the stage of what stands at these rows: false for a row whose stage elaboration alone knows.
    fn judges_stage(&self) -> bool {
        true
    }

    /// Whether the judge reports at these rows an excess written in the position itself, and not only one reached through a
    /// call: true once the row's own check where it is typed no longer says it.
    fn judges_written(&self) -> bool {
        false
    }

    /// Whether what reads these positions calls the function values that stand there: a function that emits is then an `emit`
    /// of the position, as it is where a call names it.
    fn calls_content(&self) -> bool {
        false
    }
}

/// The rules of the rows, each row family one entry.
pub(super) struct RowRules;

impl RowRules {
    /// Every rule, in the order the row tasks added them.
    const ALL: &'static [&'static dyn RowRule] = &[&analysis_reads::AnalysisReads, &const_rows::ConstRows, &include_str::IncludePath, &param_default::ParamDefault, &param_rows::ParamRows, &discrete_rows::DiscreteRows, &delay_row::DelayRow, &selector_rows::SelectorRows, &continuous_rows::ContinuousRows, &function_bodies::FunctionBodies, &port_rows::PortRows, &core_inputs::CoreInputs, &cross_tolerances::CrossTolerances, &structure_rows::StructureRows];

    /// The rules that speak for the row numbered `row`.
    pub(super) fn of(row: u8) -> impl Iterator<Item = &'static dyn RowRule> {
        Self::ALL.iter().copied().filter(move |rule| rule.rows().contains(&row))
    }
}
