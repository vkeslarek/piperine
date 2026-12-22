//! Starting an expression: a leaf is valued now, any other form schedules its operands.

use super::{Task, DependencyWalk};
use super::super::{Class, Sources, SourceValue};
use crate::ids::ExpressionId;
use crate::model::{Expression, Terminal};

impl<'a> DependencyWalk<'a> {
    /// Starts `id`: a memoized or leaf value is pushed now, any other form schedules its operands
    /// and its `Finish`.
    pub(super) fn expression(&mut self, id: ExpressionId, next: &mut Vec<Task>) {
        let ir = self.ir;
        if let Some(value) = self.scope().memo.get(&id).cloned() {
            self.values.push(value);
            return;
        }
        let in_body = self.scope().in_body;
        match &ir.expressions[id.index()].kind {
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Local(_) | Expression::Param(_) | Expression::Environment(_) | Expression::Fired(_) | Expression::Carrier(_) | Expression::Others(_) | Expression::Resolve { .. } | Expression::Previous(_) | Expression::Flow { .. } | Expression::ParamPrevious(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::SessionParameter { .. } | Expression::Noise(_) | Expression::Probe { .. } => {
                let value = self.leaf_value(id, in_body);
                return self.done(id, value);
            }
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => return self.begin_loop(id, next),
            Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) => return self.leave_or_call(id, next),
            _ => self.schedule_operands(id, in_body, next),
        }
        // Any form with operands is combined once they are walked.
        next.push(Task::Finish(id));
    }

    /// Schedules the dispatch `id` on `value`: each arm is walked inside the value, its environment bound to the value's fields.
    fn schedule_dispatch(&mut self, id: ExpressionId, value: ExpressionId, arms: &[crate::model::DispatchArm], next: &mut Vec<Task>) {
        next.extend([Task::Expression(value), Task::Hold(id)]);
        for (index, arm) in arms.iter().enumerate() {
            let outside = self.scope().locals.clone();
            next.extend([Task::Enter(id), Task::BindEnvironment { at: id, arm: index }, Task::Expression(arm.body), Task::CloseArm, Task::Leave, Task::Restore(outside)]);
        }
    }

    /// Schedules the operands of a form that is combined once they are walked (`finish`).
    fn schedule_operands(&mut self, id: ExpressionId, in_body: bool, next: &mut Vec<Task>) {
        let ir = self.ir;
        match &ir.expressions[id.index()].kind {
            Expression::Unary { expression, .. } | Expression::Cast { expression, .. } => next.push(Task::Expression(*expression)),
            Expression::Same { first: a, second: b } => next.extend([Task::Expression(*a), Task::Expression(*b)]),
            Expression::LevelCast { expression, .. } => next.push(Task::Expression(*expression)),
            Expression::Unwrap { is, value, .. } => next.extend([Task::Expression(*is), Task::Expression(*value)]),
            Expression::Method { receiver, arguments: args, .. } => {
                next.push(Task::Expression(*receiver));
                next.extend(args.iter().map(|&a| Task::Expression(a)));
            }
            Expression::Binary { left: lhs, right: rhs, .. } => next.extend([Task::Expression(*lhs), Task::Expression(*rhs)]),
            Expression::If { condition: cond, then, otherwise } => {
                // Each arm is walked inside its condition, which a contribution there reads.
                next.extend([Task::Expression(*cond), Task::Hold(id)]);
                for arm in [*then, *otherwise] {
                    next.extend([Task::Enter(id), Task::Expression(arm), Task::Leave]);
                }
            }
            Expression::Block { statements, value } => {
                next.push(Task::BlockStart);
                next.extend(statements.iter().map(|&s| Task::Statement(s)));
                next.extend(value.iter().map(|&v| Task::Expression(v)));
                next.push(Task::BlockEnd { valued: value.is_some() });
                // The block's `let`s end with it.
                let outside = self.scope().locals.clone();
                next.push(Task::Restore(outside));
            }
            Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => next.extend(args.iter().map(|&a| Task::Expression(a))),
            // An aggregate is one abstract value: what its parts read (`finish`).
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::OptionPack { .. } | Expression::OptionPart { .. } | Expression::Default(_) | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } => {
                next.extend(ir.expressions[id.index()].kind.operands().into_iter().map(Task::Expression));
            }
            Expression::CallValue { callee, arguments: args } => next.extend([Task::Expression(*callee)].into_iter().chain(args.iter().map(|&a| Task::Expression(a)))),
            Expression::Dispatch { value, arms } => self.schedule_dispatch(id, *value, arms, next),
            Expression::Closure { body, .. } => {
                // The parameters end with the closure.
                let outside = self.scope().locals.clone();
                self.open_closure();
                next.extend([Task::BindParams(id), Task::Expression(*body), Task::Restore(outside)]);
            }
            Expression::Limit { unlimited: x, limiter: f, seed, .. } => {
                if !in_body {
                    self.refuse(id, "limit outside a body");
                }
                self.site_depth += 1;
                next.extend([Task::Expression(*x), Task::Expression(*f)]);
                next.extend(seed.iter().map(|&s| Task::Expression(s)));
            }
            Expression::Stimulus { magnitude: mag, phase, .. } => {
                if !in_body {
                    self.refuse(id, "ac_stim outside a body");
                }
                self.site_depth += 1;
                next.push(Task::Expression(*mag));
                next.extend(phase.iter().map(|&p| Task::Expression(p)));
            }
            _ => self.refuse(id, "a form with no operands to schedule"),
        }
    }

    /// A `break`, `continue`, `return` or function used as a value: it schedules its own tasks and is not finished.
    fn leave_or_call(&mut self, id: ExpressionId, next: &mut Vec<Task>) {
        let ir = self.ir;
        match &ir.expressions[id.index()].kind {
            Expression::Break(value) => {
                next.extend(value.iter().map(|&v| Task::Expression(v)));
                next.push(Task::Escape { at: id, valued: value.is_some() });
            }
            Expression::Continue => {
                next.push(Task::Escape { at: id, valued: false });
            }
            Expression::Return(value) => {
                next.extend(value.iter().map(|&v| Task::Expression(v)));
                next.push(Task::Yield { at: id, valued: value.is_some() });
            }
            // A function used as a value reads what its body reads, for arguments nothing is known of.
            Expression::FunctionRef(function) => {
                let unknown = SourceValue::of(Sources::default(), Class::Nonlinear);
                let arguments = vec![unknown; ir.functions[function.index()].params.len()];
                self.enter(id, *function, arguments, next);
            }
            _ => self.refuse(id, "not an exit or a function value"),
        }
    }

    /// The value of a leaf form: a constant, or a read of one source. A read outside a body is refused.
    fn leaf_value(&mut self, id: ExpressionId, in_body: bool) -> SourceValue {
        let ir = self.ir;
        match &ir.expressions[id.index()].kind {
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => SourceValue::constant(),
            Expression::Local(i) => match self.scope().locals.get(*i as usize) {
                Some(Some(value)) => value.clone(),
                Some(None) => self.refuse(id, &format!("local {i} read before its `let`")),
                None => self.refuse(id, &format!("local {i} out of range")),
            },
            Expression::Param(i) => self.body_read(id, in_body, "param read outside a body", Class::Constant, |sources| {
                sources.params.insert(*i);
            }),
            Expression::Environment(environment) => Self::read_of(Class::Constant, |sources| {
                sources.environment.insert(*environment);
            }),
            // The microstep's event byte: a read of its own, not in `Dependencies` (`fired_reads`).
            Expression::Fired(e) => Self::read_of(Class::Constant, |sources| {
                sources.fired.insert(*e);
            }),
            Expression::Carrier(i) => self.body_read(id, in_body, "carrier read outside a body", Class::Constant, |sources| {
                sources.carriers.insert(*i);
            }),
            Expression::Others(i) => self.body_read(id, in_body, "`others()` read outside a body", Class::Constant, |sources| {
                sources.others.insert(*i);
            }),
            // the combination of the drives' values: it reads each drive carrier and is no function of them a sum can follow
            Expression::Resolve { drives, .. } => self.body_read(id, in_body, "`resolve` outside a body", Class::Nonlinear, |sources| {
                sources.carriers.extend(drives);
                sources.resolve_drives.extend(drives);
            }),
            Expression::Previous(i) => self.body_read(id, in_body, "previous-value read outside a body", Class::Constant, |sources| {
                sources.previous.insert(*i);
            }),
            // The flow of a branch is one more unknown of the system, as a node potential is: it reaches a sum affinely.
            Expression::Flow { branch } => self.body_read(id, in_body, "flow read outside a body", Class::Affine, |sources| {
                sources.flows.insert(*branch);
            }),
            Expression::ParamPrevious(p) => self.body_read(id, in_body, "previous-value read of a param outside a body", Class::Constant, |sources| {
                sources.param_previous.insert(*p);
            }),
            // The rate of a site is one more unknown of the system, as a flow is: it reaches a sum affinely.
            Expression::Derivative(k) => self.body_read(id, in_body, "derivative read outside a body", Class::Affine, |sources| {
                sources.derivatives.insert(*k);
            }),
            // The output of a site is one more unknown of the system, as a flow is: it reaches a sum affinely.
            Expression::Delay(k) => self.body_read(id, in_body, "delay read outside a body", Class::Affine, |sources| {
                sources.delays.insert(*k);
            }),
            Expression::LastAccepted(k) => self.body_read(id, in_body, "last-accepted read outside a body", Class::Affine, |sources| {
                sources.last_accepted.insert(*k);
            }),
            Expression::Convolution(k) => self.body_read(id, in_body, "convolution read outside a body", Class::Affine, |sources| {
                sources.convolutions.insert(*k);
            }),
            // constant during an analysis: the sum sees a constant
            Expression::SessionParameter { parameter } => self.body_read(id, in_body, "session parameter read outside a body", Class::Constant, |sources| {
                sources.session_parameters.insert(*parameter);
            }),
            // The value of a source is an input that no node potential moves: it is a constant of the sum.
            Expression::Noise(k) => self.body_read(id, in_body, "noise read outside a body", Class::Constant, |sources| {
                sources.noises.insert(*k);
            }),
            Expression::Probe { plus, minus } => self.body_read(id, in_body, "probe outside a body", Class::Affine, |sources| {
                for terminal in [plus, minus] {
                    if let Terminal::Node(node) = terminal {
                        sources.nodes.insert(*node);
                    }
                }
            }),
            _ => self.refuse(id, "not a leaf form"),
        }
    }

    /// A read of one source of class `class`: `fill` records it.
    fn read_of(class: Class, fill: impl FnOnce(&mut Sources)) -> SourceValue {
        let mut sources = Sources::default();
        fill(&mut sources);
        SourceValue::of(sources, class)
    }

    /// A read that only a body may make (`what` names it when refused): `fill` records the source.
    fn body_read(&self, id: ExpressionId, in_body: bool, what: &str, class: Class, fill: impl FnOnce(&mut Sources)) -> SourceValue {
        if !in_body {
            self.refuse(id, what);
        }
        Self::read_of(class, fill)
    }
}
