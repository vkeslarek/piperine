//! The state of analog lowering (§14): [`AnalogSites`], what a run keeps across the analog blocks it lowers, and
//! [`AnalogScope`], the branch and site context of the analog code being lowered. Both go to `elab/analog/` with the
//! methods that read them.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Condition, ExpressionId as LoweredExpr, NatureId, AnalogSite, StatementId as LoweredStmt, Terminal};

use super::node_choice::NodeOperand;
use super::branches::BranchTable;
use super::selectors::{ArmCondition, ContributionRecord};
use super::unroll::{CallCycles, Expansion};
use crate::pom::{DeclarationId, BodyExpressionId};
use crate::elaboration::structure::reach::analog_slice::AnalogSlice;

/// What one run keeps of the analog code of every body: the IR natures, the ammeter branches, and what unrolling has
/// learnt of loops and call cycles.
#[derive(Default)]
pub(in crate::elaboration) struct AnalogSites {
    /// The IR nature of each reached nature declaration (`nature.rs`).
    pub(in crate::elaboration) natures: BTreeMap<DeclarationId, NatureId>,
    /// The ammeter branch of each port whose `inflow()` the body being lowered reads (`inflow.rs`).
    pub(in crate::elaboration) ammeters: BTreeMap<DeclarationId, u32>,
    /// The placements inside a loop, by module (`unroll.rs`).
    pub(in crate::elaboration) looped: BTreeMap<DeclarationId, BTreeSet<BodyExpressionId>>,
    /// The functions on a call cycle (`unroll.rs`).
    pub(in crate::elaboration) cycles: CallCycles,
    /// The analog intrinsics each function reaches, asked often and answered once (`intrinsic_reach.rs`).
    pub(in crate::elaboration) reaches: std::cell::RefCell<BTreeMap<DeclarationId, crate::elaboration::elaborator::IntrinsicReach>>,
    /// For a `limit` node bound to a `let`, the expression its argument is where no local is readable: what a `ddx` reads
    /// the derivative of in place of the argument, which may read a local of the `analog` block (`results.rs`).
    pub(in crate::elaboration) limit_tangents: BTreeMap<LoweredExpr, LoweredExpr>,
    /// The branch each `Limit` node bounds the potential of, as the call that made it names it (`results.rs`).
    pub(in crate::elaboration) limited_branches: BTreeMap<LoweredExpr, LimitedBranch>,
    /// The reads of a flow sum made where code stands alone, each a pending the end of the module's `analog` code patches
    /// into the sum of the contributions as the code that stands alone reads them (`branch_flows.rs`).
    pub(in crate::elaboration) flow_reads: Vec<FlowRead>,
    /// The contributions to a branch whose flow sum is read where code stands alone, each as that code reads it.
    pub(in crate::elaboration) flow_terms: Vec<FlowTerm>,
    /// The branches whose flow the module reads inside the input of a primitive that evaluates it where code stands alone.
    pub(in crate::elaboration) standalone_flows: Vec<(Terminal, Terminal)>,
    /// The reads of a flow unknown the body being lowered wrote in an instance that stands for several copies, each with their
    /// number: the read is the flow of one copy once the body is whole (`multiplicity.rs`).
    pub(in crate::elaboration) branch_flows_read: Vec<(LoweredExpr, LoweredExpr)>,
}

/// A `limit` call as it is met: the call, and the calls whose expansion holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) struct LimitCall {
    /// The calls being expanded where they stand, outermost first.
    pub(in crate::elaboration) within: Vec<BodyExpressionId>,
    /// The `limit` call.
    pub(in crate::elaboration) call: BodyExpressionId,
}

/// The branch a `Limit` node bounds the potential of.
#[derive(Clone)]
pub(in crate::elaboration) struct LimitedBranch {
    /// The `limit` call.
    pub(in crate::elaboration) call: BodyExpressionId,
    /// The nodes it names, which read the same where the node is read again.
    pub(in crate::elaboration) operands: Vec<NodeOperand>,
}

/// A read of a flow sum where code stands alone: the pending expression and the branch it reads.
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct FlowRead {
    /// The expression the sum is patched into.
    pub(in crate::elaboration) pending: LoweredExpr,
    /// The frame of the module that writes the read, which owns the branch.
    pub(in crate::elaboration) frame: usize,
    /// The branch as the read names it.
    pub(in crate::elaboration) plus: Terminal,
    /// The second terminal of the read.
    pub(in crate::elaboration) minus: Terminal,
    /// Where the read stands, for the cycle diagnostic.
    pub(in crate::elaboration) span: crate::msl::Span,
    /// The file of that span.
    pub(in crate::elaboration) file: crate::pom::FileId,
}

/// A contribution to a branch whose flow sum is read where code stands alone.
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct FlowTerm {
    /// The frame of the module that writes the contribution, which owns the branch.
    pub(in crate::elaboration) frame: usize,
    /// The branch as the contribution names it.
    pub(in crate::elaboration) plus: Terminal,
    /// The second terminal of the contribution.
    pub(in crate::elaboration) minus: Terminal,
    /// What the contribution adds, under the conditions it sits in; `None` when it does not lower where code stands alone.
    pub(in crate::elaboration) term: Option<LoweredExpr>,
}

/// The branch and site context of the analog code being lowered: the `limit`, `ac_stim` and `bound_step` sites, the
/// branches and contributions, the arms the code sits in, and how a value a primitive evaluates on its own is read.
#[derive(Default)]
pub(in crate::elaboration) struct AnalogScope {
    /// Whether a read of a flow sum is a pending patched at the end of the `analog` code: set where code stands alone.
    pub(in crate::elaboration) flow_reads_pending: bool,
    /// The `limit` sites met so far.
    pub(in crate::elaboration) limits: Vec<AnalogSite>,
    /// The `ac_stim` sites met so far.
    pub(in crate::elaboration) stimuli: Vec<AnalogSite>,
    /// The branches the contributions name, in order of first contribution, each with the instance that owns it (`branches.rs`).
    pub(in crate::elaboration) branches: BranchTable,
    /// How many closure bodies and `Option` method bodies the code being lowered sits in: a
    /// `limit`, `ac_stim` or `bound_step` there is refused (the conditions of `if` and `match` arms
    /// are `guards`).
    pub(in crate::elaboration) nesting: u32,
    /// The source form of the conditions of the arms the code sits in, outermost first: what a
    /// guarded site lowers standalone (`selectors.rs`).
    pub(in crate::elaboration) guards: Vec<ArmCondition>,
    /// The `bound_step` statements met under a condition or in a nested block, moved to the top of
    /// the analog block (`analog.rs`).
    pub(in crate::elaboration) hoisted_steps: Vec<LoweredStmt>,
    /// Plain blocks entered below the analog block's own statement list: a contribution there
    /// is not a top-level statement (Part IV §10 rule 8 makes it legal; M1 refuses it).
    pub(in crate::elaboration) block_depth: u32,
    /// The name the `let` being lowered gives the `limit` call that is its whole initializer.
    pub(in crate::elaboration) limit_name: Option<(BodyExpressionId, String)>,
    /// The named `let`s at the top level of the `analog` blocks met so far, for the host (`observables.rs`).
    pub(in crate::elaboration) observables: Vec<piperine_ir::Observable>,
    /// The body `let`s the `analog` blocks bound once, each with the local of the block that holds it (`bound_lets.rs`): the
    /// operating-point variable of such a `let` reads that local, as an `analog` `let`'s does (`observables.rs`).
    pub(in crate::elaboration) bound_body_lets: BTreeMap<DeclarationId, u32>,
    /// The statements left out of the `analog` block being lowered for a parent's read of its `let`s (`analog_slice.rs`).
    pub(in crate::elaboration) slice: Option<std::rc::Rc<AnalogSlice>>,
    /// The statements that compute the children's `analog` `let`s the block reads, which run ahead of its own (`analog_reads.rs`).
    pub(in crate::elaboration) prelude: Vec<LoweredStmt>,
    /// What each child's `analog` `let` the block read is held as, by the child's frame and the binding.
    pub(in crate::elaboration) reached_lets: BTreeMap<(usize, DeclarationId), LoweredExpr>,
    /// The initializers of the `let`s written directly in the `analog` block being lowered: the ones listed as observables.
    pub(in crate::elaboration) top_level_initializers: BTreeSet<BodyExpressionId>,
    /// The `let`s bound to the result of a `limit`, each the lowered expression it holds: a read of one in code that
    /// stands alone (a `ddx` value) is that expression, so the result is one named value and one site.
    pub(in crate::elaboration) limit_results: BTreeMap<DeclarationId, LoweredExpr>,
    /// The `Limit` node each `limit` call lowered in the `analog` block made: code that reads the values of the block where
    /// no site is made (`read_limit_sites`) reads the node, so a value is the limited one and a site is one node.
    pub(in crate::elaboration) limit_calls: BTreeMap<LimitCall, LoweredExpr>,
    /// The calls of functions and closures whose bodies are being lowered where they stand, outermost first: a `limit` written
    /// in one of these bodies makes a site for each of them.
    pub(in crate::elaboration) expanded_calls: Vec<BodyExpressionId>,
    /// Code that reads the `limit` sites of the `analog` block (the value a `let` holds after an assignment): a `limit` call
    /// the block lowered is its node, one it did not is its argument.
    pub(in crate::elaboration) read_limit_sites: bool,
    /// The input and the seed of a guarded `limit`, which stand alone: a `limit` call the block already lowered (the one
    /// a `let` they read binds) is its node, one they write themselves makes its site.
    pub(in crate::elaboration) read_made_sites: bool,
    /// Code a core primitive evaluates at a converged solution (a `noise` density, a `delay` input): a `limit` there is
    /// its argument, since limiting changes no iterate that has stopped moving (§14.7.4).
    pub(in crate::elaboration) at_solution: bool,
    /// Code a primitive evaluates on its own, outside every statement of the `analog` block (a `noise` density, a
    /// `delay` input, a `ddt` state): an `ac_stim` read there is also a statement of the block, which is where the
    /// stimulus site is written (`analog.rs`).
    pub(in crate::elaboration) value_input: bool,
    /// Code that is differentiated symbolically (a `ddx` value): a `fn` called there is expanded where it stands
    /// (`expansion.rs`), not called.
    pub(in crate::elaboration) differentiated: bool,
    /// The branches whose flow a differentiated value reads as a leaf though the module gives them no potential
    /// contribution (`analog.rs`): the derivative may not read their value.
    pub(in crate::elaboration) flow_leaves: Vec<u32>,
    /// The parameters and `let`s of the `fn` being expanded in a differentiated value, each the lowered expression it holds
    /// (`expansion.rs`).
    pub(in crate::elaboration) values: BTreeMap<DeclarationId, LoweredExpr>,
    /// The forks the `fn` being expanded has made so far (`symbolic.rs`).
    pub(in crate::elaboration) forks: u32,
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
    /// Code whose calls are expanded where they stand because the body being expanded differentiates: a value `ddx` may
    /// read holds no local (`expansion.rs`).
    pub(in crate::elaboration) symbolic_calls: bool,
    /// The call the expansion has no reading of, being lowered as a call is (`expansion.rs`).
    pub(in crate::elaboration) kept_call: Option<BodyExpressionId>,
    /// What the value of the body being expanded is (`symbolic.rs`).
    pub(in crate::elaboration) result_shape: super::symbolic::ResultShape,
    /// The conditions the code being expanded runs under that no arm of the `analog` block holds: a `bound_step` there
    /// takes their conjunction as its `when`.
    pub(in crate::elaboration) branch_conditions: Vec<LoweredExpr>,
    /// The value of a body `let` as the host reads it at the accepted solution (§21 rule 5): an `ac_stim` there is 0
    /// (§14.3.1) and a `bound_step` caps no step.
    pub(in crate::elaboration) observed: bool,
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
