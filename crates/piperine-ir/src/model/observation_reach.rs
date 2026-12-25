//! What the value of an observable `let` is computed from (§21 rule 6): the expressions it evaluates and the statements of the
//! body's observation that give the locals it reads. Its mirrors are made for the first (`ObservedMirrors`), and the plan reads
//! from both which `let`s can panic apart from the others (`ObservableFaults::of`).

use std::collections::{BTreeMap, BTreeSet};

use super::reading::Body;
use crate::ids::{BodyId, ExpressionId, StatementId};
use crate::model::{Expression, Ir, Statement};

/// What one expression reaches in the observation of a body.
#[derive(Debug, Default)]
pub(crate) struct ObservationReach {
    /// The expressions it evaluates, itself among them, through its blocks and closures and through `givers`.
    pub(crate) expressions: BTreeSet<ExpressionId>,
    /// The statements of the observation that give a local it reads.
    pub(crate) givers: BTreeSet<StatementId>,
}

impl ObservationReach {
    /// What `root` reaches in the observation of `body`.
    pub(crate) fn of(ir: &Ir, body: BodyId, root: ExpressionId) -> ObservationReach {
        let givers = Self::givers_of(ir, body);
        let mut reach = ObservationReach::default();
        let mut expressions = vec![root];
        let mut statements: Vec<StatementId> = Vec::new();
        loop {
            if let Some(id) = expressions.pop() {
                if let Some(data) = ir.expressions.get(id.index()).filter(|_| reach.expressions.insert(id)) {
                    expressions.extend(data.kind.operands());
                    statements.extend_from_slice(data.kind.statements());
                    if let Expression::Local(local) = data.kind {
                        let given = givers.get(&local).into_iter().flatten().copied();
                        statements.extend(given.filter(|statement| reach.givers.insert(*statement)));
                    }
                }
            } else if let Some(id) = statements.pop() {
                expressions.extend(ir.statements.get(id.index()).map(Statement::operands).unwrap_or_default());
            } else {
                return reach;
            }
        }
    }

    /// The statements of the observation of `body` that bind or write each local, themselves or in what they hold.
    fn givers_of(ir: &Ir, body: BodyId) -> BTreeMap<u32, Vec<StatementId>> {
        let mut givers: BTreeMap<u32, Vec<StatementId>> = BTreeMap::new();
        for statement in &ir.bodies[body.index()].observation {
            let (mut statements, mut expressions, mut seen) = (vec![*statement], Vec::new(), BTreeSet::new());
            while let Some(id) = statements.pop() {
                let Some(kind) = ir.statements.get(id.index()) else { continue };
                match kind {
                    Statement::Let { local, .. } => givers.entry(*local).or_default().push(*statement),
                    Statement::Assign { place, .. } => givers.entry(place.local).or_default().push(*statement),
                    _ => {}
                }
                expressions.extend(kind.operands());
                while let Some(id) = expressions.pop() {
                    let Some(data) = ir.expressions.get(id.index()).filter(|_| seen.insert(id)) else { continue };
                    expressions.extend(data.kind.operands());
                    statements.extend_from_slice(data.kind.statements());
                }
            }
        }
        givers
    }
}

/// What can panic when an observable is evaluated and no equation of the design evaluates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObservableFaults {
    /// The statements of the observation it reaches that can fault.
    statements: BTreeSet<StatementId>,
    /// Its own expression, when it can fault.
    value: Option<ExpressionId>,
}

impl ObservableFaults {
    /// What can panic when observable `k` of `body` is evaluated for the host. A statement of the `analog` block is not of it: the block
    /// runs whole in every solve, so its panic fails the run whatever the host reads.
    pub fn of(body: Body<'_>, k: usize) -> ObservableFaults {
        let Some(observable) = body.observables().get(k) else { return ObservableFaults::default() };
        let (ir, root) = (body.ir(), observable.expression);
        let statements = ObservationReach::of(ir, body.id(), root).givers.into_iter().filter(|statement| ir.statement_can_fault(*statement)).collect();
        ObservableFaults { statements, value: ir.expression_can_fault(root).then_some(root) }
    }
}
