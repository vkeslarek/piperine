//! The state of the type check's code walk: the owner whose code is walked, the walk's memo and
//! scope, where in the code an expression sits, and the steps of the iterative walk.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

use super::bound_locals::{BoundLocals, BoundSet};
use crate::contributions::Contributions;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BodyData, BranchKind, CarrierRole, FunctionData, HistoryOperator, Ir, IrOrigin, Local, QuantityRole, ValueType};

/// The locals of the code being walked.
#[derive(Default)]
pub(super) struct LocalTable {
    /// The type of each local.
    pub(super) types: Vec<ValueType>,
    /// Which locals the source declared `let mut`, parallel to `types`: only these are assigned.
    pub(super) mutable: Vec<bool>,
}

impl LocalTable {
    /// The table of `locals`, which every owner over them shares.
    pub(super) fn of(locals: &[Local]) -> Rc<LocalTable> {
        Rc::new(LocalTable { types: locals.iter().map(|l| l.value_type.clone()).collect(), mutable: locals.iter().map(|l| l.mutable).collect() })
    }
}

/// What a body has for its code to read and write, which every owner of its code shares; empty for a function.
#[derive(Default)]
pub(super) struct BodyBounds {
    /// The type of each param.
    pub(super) params: Vec<ValueType>,
    /// The type of each instance read.
    pub(super) instance_reads: Vec<ValueType>,
    /// The number of the body's nodes.
    pub(super) nodes: usize,
    /// The kind of each branch.
    pub(super) branches: Vec<BranchKind>,
    /// The branches the body's `analog` block contributes a potential to.
    pub(super) driven: BTreeSet<u32>,
    /// The number of the body's `limit` sites.
    pub(super) limits: usize,
    /// For each `limit` site: whether it has an `enabled` (it is read under a condition).
    pub(super) limit_guards: Vec<bool>,
    /// The number of the body's `ac_stim` sites.
    pub(super) stimulus_sites: usize,
    /// The carried types of the body's carriers.
    pub(super) carriers: Vec<ValueType>,
    /// The element count of each carrier that is an array of carriers, parallel to `carriers`.
    pub(super) counts: Vec<Option<u64>>,
    /// The driven type of each `Resolved` carrier, parallel to `carriers` (`None` for every other role, `Some(None)` for a
    /// resolved carrier the body does not drive): a drive or a commit of a resolved carrier writes this type, and only these
    /// carriers have `others()`.
    pub(super) drive_types: Vec<Option<Option<ValueType>>>,
    /// The field types of each of the body's streams.
    pub(super) streams: Vec<Vec<ValueType>>,
    /// The number of the body's events.
    pub(super) events: usize,
    /// The number of the body's history sites of each operator it has one of.
    pub(super) histories: BTreeMap<HistoryOperator, usize>,
    /// The number of the body's noise sources.
    pub(super) noise_sources: usize,
    /// The number of the body's session parameters.
    pub(super) session_parameters: usize,
    /// The record stream of each of the body's trace sites.
    pub(super) traces: Vec<u32>,
}

impl BodyBounds {
    /// What `body` has.
    fn of(ir: &Ir, body: &BodyData) -> BodyBounds {
        BodyBounds {
            instance_reads: body.instance_reads.iter().map(|read| read.value_type.clone()).collect(),
            params: body.params.iter().map(|p| p.value_type.clone()).collect(),
            nodes: body.nodes.len(),
            branches: body.branches.iter().map(|b| b.kind).collect(),
            driven: BodyBounds::potentials(ir, body),
            limits: body.limits.len(),
            limit_guards: body.limits.iter().map(|s| s.enabled.is_some()).collect(),
            stimulus_sites: body.stimuli.len(),
            carriers: body.carriers.iter().map(|c| c.value_type.clone()).collect(),
            counts: body.carriers.iter().map(|c| c.count).collect(),
            drive_types: body.carriers.iter().map(|c| match &c.role {
                CarrierRole::Resolved { driven, .. } => Some(driven.clone()),
                _ => None,
            }).collect(),
            streams: body.streams.iter().map(|s| s.fields.iter().map(|f| f.value_type.clone()).collect()).collect(),
            events: body.events.len(),
            histories: HistoryOperator::ALL.into_iter().map(|operator| (operator, body.history_sites.of(operator).len())).collect(),
            noise_sources: body.noise_sources.len(),
            session_parameters: body.session_parameters.len(),
            traces: body.traces.iter().map(|t| t.stream).collect(),
        }
    }

    /// The branches with a private flow unknown a flow probe may read: those `body`'s `analog`
    /// block contributes a potential to, wherever the contribution stands, and every switch
    /// branch (it has the unknown whichever kind a solve enables).
    fn potentials(ir: &Ir, body: &BodyData) -> BTreeSet<u32> {
        let potential = Contributions::new(ir).of(body.analog.as_deref().unwrap_or_default()).into_iter().filter(|c| c.quantity == QuantityRole::Potential).map(|c| c.branch);
        let switches = body.branches.iter().enumerate().filter(|(_, b)| b.kind == BranchKind::Switch).map(|(i, _)| i as u32);
        potential.chain(switches).collect()
    }
}

/// What names and bounds the code being walked.
pub(super) struct Owner {
    pub(super) item: String,
    pub(super) origin: IrOrigin,
    pub(super) locals: Rc<LocalTable>,
    /// The result type of the function being walked: what a `return` carries. `()` in a body.
    pub(super) result: ValueType,
    /// What the body has; nothing for a function.
    pub(super) bounds: Rc<BodyBounds>,
    /// The statements of a reaction: `fired` may appear.
    pub(super) reaction: bool,
    /// The event whose guard is walked: `fired` of another event may appear there (§13 rule 9),
    /// never of itself.
    pub(super) event: Option<u32>,
    /// A body (probes and params are readable) rather than a function.
    pub(super) in_body: bool,
    /// A value the host recomputes (a child param, a live default): it may read an instance read.
    pub(super) derived: bool,
    /// The `analog` block of a body: sites and contributions may appear.
    pub(super) analog: bool,
    /// A value a primitive evaluates on its own (an argument of a history site, a noise density): it may read an
    /// `ac_stim` site, which a statement of the `analog` block writes.
    pub(super) value_input: bool,
}

impl Owner {
    /// The owner of the code of `function`: no body's sites, nodes or carriers.
    pub(super) fn of_function(function: &FunctionData) -> Owner {
        Owner {
            item: format!("function {}", function.name),
            origin: function.origin.clone(),
            locals: LocalTable::of(&function.locals),
            result: function.return_type.clone(),
            bounds: Rc::default(),
            reaction: false,
            event: None,
            in_body: false,
            derived: false,
            analog: false,
            value_input: false,
        }
    }
}

/// The owners of the code of one body. A body has an owner for each param with a `where`, each drive, event, site and reaction; what
/// the body has is read once and shared by them all, so a body of many drives is walked in line with its length.
pub(super) struct BodyOwners<'ir> {
    /// The body.
    pub(super) body: &'ir BodyData,
    /// What the body has.
    bounds: Rc<BodyBounds>,
    /// The locals of the body.
    locals: Rc<LocalTable>,
    /// The locals its drives and events read and bind.
    drive_locals: Rc<LocalTable>,
}

impl<'ir> BodyOwners<'ir> {
    /// The owners of the code of `body`.
    pub(super) fn of(ir: &Ir, body: &'ir BodyData) -> BodyOwners<'ir> {
        BodyOwners { body, bounds: Rc::new(BodyBounds::of(ir, body)), locals: LocalTable::of(&body.locals), drive_locals: LocalTable::of(body.locals_of_drives()) }
    }

    /// The owner of code of the body named `item`: its `analog` block when `analog`, any other
    /// position of the body otherwise.
    pub(super) fn owner(&self, analog: bool, item: String) -> Owner {
        Owner {
            item,
            origin: self.body.origin.clone(),
            locals: self.locals.clone(),
            result: ValueType::Unit,
            bounds: self.bounds.clone(),
            reaction: false,
            event: None,
            in_body: true,
            derived: false,
            analog,
            value_input: false,
        }
    }

    /// The owner of a value the host recomputes, named `item`.
    pub(super) fn derived_owner(&self, item: String) -> Owner {
        Owner { derived: true, ..self.owner(false, item) }
    }

    /// The owner of a drive or an event of the body, named `item`.
    pub(super) fn drive_owner(&self, item: String) -> Owner {
        Owner { locals: self.drive_locals.clone(), ..self.owner(false, item) }
    }
}

/// The state of one walk: one owner's code, every root of it sharing the memo.
pub(super) struct CodeWalk {
    pub(super) owner: Owner,
    /// The distinct expressions that claim each `limit` / `ac_stim` site.
    pub(super) limit_users: Vec<BTreeSet<ExpressionId>>,
    pub(super) stimulus_users: Vec<BTreeSet<ExpressionId>>,
    /// The locals bound in the scope being walked; their set is part of a visit's key.
    pub(super) bound: BoundLocals,
    /// Local reads already reported as unbound.
    pub(super) unbound: HashSet<ExpressionId>,
    /// Expressions whose own checks ran.
    pub(super) seen: HashSet<ExpressionId>,
    /// Expression and statement visits already made, per placement and scope.
    pub(super) done: HashSet<(ExpressionId, WalkPosition, BoundSet)>,
    pub(super) statements_done: HashSet<(StatementId, WalkPosition, bool, BoundSet)>,
    /// Expressions being walked: meeting one again is a cycle.
    pub(super) on_stack: HashSet<ExpressionId>,
    /// The follow-up steps of the step being taken, in evaluation order.
    pub(super) pending: Vec<WalkStep>,
}

impl CodeWalk {
    /// A walk of `owner`'s code with its first `bound` locals (a function's parameters) bound.
    pub(super) fn new(owner: Owner, bound: usize) -> Self {
        let bound = BoundLocals::first(owner.locals.types.len(), bound);
        CodeWalk {
            owner,
            limit_users: Vec::new(),
            stimulus_users: Vec::new(),
            bound,
            unbound: HashSet::new(),
            seen: HashSet::new(),
            done: HashSet::new(),
            statements_done: HashSet::new(),
            on_stack: HashSet::new(),
            pending: Vec::new(),
        }
    }

    /// A walk of `owner`'s code where the `analog` block of its body ends, with the locals `bound` marks bound.
    pub(super) fn at_block_end(owner: Owner, bound: &[bool]) -> Self {
        let slots: Vec<bool> = (0..owner.locals.types.len()).map(|local| bound.get(local).copied().unwrap_or(false)).collect();
        CodeWalk { bound: BoundLocals::new(&slots), ..CodeWalk::new(owner, 0) }
    }
}

/// Where in the code an expression sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct WalkPosition {
    pub(super) conditional: bool,
    /// The innermost closure the code sits in, `None` outside every closure: a `return` there leaves that closure with a value of
    /// its result type.
    pub(super) closure: Option<ExpressionId>,
    /// The innermost loop expression the code sits in, `None` outside every loop and inside a
    /// closure (`break` and `continue` do not cross a closure).
    pub(super) enclosing_loop: Option<ExpressionId>,
}

impl WalkPosition {
    /// The position of a root of the walk: unconditional, outside every closure and loop.
    pub(super) fn top() -> Self {
        WalkPosition { conditional: false, closure: None, enclosing_loop: None }
    }
}

/// One step of the iterative walk.
pub(super) enum WalkStep {
    Expression(ExpressionId, WalkPosition),
    /// The walk of an expression's operands is over: it leaves the stack.
    Exit(ExpressionId),
    /// A statement, and whether it sits at the top of an `analog` block.
    Statement(StatementId, WalkPosition, bool),
    /// A `let` has evaluated its init: its local is bound.
    Bind(u32),
    /// A block or a closure ends: the locals it bound go out of scope.
    Restore(BoundSet),
}

/// One visit of an expression by the walk: which it is, where it was written, the type it records,
/// where it sits, and whether its own checks run (they run on its first visit only).
pub(super) struct ExpressionVisit<'a> {
    pub(super) id: ExpressionId,
    pub(super) origin: IrOrigin,
    pub(super) recorded_type: &'a ValueType,
    pub(super) position: WalkPosition,
    pub(super) first: bool,
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::BodyOwners;
    use crate::{BodySpec, InstanceSpec, IrBuilder, IrOrigin};

    /// A body has an owner for each param, drive, event and site: they share what the body has and its locals, so an owner costs the
    /// same however large the body is.
    #[test]
    fn the_owners_of_a_body_share_what_it_has() {
        let origin = IrOrigin { file: "owners.msl".into(), line: 1, column: 1 };
        let mut builder = IrBuilder::new();
        let body = builder.body(BodySpec { name: "Top".into(), origin: origin.clone(), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: vec![], origin });
        let ir = builder.finish(top);
        let owners = BodyOwners::of(&ir, &ir.bodies[0]);
        let (check, block) = (owners.owner(false, "a check".into()), owners.owner(true, "the block".into()));
        let (first, second) = (owners.drive_owner("a drive".into()), owners.drive_owner("another".into()));
        assert!([&block, &first, &second].iter().all(|owner| Rc::ptr_eq(&owner.bounds, &check.bounds)), "one record of the body");
        assert!(Rc::ptr_eq(&check.locals, &block.locals) && Rc::ptr_eq(&first.locals, &second.locals), "one table of each kind of locals");
    }
}
