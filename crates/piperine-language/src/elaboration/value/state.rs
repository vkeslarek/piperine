//! The state of value lowering (§1.5, §3): [`ExpressionTables`], what a run learns of the IR expressions it adds, and
//! [`ValueScope`], what the value code being lowered names. Both go to `elab/value/` with the methods that read them.

use crate::elaboration::analog::node_choice::ChosenOperand;
use crate::elaboration::digital::references::ReferenceSelection;
use std::collections::BTreeMap;

use piperine_ir::{ExpressionId as LoweredExpr, Local, IrOrigin, StatementId as LoweredStmt, TypeConstant, ValueType};

use crate::elaboration::constants::Bindings;
use crate::elaboration::structure::callables::ClosureEnvironment;
use super::control::ValueLoopFrame;
use super::operand_exits::HeldOperand;
use super::exits::Divergences;
use super::returns::{FunctionResult, InlineExit};
use super::types::TypeArena;
use super::bound_lets::NamedValues;
use crate::msl::Span;
use crate::pom::{DeclarationId, BodyExpressionId, FileId};

/// What one run learns of the value code it adds to the IR: the type, continuity and origin of every expression, the
/// expressions that diverge, and the IR type of every struct and enum.
#[derive(Default)]
pub(in crate::elaboration) struct ExpressionTables {
    /// The type of every IR expression added so far, by id.
    pub(in crate::elaboration) expression_types: Vec<ValueType>,
    /// Whether each IR expression added so far has a parent, by id (`Elaboration::own`).
    pub(in crate::elaboration) placed: Vec<bool>,
    /// Whether each IR expression added so far is continuous (part III §8.2), by id.
    pub(in crate::elaboration) expression_continuous: Vec<bool>,
    /// Whether each IR statement added so far reads a continuous value, by id.
    pub(in crate::elaboration) statement_continuous: Vec<bool>,
    /// The origin of every IR expression added so far, by id.
    pub(in crate::elaboration) expression_origins: Vec<IrOrigin>,
    /// The diverging expressions lowered so far (`exits.rs`).
    pub(in crate::elaboration) divergences: Divergences,
    /// The IR type each reached struct and enum has (`types.rs`).
    pub(in crate::elaboration) type_arena: TypeArena,
    /// The expressions found to raise no fault (`bound_lets.rs`, `site_shadow.rs`).
    pub(in crate::elaboration) fault_free: piperine_ir::FaultFree,
    /// The closure groups lowered as enums over their leaves, and their enums (`leaf_values.rs`).
    pub(in crate::elaboration) leaf_values: super::leaf_values::LeafEnumTables,
    /// The function types whose values are held as a number (`numbered_types.rs`).
    pub(in crate::elaboration) numbered_types: super::numbered_types::NumberedFunctionTypes,
}

/// One loop of an `analog` block that is unrolled, as the code of its body sees it (`unroll.rs`): its iterations are lowered one by
/// one, so a `break` or a `continue` is decided at elaboration, by a condition that folds.
#[derive(Clone)]
pub(in crate::elaboration) struct UnrolledLoop {
    /// Whether its body writes a `break` or a `continue`.
    pub(in crate::elaboration) may_leave: bool,
    /// `ValueScope::decisions` where the loop began: an exit under more decisions than that is under a condition that did not fold.
    pub(in crate::elaboration) decisions: u32,
    /// How many compiled loops (`ValueScope::loops`) the code sat in where the loop began: the exit is this loop's when no
    /// compiled loop has been opened since.
    pub(in crate::elaboration) loops: usize,
    /// How many conditions of arms (`AnalogScope::conditions`) enclosed the loop where it began.
    pub(in crate::elaboration) conditions: usize,
    /// The `break`s and `continue`s met under a condition that did not fold, in the order they were lowered.
    pub(in crate::elaboration) exits: Vec<RuntimeExit>,
    /// The local a `break` of the loop sets, declared unset before the first iteration; `None` until one is met.
    pub(in crate::elaboration) left: Option<u32>,
    /// The local a `continue` of the iteration being lowered sets, declared unset before it; `None` until one is met.
    pub(in crate::elaboration) skipped: Option<u32>,
    /// The `let` of `left`, placed before the statements of the first iteration.
    pub(in crate::elaboration) opening: Vec<piperine_ir::StatementId>,
    /// The `let` of `skipped`, placed before the statements of the iteration.
    pub(in crate::elaboration) flags: Vec<piperine_ir::StatementId>,
}

impl UnrolledLoop {
    /// The loop that begins where `scope` stands, whose body writes a `break` or a `continue` when `may_leave`.
    pub(in crate::elaboration) fn opened_in(scope: &crate::elaboration::elaborator::ElaboratorScope, may_leave: bool) -> UnrolledLoop {
        UnrolledLoop {
            may_leave,
            decisions: scope.values.decisions,
            loops: scope.values.loops.len(),
            conditions: scope.analog.conditions.len(),
            exits: Vec::new(),
            left: None,
            skipped: None,
            opening: Vec::new(),
            flags: Vec::new(),
        }
    }
}

/// A `break` or a `continue` of an unrolled loop under a condition that is decided in the run: the code after it, in the iteration and
/// for a `break` in every later one, is lowered in the arm where the exit did not happen.
#[derive(Clone)]
pub(in crate::elaboration) struct RuntimeExit {
    /// The `bool` local the exit sets where it stands.
    pub(in crate::elaboration) flag: u32,
    /// Which exit it is.
    pub(in crate::elaboration) exit: UnrolledExit,
    /// Where the exit is written.
    pub(in crate::elaboration) origin: piperine_ir::IrOrigin,
}

/// How the body of an unrolled loop was left before its end.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum UnrolledExit {
    /// A `break`: no iteration follows.
    Break,
    /// A `continue`: the next iteration follows.
    Continue,
}

/// A call written in one file of a function or module of another.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct OuterCall {
    /// The file the call is written in.
    pub(in crate::elaboration) file: FileId,
    /// The call.
    pub(in crate::elaboration) span: Span,
}

/// The file and call site of the caller, restored when the body called is lowered.
pub(in crate::elaboration) struct CallerFile {
    file: FileId,
    called_from: Option<OuterCall>,
}

impl ValueScope {
    /// Lowers from now on the body written in `file` that the call at `span` of the current file reaches. The site kept
    /// is that of the first call that left a file, so a chain of `std` calls keeps the user's.
    pub(in crate::elaboration) fn enter_callee(&mut self, file: FileId, span: Span) -> CallerFile {
        let caller = CallerFile { file: self.file, called_from: self.called_from };
        if file != self.file && self.called_from.is_none() {
            self.called_from = Some(OuterCall { file: self.file, span });
        }
        self.file = file;
        caller
    }

    /// Back to the caller.
    pub(in crate::elaboration) fn leave_callee(&mut self, caller: CallerFile) {
        self.file = caller.file;
        self.called_from = caller.called_from;
    }
}

/// What the value code being lowered names and the control flow it sits in: the owner's file, params and locals, the
/// frame and the constants it reads through, the loops, the `return`s and the temporaries of inlined calls.
pub(in crate::elaboration) struct ValueScope {
    /// The file of the code being lowered.
    pub(in crate::elaboration) file: FileId,
    /// The call that led out of the file it is written in, to the body now in `file`: the user's call of a `std`
    /// function or module (`ValueScope::enter_callee`).
    pub(in crate::elaboration) called_from: Option<OuterCall>,
    /// The row of T1 the code being lowered stands in: what the evaluator reads to know whether an expression there asks a
    /// known value (`Evaluator::residual`).
    pub(in crate::elaboration) position: &'static crate::types::PositionRow,
    /// Param declaration to its index in the body's params.
    pub(in crate::elaboration) params: BTreeMap<DeclarationId, u32>,
    /// The local that holds the param of the body of an index, in code lowered as a function of the params it reads
    /// (`structure/children.rs`); empty in every other code.
    pub(in crate::elaboration) param_locals: BTreeMap<u32, u32>,
    /// The locals the code has declared so far, by index.
    pub(in crate::elaboration) locals: Vec<Local>,
    /// The index in `locals` of each binding the code has declared so far.
    pub(in crate::elaboration) local_index: BTreeMap<DeclarationId, u32>,
    /// The frame whose names the code reads (`StructureTables::frames`): 0, the body's own module.
    pub(in crate::elaboration) frame: usize,
    /// Inside the `where` of a signal: the signal, and the value being committed that its name reads (§5.1.11).
    pub(in crate::elaboration) committed_value: Option<(crate::pom::DeclarationId, LoweredExpr)>,
    /// The values of the key params of the body being lowered (`structural.rs`): a condition that
    /// reads only these and constants is folded.
    pub(in crate::elaboration) keys: Bindings,
    /// The constant each loop variable of the unrolled analog loops the code sits in, and each
    /// parameter of the unrolled recursive calls it sits in, stands for (`unroll.rs`).
    pub(in crate::elaboration) unrolled: Bindings,
    /// The ordinal of the iteration of each unrolled loop of the frame's `analog` blocks the code sits in, outermost first: it names
    /// what the iteration places (`unroll.rs`).
    pub(in crate::elaboration) loop_ordinals: Vec<u64>,
    /// The source expression of each `let` that holds no value of its own and stands for its source: an iterator, a function that
    /// holds a site, an event, and any `let` of code that binds no local (`inline_lets`).
    pub(in crate::elaboration) let_sources: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The initializer of each local a plain `let` bound: a condition that reads the local reads
    /// what it holds (`selectors.rs`).
    pub(in crate::elaboration) local_initializers: BTreeMap<u32, LoweredExpr>,
    /// The names each function or closure that reaches a site was bound among, by the name bound (`intrinsic_reach.rs`).
    pub(in crate::elaboration) callable_environments: BTreeMap<DeclarationId, std::rc::Rc<crate::elaboration::digital::emitting_callables::CapturedNames>>,
    /// The conditions under which each flag of an exit of an unrolled loop is set (`control.rs`): a condition that reads the flag
    /// reads them (`selectors.rs`).
    pub(in crate::elaboration) exit_conditions: BTreeMap<u32, Vec<LoweredExpr>>,
    /// Whether a plain `let` binds no local and stands for its source expression at each read: the argument of an event is an
    /// expression of its own, which has no local to bind one to (§13 rule 4).
    pub(in crate::elaboration) inline_lets: bool,
    /// The loops the code being lowered sits in, innermost last (`control.rs`).
    pub(in crate::elaboration) loops: Vec<ValueLoopFrame>,
    /// What a `return` of the function being lowered gives (`returns.rs`); `None` outside a function
    /// whose body returns early.
    pub(in crate::elaboration) result: Option<FunctionResult>,
    /// The unrolled loops the code being lowered sits in, innermost last (`unroll.rs`).
    pub(in crate::elaboration) unrolled_loops: Vec<UnrolledLoop>,
    /// The exit the innermost unrolled loop's body has taken in the iteration being lowered: the statements after it are not lowered.
    pub(in crate::elaboration) unrolled_exit: Option<UnrolledExit>,
    /// How many `if` and `match` decisions that did not fold the code being lowered sits under.
    pub(in crate::elaboration) decisions: u32,
    /// The `let`s of the temporaries an inlined call that leaves early reads (`returns.rs`), declared
    /// before the statement being lowered so every read sees them bound.
    pub(in crate::elaboration) pending: Vec<LoweredStmt>,
    /// The inlined functions being lowered that leave early, innermost last (`returns.rs`).
    pub(in crate::elaboration) inline_exits: Vec<InlineExit>,
    /// The probe the run-time choice being lowered gives the value of (`node_choice.rs`); `None` elsewhere.
    pub(in crate::elaboration) chosen_operand: Option<ChosenOperand>,
    /// The reference being bound to a carrier the run chooses (`digital/references.rs`); `None` elsewhere.
    pub(in crate::elaboration) reference_selection: Option<ReferenceSelection>,
    /// The body `let`s the root being lowered binds, each once (`bound_lets.rs`).
    pub(in crate::elaboration) named: NamedValues,
    /// The argument being lowered as the payload of the `Option` input of an intrinsic (`optional_inputs.rs`): the value written,
    /// never the `Some` the checker lifted it into (§3.2.3). `None` elsewhere.
    pub(in crate::elaboration) payload: Option<BodyExpressionId>,
    /// What the function values the params hold captured and the run reads (`structure/callables.rs`); in the body of one of them,
    /// what that one captured.
    pub(in crate::elaboration) environment: ClosureEnvironment,
    /// What each operand that ran before the expression that reads it holds (`operand_exits.rs`).
    pub(in crate::elaboration) held: BTreeMap<BodyExpressionId, HeldOperand>,
    /// The number of the function value each name holds that the closure being lowered captured (`callable_params.rs`).
    pub(in crate::elaboration) callables: BTreeMap<DeclarationId, TypeConstant>,
    /// The function values the code holds as a number (`numbered_functions.rs`).
    pub(in crate::elaboration) numbered: super::numbered_functions::NumberedFunctions,
    /// The instance each parameter of a module type stands for in the `count` of an `InstanceMultiplicity` being lowered
    /// (`analog/multiplicity.rs`): its `self`, whose params the body holds as values of the run.
    pub(in crate::elaboration) receivers: BTreeMap<DeclarationId, crate::elaboration::structure::multipliers::InstanceReceiver>,
}

impl ValueScope {
    /// The value scope of code written in `file`: no param, no local, frame 0, outside every loop and function, standing in
    /// the code of a module body (row 20 of T1: a body `let`, a value input, a result).
    pub(in crate::elaboration) fn new(file: FileId) -> Self {
        ValueScope {
            param_locals: BTreeMap::new(),
            file,
            called_from: None,
            position: crate::types::PositionRow::numbered(20),
            params: BTreeMap::new(),
            locals: Vec::new(),
            local_index: BTreeMap::new(),
            frame: 0,
            committed_value: None,
            keys: Bindings::new(),
            unrolled: Bindings::new(),
            loop_ordinals: Vec::new(),
            let_sources: BTreeMap::new(),
            local_initializers: BTreeMap::new(),
            callable_environments: BTreeMap::new(),
            exit_conditions: BTreeMap::new(),
            inline_lets: false,
            loops: Vec::new(),
            result: None,
            unrolled_loops: Vec::new(),
            unrolled_exit: None,
            decisions: 0,
            pending: Vec::new(),
            inline_exits: Vec::new(),
            chosen_operand: None,
            reference_selection: None,
            named: NamedValues::default(),
            payload: None,
            environment: ClosureEnvironment::default(),
            held: BTreeMap::new(),
            callables: BTreeMap::new(),
            numbered: super::numbered_functions::NumberedFunctions::default(),
            receivers: BTreeMap::new(),
        }
    }
}
