//! Finishing an expression: combining the values its operands left on the stack.

use super::{Task, DependencyWalk};
use super::super::{Class, Sources, SourceValue};
use crate::ids::ExpressionId;
use crate::model::{BinaryOp, Expression, UnaryOp};

impl<'a> DependencyWalk<'a> {
    /// Combines the operand values of `id`, left on the value stack by its operands' tasks.
    pub(super) fn finish(&mut self, id: ExpressionId, next: &mut Vec<Task>) {
        let ir = self.ir;
        let value = match &ir.expressions[id.index()].kind {
            Expression::Unary { operator: op, .. } => Self::unary(*op, self.pop()),
            Expression::Binary { operator: op, .. } => {
                let r = self.pop();
                let l = self.pop();
                DependencyWalk::binary(*op, l, r)
            }
            Expression::If { .. } => self.join_arms(),
            Expression::Block { value, .. } => match value {
                Some(_) => self.pop(),
                None => SourceValue::constant(),
            },
            Expression::Call { function, arguments: args } => {
                let values = self.pop_count(args.len());
                self.enter(id, *function, values, next);
                return;
            }
            Expression::Math { arguments: args, .. } => {
                let values = self.pop_count(args.len());
                SourceValue::nonlinear(&values)
            }
            Expression::CallValue { arguments: args, .. } => {
                let values = self.pop_count(1 + args.len());
                SourceValue::nonlinear(&values)
            }
            Expression::Cast { .. } | Expression::LevelCast { .. } => {
                let value = self.pop();
                SourceValue::nonlinear([&value])
            }
            Expression::Same { .. } => {
                let values = self.pop_count(2);
                SourceValue::nonlinear(&values)
            }
            Expression::Method { arguments: args, .. } => {
                let values = self.pop_count(1 + args.len());
                SourceValue::nonlinear(&values)
            }
            // An element read is a read of its carrier (CV-24) and of what its index reads.
            Expression::CarrierElement { carrier, index } | Expression::ElementPrevious { carrier, index } | Expression::ElementChanged { carrier, index } => self.element_read(id, *carrier, *index),
            // An aggregate and each of its projections read everything its parts read; a dispatch, what its value and its arms read.
            Expression::Dispatch { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Ddx { .. } | Expression::Panic { .. } | Expression::Default(_) | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } => {
                let values = self.pop_count(ir.expressions[id.index()].kind.operands().len());
                SourceValue::nonlinear(&values)
            }
            Expression::Closure { .. } => {
                let body = self.pop();
                let value = self.close_closure(body);
                SourceValue::of(value.sources, Class::Nonlinear)
            }
            Expression::Limit { site, seed, .. } => self.limit_read(id, *site, seed.is_some()),
            Expression::Stimulus { site, phase, .. } => self.stimulus_read(id, *site, phase.is_some()),
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Carrier(_) | Expression::Local(_) | Expression::Param(_) | Expression::Environment(_) | Expression::Probe { .. } | Expression::Flow { .. } | Expression::Previous(_) | Expression::Fired(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::SessionParameter { .. } | Expression::ParamPrevious(_) | Expression::Others(_) | Expression::Resolve { .. } | Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) => {
                self.refuse(id, "a leaf has no operands to finish")
            }
        };
        self.done(id, value);
    }

    /// The value of `l op r`: the class follows the operator, the sources join.
    pub(super) fn binary(op: BinaryOp, l: SourceValue, r: SourceValue) -> SourceValue {
        let class = match op {
            BinaryOp::Add | BinaryOp::Sub => l.class.max(r.class),
            BinaryOp::Mul if l.class == Class::Constant => r.class,
            BinaryOp::Mul | BinaryOp::Div if r.class == Class::Constant => l.class,
            _ => SourceValue::nonlinear([&l, &r]).class,
        };
        let mut sources = l.sources;
        sources.join(&r.sources);
        SourceValue::of(sources, class)
    }

    /// An element read of an array carrier: it reads the carrier (the element when the index is a constant) and what its index reads.
    fn element_read(&mut self, id: ExpressionId, carrier: u32, index: ExpressionId) -> SourceValue {
        let ir = self.ir;
        let values = self.pop_count(1);
        let mut value = SourceValue::nonlinear(&values);
        let constant = match ir.expressions[index.index()].kind {
            Expression::Integer(element) => u64::try_from(element).ok(),
            _ => None,
        };
        match (&ir.expressions[id.index()].kind, constant) {
            (Expression::ElementPrevious { .. }, Some(element)) => value.sources.element_previous.insert((carrier, element)),
            (Expression::ElementPrevious { .. }, None) => value.sources.previous.insert(carrier),
            (Expression::ElementChanged { .. }, Some(element)) => value.sources.element_changed.insert((carrier, element)),
            (Expression::ElementChanged { .. }, None) => value.sources.whole_changed.insert(carrier),
            (_, Some(element)) => value.sources.elements.insert((carrier, element)),
            (_, None) => value.sources.carriers.insert(carrier),
        };
        value
    }

    /// A `limit` read: the site reads its input, function and seed, and the read itself is the site alone, affine.
    fn limit_read(&mut self, id: ExpressionId, site: u32, seeded: bool) -> SourceValue {
        self.site_depth -= 1;
        let mut own = Sources::default();
        let values = self.pop_count(2 + usize::from(seeded));
        for value in &values {
            own.join(&value.sources);
        }
        if let (Some(input), Some(slot)) = (values.first(), self.limit_inputs.get_mut(site as usize)) {
            slot.join(&input.sources);
        }
        match self.limits.get_mut(site as usize) {
            Some(slot) => slot.join(&own),
            None => self.refuse(id, &format!("limit site {site} out of range")),
        }
        let mut sources = Sources::default();
        sources.limits.insert(site);
        SourceValue::of(sources, Class::Affine)
    }

    /// An `ac_stim` read: the site reads the magnitude and the phase, and the read is nonlinear in them plus the site.
    fn stimulus_read(&mut self, id: ExpressionId, site: u32, phased: bool) -> SourceValue {
        self.site_depth -= 1;
        let values = self.pop_count(1 + usize::from(phased));
        let mut value = SourceValue::nonlinear(&values);
        match self.stimuli.get_mut(site as usize) {
            Some(slot) => slot.join(&value.sources),
            None => self.refuse(id, &format!("ac_stim site {site} out of range")),
        }
        value.sources.stimuli.insert(site);
        value
    }

    /// `-x` keeps the class of `x`; `!x` is nonlinear in what it reads.
    fn unary(op: UnaryOp, value: SourceValue) -> SourceValue {
        match op {
            UnaryOp::Neg => value,
            UnaryOp::Not => SourceValue::nonlinear([&value]),
        }
    }

    /// An `if` whose condition, `then` and `otherwise` values are on the stack: it reads all three,
    /// and joins the arms only when the condition is `Constant`.
    fn join_arms(&mut self) -> SourceValue {
        let o = self.pop();
        let t = self.pop();
        let c = self.pop();
        let class = if c.class == Class::Constant { t.class.max(o.class) } else { Class::Nonlinear };
        let mut sources = c.sources;
        sources.join(&t.sources);
        sources.join(&o.sources);
        SourceValue::of(sources, class)
    }
}
