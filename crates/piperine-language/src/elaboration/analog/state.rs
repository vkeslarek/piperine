//! The state of analog lowering (§14): [`AnalogSites`], what a run keeps across the analog blocks it lowers, and
//! [`AnalogScope`], the branch and site context of the analog code being lowered.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Condition, ExpressionId as LoweredExpr, NatureId, AnalogSite, StatementId as LoweredStmt, Terminal};

use super::branches::BranchTable;
use super::inflow::Ammeter;
use super::selectors::ContributionRecord;
use super::site_shadow::SiteCall;
use super::unroll::Expansion;
use crate::pom::{DeclarationId, BodyExpressionId};
use crate::elaboration::structure::reach::analog_slice::AnalogSlice;
use crate::elaboration::structure::reach::point_values::BlockPoint;

/// What one run keeps of the analog code of every body: the IR natures, the ammeter branches, and what unrolling has
/// learnt of loops.
#[derive(Default)]
pub(in crate::elaboration) struct AnalogSites {
    /// The IR nature of each reached nature declaration (`nature.rs`).
    pub(in crate::elaboration) natures: BTreeMap<DeclarationId, NatureId>,
    /// The ammeters of the body being lowered, one per port whose `inflow()` is read (`inflow.rs`).
    pub(in crate::elaboration) ammeters: Vec<Ammeter>,
    /// The statements that hold the potential of those ammeters at 0, until the head of the body's `analog` code takes them.
    pub(in crate::elaboration) ammeter_statements: Vec<LoweredStmt>,
    /// The placements inside a loop, by module (`unroll.rs`).
    pub(in crate::elaboration) looped: BTreeMap<DeclarationId, BTreeSet<BodyExpressionId>>,
    /// The analog intrinsics each function reaches, asked often and answered once (`intrinsic_reach.rs`).
    pub(in crate::elaboration) reaches: std::cell::RefCell<BTreeMap<DeclarationId, crate::elaboration::elaborator::IntrinsicReach>>,
    /// The calls of the sites lowered where they stand and not hoisted yet, each with the site it is (`site_shadow.rs`).
    pub(in crate::elaboration) marked_sites: BTreeMap<LoweredExpr, SiteCall>,
    /// The `ddx` calls the code being lowered holds, which no pass has differentiated yet (`partial.rs`).
    pub(in crate::elaboration) undifferentiated: Vec<UndifferentiatedCall>,
    /// Every `ddx` lowered. The pass puts the derivative at the id of the call, so each is still a result of stage `linearized` after it,
    /// a derivative that is a constant included (§14.2.1).
    pub(in crate::elaboration) derivatives: BTreeSet<LoweredExpr>,
    /// Whether the code being lowered computes the value of a signal again: it places no source and caps no step
    /// (`reach/signal_copies.rs`).
    pub(in crate::elaboration) copies_a_signal: bool,
    /// The nature of the nodes of the published `let`s, once one is in the IR (`reach/published_lets.rs`).
    pub(in crate::elaboration) published_nature: Option<piperine_ir::NatureId>,
    /// The frame of the module each probe lowered was read by, in a body of several frames (`instance_results.rs`).
    pub(in crate::elaboration) probe_readers: BTreeMap<LoweredExpr, usize>,
}

/// The signal whose value a copy of the code that contributes it computes, and what was lowered of it so far.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct SignalCopy {
    /// The node of the signal.
    pub(in crate::elaboration) node: u32,
    /// The mutable local that takes the value.
    pub(in crate::elaboration) local: u32,
    /// How many contributions to the potential of the node were met.
    pub(in crate::elaboration) contributions: usize,
    /// Whether each of them gives the potential of the node against the reference.
    pub(in crate::elaboration) is_whole_potential: bool,
}

/// A `ddx` call lowered to an `Expression::Ddx` the pass over the body has not replaced yet (`partial.rs`).
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct UndifferentiatedCall {
    /// The expression.
    pub(in crate::elaboration) derivative: LoweredExpr,
    /// The file of the call.
    pub(in crate::elaboration) file: crate::pom::FileId,
    /// Where the call stands.
    pub(in crate::elaboration) span: crate::msl::Span,
}

/// The branch and site context of the analog code being lowered: the `limit`, `ac_stim` and `bound_step` sites, the
/// branches and contributions, the arms the code sits in, and how a value a primitive evaluates on its own is read.
#[derive(Default)]
pub(in crate::elaboration) struct AnalogScope {
    /// The `limit` sites met so far.
    pub(in crate::elaboration) limits: Vec<AnalogSite>,
    /// The `ac_stim` sites met so far.
    pub(in crate::elaboration) stimuli: Vec<AnalogSite>,
    /// The branches the contributions name, in order of first contribution, each with the instance that owns it (`branches.rs`).
    pub(in crate::elaboration) branches: BranchTable,
    /// The name the `let` being lowered gives the `limit` call that is its whole initializer.
    pub(in crate::elaboration) limit_name: Option<(BodyExpressionId, String)>,
    /// The named `let`s at the top level of the `analog` blocks met so far, for the host (`observables.rs`).
    pub(in crate::elaboration) observables: Vec<piperine_ir::Observable>,
    /// The body `let`s the `analog` blocks bound once, each with the local of the block that holds it (`bound_lets.rs`): the
    /// operating-point variable of such a `let` reads that local, as an `analog` `let`'s does (`observables.rs`).
    pub(in crate::elaboration) bound_body_lets: BTreeMap<DeclarationId, u32>,
    /// The statements left out of the `analog` block being lowered for a parent's read of its `let`s (`analog_slice.rs`).
    pub(in crate::elaboration) slice: Option<std::rc::Rc<AnalogSlice>>,
    /// Where the lowering of the block ends, when it is lowered for the value a name holds at a point of it (`reach/point_values.rs`).
    pub(in crate::elaboration) point: Option<BlockPoint>,
    /// The statements that run ahead of the block's own: those that compute the children's `analog` `let`s it reads (`analog_reads.rs`), and
    /// the start of each flow sum nothing adds to (`branch_flows.rs`).
    pub(in crate::elaboration) prelude: Vec<LoweredStmt>,
    /// The signal whose value the statements being lowered compute again, and what they gave it so far (`reach/signal_copies.rs`).
    pub(in crate::elaboration) copy: Option<SignalCopy>,
    /// The local that holds each child's `analog` `let` the block read, by the child's frame and the binding.
    pub(in crate::elaboration) reached_lets: BTreeMap<(usize, DeclarationId), u32>,
    /// The initializers of the `let`s written directly in the `analog` block being lowered: the ones listed as observables.
    pub(in crate::elaboration) top_level_initializers: BTreeSet<BodyExpressionId>,
    /// The parameters and `let`s of the `fn` being expanded in the argument of an event, each the lowered expression it holds
    /// (`expansion.rs`).
    pub(in crate::elaboration) values: BTreeMap<DeclarationId, LoweredExpr>,
    /// Whether the code being lowered reads `freq()` from the solve (§14.4.4): the analog block
    /// and the functions it calls (a function's `freq_` is the caller's; a reaction reads 0). An
    /// `emit` there is a trace (`records.rs`).
    pub(in crate::elaboration) in_analog_code: bool,
    /// The `bound_step` statements met so far: the next one's site.
    pub(in crate::elaboration) bounds: u32,
    /// The conditions of the arms the code being lowered sits in, outermost first: the selector
    /// of a contribution (§11), read off the same structure `Body::contributions` reads.
    pub(in crate::elaboration) conditions: Vec<Condition>,
    /// The body `let`s that bind a bare `ddt` call and are read only as whole addends.
    pub(in crate::elaboration) addend_lets: BTreeSet<DeclarationId>,
    /// The branches the body merges (`structural.rs`): contributions to them are not lowered.
    pub(in crate::elaboration) merged: Vec<(Terminal, Terminal)>,
    /// Every contribution lowered so far, for `selectors.rs` to decide the branch kinds.
    pub(in crate::elaboration) contributions: Vec<ContributionRecord>,
    /// Whether the code being lowered is a statement of an `analog` block, not a function's body. The analog side reads
    /// constant elements of an array of carriers only, each through its mirror (`elements.rs`), so an array read whole
    /// or at a run-time element is read there as the array of its elements.
    pub(in crate::elaboration) in_analog_block: bool,
    /// The branches the module gives no potential contribution and reads the flow of: each is summed by a local of the
    /// block that every flow contribution adds to (`branch_flows.rs`).
    pub(in crate::elaboration) flow_sums: Vec<FlowSum>,
    /// The recursive calls being expanded, outermost first (`unroll.rs`).
    pub(in crate::elaboration) expanding: Vec<Expansion>,
}

/// The flow of a branch the module gives no potential contribution, kept as a local that the contributions to the branch
/// add to where they stand (§11 rule 1).
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct FlowSum {
    /// The frame of the module that reads the flow, which owns the branch: the sum is of its own contributions.
    pub(in crate::elaboration) frame: usize,
    /// The terminals of the branch as the first read names them.
    pub(in crate::elaboration) plus: Terminal,
    /// The second terminal of the branch.
    pub(in crate::elaboration) minus: Terminal,
    /// The mutable local that holds the sum.
    pub(in crate::elaboration) local: u32,
}
