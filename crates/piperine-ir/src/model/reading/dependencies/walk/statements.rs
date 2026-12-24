//! The statements of the walk: what each `Statement` form schedules.

use super::{Task, DependencyWalk};
use crate::ids::{ExpressionId, StatementId};
use crate::model::{EmitField, Statement};

impl<'a> DependencyWalk<'a> {
    /// Schedules the tasks of statement `id`; one arm per `Statement` form.
    pub(super) fn statement(&mut self, id: StatementId, next: &mut Vec<Task>) {
        let ir = self.ir;
        match &ir.statements[id.index()] {
            Statement::Let { local, initial_value } => next.extend([Task::Expression(*initial_value), Task::Bind(*local, *initial_value)]),
            Statement::Expression(e) => next.extend([Task::Expression(*e), Task::Discard]),
            Statement::Assign { place, operator: op, value } => {
                next.push(Task::Expression(*value));
                let indices: Vec<ExpressionId> = place.index_operands().collect();
                next.extend(indices.iter().map(|&index| Task::Expression(index)));
                next.push(Task::Assign { local: place.local, operator: *op, at: *value, indices: indices.len() });
            }
            Statement::BoundStep { site, value, when } => {
                next.extend([Task::Expression(*value), Task::Cap(*site)]);
                // What decides whether the call runs is read by the same site.
                if let Some(when) = when {
                    next.extend([Task::Expression(*when), Task::Cap(*site)]);
                }
            }
            Statement::Contribute { branch, addends, .. } => {
                for addend in addends {
                    next.push(Task::Expression(addend.value));
                    next.push(Task::Addend { branch: *branch, operator: addend.operator, at: addend.value });
                }
            }
            Statement::Commit { value, after, target, .. } => {
                next.extend([Task::Expression(*value), Task::Discard]);
                if let Some(after) = after {
                    next.extend([Task::Expression(*after), Task::Discard]);
                }
                // the element and the value-array indexes of the target are read too (an element commit at a run-time index)
                for index in target.iter().flat_map(crate::model::CommitTarget::index_operands) {
                    next.extend([Task::Expression(index), Task::Discard]);
                }
            }
            Statement::Emit { fields, .. } => {
                for f in fields {
                    if let EmitField::Value { value, .. } = f {
                        next.extend([Task::Expression(*value), Task::Discard]);
                    }
                }
            }
            Statement::Trace { site, fields } => {
                // a record of no value is written all the same: its site reads what decides that the statement runs
                self.written.traced.insert(*site);
                for f in fields {
                    if let EmitField::Value { value, .. } = f {
                        next.extend([Task::Expression(*value), Task::Trace(*site)]);
                    }
                }
            }
        }
    }
}
