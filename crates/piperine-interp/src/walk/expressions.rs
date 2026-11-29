//! Expressions: evaluation of an expression to a value, a real or a bool, over dual numbers.

use piperine_abi::device::Fault;
use piperine_ir::{BinaryOp, Expression, ExpressionId, MathFn, UnaryOp};

use super::{WalkFrame, WalkValue, InterpreterWalk};
use crate::dual::InterpreterDual;
use piperine_plan::PlanMode;

impl<'a> InterpreterWalk<'a> {
    /// The locals of the innermost frame.
    pub(super) fn locals(&mut self) -> &mut Vec<WalkValue> {
        self.frames.last_mut().expect("a walk always has a frame")
    }

    /// Evaluates `id` and requires a real; `Unread` faults (`UNDECLARED`).
    pub fn eval_real(&mut self, id: ExpressionId) -> Result<InterpreterDual, Fault> {
        match self.eval(id)? {
            WalkValue::Real(d) => Ok(d),
            WalkValue::Unread => Err(self.undeclared(id)),
            other => Err(self.fault(id, &format!("expected a real, found {}", Self::kind(&other)))),
        }
    }

    /// Evaluates `id` and requires a bool; `Unread` faults (`UNDECLARED`).
    pub fn eval_bool(&mut self, id: ExpressionId) -> Result<bool, Fault> {
        match self.eval(id)? {
            WalkValue::Bool(b) => Ok(b),
            WalkValue::Unread => Err(self.undeclared(id)),
            other => Err(self.fault(id, &format!("expected a bool, found {}", Self::kind(&other)))),
        }
    }

    /// A real or `Unread`; any other value faults.
    pub(super) fn real_or_unread(&mut self, id: ExpressionId) -> Result<Option<InterpreterDual>, Fault> {
        match self.eval(id)? {
            WalkValue::Real(d) => Ok(Some(d)),
            WalkValue::Unread => Ok(None),
            other => Err(self.fault(id, &format!("expected a real, found {}", Self::kind(&other)))),
        }
    }

    /// A bool or `Unread`; any other value faults.
    pub(super) fn bool_or_unread(&mut self, id: ExpressionId) -> Result<Option<bool>, Fault> {
        match self.eval(id)? {
            WalkValue::Bool(b) => Ok(Some(b)),
            WalkValue::Unread => Ok(None),
            other => Err(self.fault(id, &format!("expected a bool, found {}", Self::kind(&other)))),
        }
    }

    /// Evaluates one expression.
    pub fn eval(&mut self, id: ExpressionId) -> Result<WalkValue, Fault> {
        if let Some(v) = self.read_form(id) {
            return Ok(v);
        }
        let ir = self.ir;
        match ir.expression(id) {
            Expression::Real(r) => Ok(WalkValue::Real(InterpreterDual::constant(r.get()))),
            Expression::Bool(b) => Ok(WalkValue::Bool(*b)),
            Expression::Unit => Ok(WalkValue::Unit),
            Expression::Local(i) => Ok(self.locals()[*i as usize].clone()),
            Expression::Param(i) => match self.params.get(*i as usize) {
                Some(v) => Ok(v.clone()),
                None => Err(self.fault(id, &format!("param {i} is not bound"))),
            },
            Expression::Unary { operator: op, expression: expr } => match op {
                UnaryOp::Neg => Ok(self.real_or_unread(*expr)?.map_or(WalkValue::Unread, |x| WalkValue::Real(-x))),
                UnaryOp::Not => Ok(self.bool_or_unread(*expr)?.map_or(WalkValue::Unread, |b| WalkValue::Bool(!b))),
            },
            Expression::Binary { operator: op, left: lhs, right: rhs } => self.binary(id, *op, *lhs, *rhs),
            Expression::If { condition: cond, then, otherwise } => match self.bool_or_unread(*cond)? {
                Some(true) => self.eval(*then),
                Some(false) => self.eval(*otherwise),
                None => Ok(WalkValue::Unread),
            },
            Expression::Block { statements: stmts, value } => {
                for s in stmts {
                    self.exec(*s)?;
                }
                match value {
                    Some(v) => self.eval(*v),
                    None => Ok(WalkValue::Unit),
                }
            }
            Expression::Call { function, arguments: args } => {
                let mut values = Vec::with_capacity(args.len());
                for a in args {
                    values.push(self.eval(*a)?);
                }
                self.call(*function, values)
            }
            Expression::Math { function: f, arguments: args } => {
                let Some(first) = args.first() else {
                    return Err(self.fault(id, "a math function with no argument"));
                };
                let Some(x) = self.real_or_unread(*first)? else { return Ok(WalkValue::Unread) };
                Ok(WalkValue::Real(match f {
                    MathFn::Exp => x.exp(),
                    MathFn::Ln => x.ln(),
                    MathFn::Sqrt => x.sqrt(),
                    MathFn::Abs => x.abs(),
                }))
            }
            Expression::Closure { .. } => Ok(WalkValue::Closure(id)),
            Expression::Stimulus { site, magnitude: mag, phase } if self.mode() == Some(PlanMode::Stimulus(*site)) => self.stimulus_site(*mag, *phase),
            Expression::Limit { site, unlimited: x, limiter: f, seed } if self.mode() == Some(PlanMode::Limit(*site)) => {
                self.limit_site(id, *x, *f, *seed)
            }
            other => Err(self.fault(id, &format!("the IR {} is not executed by this walk", Self::form(other)))),
        }
    }

    /// The mode of the analog walk, or `None` for a value walk.
    pub(super) fn mode(&self) -> Option<PlanMode> {
        self.analog.as_ref().map(|a| a.mode)
    }

    /// The value of an analog read form (probe, environment, a site read in `Terms`), `Unread`
    /// when the function does not read its cell, or `None` when `id` is not one this walk
    /// answers from its frame.
    pub(super) fn read_form(&self, id: ExpressionId) -> Option<WalkValue> {
        let analog = self.analog.as_ref()?;
        let f = &analog.frame;
        if let Expression::Environment(piperine_ir::ValueEnvironment::TemperatureGiven) = self.ir.expression(id) {
            return Some(f.temperature_given.map_or(WalkValue::Unread, WalkValue::Bool));
        }
        let read = match self.ir.expression(id) {
            Expression::Probe { plus, minus } => f.probe(*plus, *minus),
            Expression::Environment(env) => WalkFrame::read(Some(match env {
                piperine_ir::ValueEnvironment::Temperature => &f.temperature,
                piperine_ir::ValueEnvironment::Gmin => &f.gmin,
                piperine_ir::ValueEnvironment::SourceScale => &f.source_scale,
                // Not a frame cell: `eval` faults on it (`UNEXECUTED`), and `Interpreter::new`
                // rejects a body that holds one.
                piperine_ir::ValueEnvironment::Time | piperine_ir::ValueEnvironment::Static | piperine_ir::ValueEnvironment::Frequency | piperine_ir::ValueEnvironment::Analysis(_) | piperine_ir::ValueEnvironment::TemperatureGiven => return None,
            })),
            // §18 rule 3, abi.md A2: the held value stands in for `x`; `x`, `f` and the seed are
            // the site function's, not evaluated here.
            // Any other site's function reads the site's value too, never its arguments.
            Expression::Limit { site, .. } if analog.mode != PlanMode::Limit(*site) => WalkFrame::read(f.limits.get(*site as usize)),
            Expression::Stimulus { site, .. } if analog.mode != PlanMode::Stimulus(*site) => WalkFrame::read(f.stimuli.get(*site as usize)),
            _ => return None,
        };
        Some(read.map_or(WalkValue::Unread, WalkValue::Real))
    }

    /// A binary operator over dual numbers; `&&` and `||` short-circuit.
    pub(super) fn binary(&mut self, id: ExpressionId, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId) -> Result<WalkValue, Fault> {
        match op {
            // An `Unread` left side decides nothing: the right side is not run.
            BinaryOp::And | BinaryOp::Or => {
                let Some(left) = self.bool_or_unread(lhs)? else { return Ok(WalkValue::Unread) };
                if left == (op == BinaryOp::Or) {
                    return Ok(WalkValue::Bool(left));
                }
                Ok(self.bool_or_unread(rhs)?.map_or(WalkValue::Unread, WalkValue::Bool))
            }
            BinaryOp::Eq | BinaryOp::Ne => {
                let (l, r) = (self.eval(lhs)?, self.eval(rhs)?);
                let same = match (&l, &r) {
                    (WalkValue::Unread, WalkValue::Real(_) | WalkValue::Bool(_) | WalkValue::Unread)
                    | (WalkValue::Real(_) | WalkValue::Bool(_), WalkValue::Unread) => return Ok(WalkValue::Unread),
                    (WalkValue::Real(a), WalkValue::Real(b)) => a.value == b.value,
                    (WalkValue::Bool(a), WalkValue::Bool(b)) => a == b,
                    _ => return Err(self.fault(id, "equality needs two reals or two bools")),
                };
                Ok(WalkValue::Bool(same == (op == BinaryOp::Eq)))
            }
            _ => {
                let (a, b) = (self.real_or_unread(lhs)?, self.real_or_unread(rhs)?);
                let (Some(a), Some(b)) = (a, b) else { return Ok(WalkValue::Unread) };
                Ok(match op {
                    BinaryOp::Add => WalkValue::Real(a + b),
                    BinaryOp::Sub => WalkValue::Real(a - b),
                    BinaryOp::Mul => WalkValue::Real(a * b),
                    BinaryOp::Div => WalkValue::Real(a / b),
                    BinaryOp::LessThan => WalkValue::Bool(a.value < b.value),
                    BinaryOp::LessEqual => WalkValue::Bool(a.value <= b.value),
                    BinaryOp::GreaterThan => WalkValue::Bool(a.value > b.value),
                    BinaryOp::GreaterEqual => WalkValue::Bool(a.value >= b.value),
                    BinaryOp::And | BinaryOp::Or | BinaryOp::Eq | BinaryOp::Ne => {
                        return Err(self.fault(id, "unreachable operator"));
                    }
                    BinaryOp::Rem | BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr => {
                        return Err(self.fault(id, &format!("the IR operator `{op:?}` is not executed by this walk")));
                    }
                })
            }
        }
    }
}
