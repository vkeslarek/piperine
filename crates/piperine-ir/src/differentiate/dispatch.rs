//! A call through a function value, dispatched to what the value holds (§14.2.3, "The refusal of a call"): a callee chosen by an
//! `if`, a `match`, an element of an array, a field, the field of a variant, a block or a local bound once is followed to its leaves, each a named
//! function or a closure, and the call becomes the same choice over the calls of its leaves. A named function's call is
//! the call of its tangent function; a closure's call runs its body where it stands, its params bound to the arguments, so
//! what the closure captured keeps its tangent. The twin of a function value is so the choice itself: a value chosen at
//! run time is differentiated through the leaf it holds, never read as a constant.
//!
//! A callee with a leaf the differentiator cannot name (a `fn` pointer it was handed, a local assigned again) is not
//! dispatched: `Differentiation::value_call` gives its rule.

use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{BinaryOp, Expression, IrOrigin, Statement, ValueType};

use super::{Differentiation, NotDifferentiable};

/// What a call through a function value runs, followed through the forms that choose it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Dispatch {
    /// A named function: the call is the call of the function.
    Function(FunctionId),
    /// A closure: the call binds its params to the arguments and runs its body where it stands.
    Closure {
        /// The locals the closure binds its params to.
        params: Vec<u32>,
        /// The body of the closure.
        body: ExpressionId,
    },
    /// An `if` (or the `if` a `match` lowers to): the call of the arm the condition chooses.
    Choice {
        /// The condition, read where the callee was.
        condition: ExpressionId,
        /// What the call runs where the condition holds.
        then: Box<Dispatch>,
        /// What the call runs where it does not.
        otherwise: Box<Dispatch>,
    },
    /// A block: its statements, then the call of what its value holds.
    Block {
        /// The statements of the block, run before the call.
        statements: Vec<StatementId>,
        /// What the value of the block holds.
        value: Box<Dispatch>,
    },
    /// An element of an array read at an index that does not fold: the call of the element the index names.
    Element {
        /// The index, read where the callee was.
        index: ExpressionId,
        /// What each element holds, in order.
        elements: Vec<Dispatch>,
    },
}

impl Dispatch {
    /// Whether the call runs one leaf whatever the run: a named function or a closure.
    pub(crate) fn is_leaf(&self) -> bool {
        matches!(self, Dispatch::Function(_) | Dispatch::Closure { .. })
    }

    /// Whether a closure is among the leaves: the callee is an elaboration value, whose every leaf has a tangent to call (§14.2.3), and
    /// no `fn` pointer.
    pub(crate) fn reaches_a_closure(&self) -> bool {
        match self {
            Dispatch::Function(_) => false,
            Dispatch::Closure { .. } => true,
            Dispatch::Choice { then, otherwise, .. } => then.reaches_a_closure() || otherwise.reaches_a_closure(),
            Dispatch::Block { value, .. } => value.reaches_a_closure(),
            Dispatch::Element { elements, .. } => elements.iter().any(Dispatch::reaches_a_closure),
        }
    }
}

/// A projection still to be taken from the value the walk reaches: the callee was a part of it.
#[derive(Debug, Clone, Copy)]
enum PendingPart {
    /// A field of a struct or a tuple, by position.
    Field(u32),
    /// An element of an array, by the index expression.
    Index(ExpressionId),
    /// A field of a variant of an enum: the variant, and the field's position in it.
    Variant(u32, u32),
}

impl Differentiation<'_> {
    /// What the function value `callee` holds, followed to its leaves; `None` for a callee with a leaf the differentiator
    /// cannot name.
    pub(crate) fn dispatch_of(&self, callee: ExpressionId) -> Option<Dispatch> {
        self.dispatch_at(callee, &mut Vec::new(), self.builder.expression_count())
    }

    /// What the part `pending` names of the value `at` holds; `budget` bounds the walk through the locals of the frame.
    fn dispatch_at(&self, at: ExpressionId, pending: &mut Vec<PendingPart>, budget: usize) -> Option<Dispatch> {
        let budget = budget.checked_sub(1)?;
        match self.builder.expression_kind(at)? {
            Expression::FunctionRef(function) if pending.is_empty() => Some(Dispatch::Function(*function)),
            Expression::Closure { params, body } if pending.is_empty() => Some(Dispatch::Closure { params: params.clone(), body: *body }),
            Expression::If { condition, then, otherwise } => {
                let then = self.dispatch_at(*then, &mut pending.clone(), budget)?;
                let otherwise = self.dispatch_at(*otherwise, pending, budget)?;
                Some(Dispatch::Choice { condition: *condition, then: Box::new(then), otherwise: Box::new(otherwise) })
            }
            Expression::Block { statements, value: Some(value) } => {
                let value = self.dispatch_at(*value, pending, budget)?;
                Some(if statements.is_empty() { value } else { Dispatch::Block { statements: statements.clone(), value: Box::new(value) } })
            }
            Expression::Local(local) => {
                // a local bound once holds what its `let` bound; a held one what its last binding gave it, where it is known
                let frame = self.frame.as_ref()?;
                let bound = frame.function_values.get(local).copied().or_else(|| frame.point.function_value(*local))?;
                self.dispatch_at(bound, pending, budget)
            }
            Expression::Field { expression, index } => {
                pending.push(PendingPart::Field(*index));
                self.dispatch_at(*expression, pending, budget)
            }
            Expression::Index { expression, index } => {
                pending.push(PendingPart::Index(*index));
                self.dispatch_at(*expression, pending, budget)
            }
            Expression::VariantField { expression, variant, field } => {
                pending.push(PendingPart::Variant(*variant, *field));
                self.dispatch_at(*expression, pending, budget)
            }
            Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. } => match pending.pop()? {
                PendingPart::Field(position) => self.dispatch_at(*parts.get(position as usize)?, pending, budget),
                PendingPart::Index(_) | PendingPart::Variant(..) => None,
            },
            Expression::Array(elements) => match pending.pop()? {
                PendingPart::Index(index) => self.element_dispatch(elements, index, pending, budget),
                PendingPart::Field(_) | PendingPart::Variant(..) => None,
            },
            // the field of the variant a value of an enum was made as; another variant holds no such field
            Expression::VariantOf { variant: made, fields, .. } => match pending.pop()? {
                PendingPart::Variant(variant, position) if variant == *made => self.dispatch_at(*fields.get(position as usize)?, pending, budget),
                _ => None,
            },
            _ => None,
        }
    }

    /// What the element of `elements` that `index` names holds: the one element of an index that folds, the choice over every
    /// element for one that does not.
    fn element_dispatch(&self, elements: &[ExpressionId], index: ExpressionId, pending: &[PendingPart], budget: usize) -> Option<Dispatch> {
        if let Some(Expression::Integer(position)) = self.builder.expression_kind(index) {
            let element = *elements.get(usize::try_from(*position).ok()?)?;
            return self.dispatch_at(element, &mut pending.to_vec(), budget);
        }
        let elements = elements.iter().map(|element| self.dispatch_at(*element, &mut pending.to_vec(), budget)).collect::<Option<Vec<_>>>()?;
        (!elements.is_empty()).then_some(Dispatch::Element { index, elements })
    }

    /// The call of what `dispatch` holds with the pure `arguments`, as an expression of `value_type` the frame makes pure: a
    /// named function's call, a closure's body under the `let`s of its params, and the same choice over the calls of the leaves
    /// of a choice.
    pub(crate) fn call_through(&mut self, dispatch: &Dispatch, arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        match dispatch {
            Dispatch::Function(function) => {
                let arguments = arguments.iter().map(|argument| self.again(*argument)).collect();
                Ok(self.add_expression(Expression::Call { function: *function, arguments }, value_type.clone(), origin))
            }
            Dispatch::Closure { params, body } => {
                if params.len() != arguments.len() {
                    return Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None });
                }
                let mut statements = Vec::with_capacity(params.len());
                for (param, argument) in params.iter().zip(arguments) {
                    let initial_value = self.again(*argument);
                    statements.push(self.builder.statement(Statement::Let { local: *param, initial_value }));
                }
                let body = self.again(*body);
                let body = self.closure_exit(body, value_type, origin)?;
                Ok(self.add_expression(Expression::Block { statements, value: Some(body) }, value_type.clone(), origin))
            }
            Dispatch::Choice { condition, then, otherwise } => {
                let then = self.call_through(then, arguments, value_type, origin)?;
                let otherwise = self.call_through(otherwise, arguments, value_type, origin)?;
                let condition = self.again(*condition);
                Ok(self.add_expression(Expression::If { condition, then, otherwise }, value_type.clone(), origin))
            }
            Dispatch::Block { statements, value } => {
                let value = self.call_through(value, arguments, value_type, origin)?;
                let statements = self.statements_again(statements, origin)?;
                Ok(self.add_expression(Expression::Block { statements, value: Some(value) }, value_type.clone(), origin))
            }
            Dispatch::Element { index, elements } => self.element_call(*index, elements, arguments, value_type, origin),
        }
    }

    /// The call of the element of `elements` that `index` names: `if k == 0 { .. } else if k == 1 { .. } else { .. }` over the
    /// index read through an array of the positions, so an index past the end faults where the read of the callee would.
    fn element_call(&mut self, index: ExpressionId, elements: &[Dispatch], arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let index_type = self.type_of(index);
        let positions: Vec<ExpressionId> = (0..elements.len()).map(|position| self.add_expression(Expression::Integer(position as i128), index_type.clone(), origin)).collect();
        let table = self.add_expression(Expression::Array(positions.clone()), ValueType::Array(Box::new(index_type.clone()), elements.len() as u64), origin);
        let index = self.again(index);
        let checked = self.add_expression(Expression::Index { expression: table, index }, index_type, origin);
        let Some((last, earlier)) = elements.split_last() else {
            return Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None });
        };
        let mut call = self.call_through(last, arguments, value_type, origin)?;
        // one element still reads the index, so an index past the end faults
        let earlier = if earlier.is_empty() { elements } else { earlier };
        for (position, element) in earlier.iter().enumerate().rev() {
            let then = self.call_through(element, arguments, value_type, origin)?;
            let (checked, at) = (self.again(checked), self.again(positions[position]));
            let condition = self.add_expression(Expression::Binary { operator: BinaryOp::Eq, left: checked, right: at }, ValueType::Bool, origin);
            call = self.add_expression(Expression::If { condition, then, otherwise: call }, value_type.clone(), origin);
        }
        Ok(call)
    }
}
