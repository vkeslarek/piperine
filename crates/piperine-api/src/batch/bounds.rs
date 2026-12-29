//! The box of a param an optimization searches in, read from its `where`.
//!
//! A `where` is a tree of `&&`: each side that compares the param with a constant is a bound, and any other side (a `||`, a
//! call, another param) is none. No bound is lost by that: the `set` of a candidate still judges the whole `where`, so a box
//! that is too wide costs candidates and never a wrong result.

use piperine_ir::{BinaryOp, Expression, ExpressionId, Ir, UnaryOp};

use crate::session::ParamPath;

/// The lowest and the highest value the `where` of a param states for it, each `None` when it states none.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct WhereBox {
    /// The largest of the lower bounds.
    pub(crate) lo: Option<f64>,
    /// The smallest of the upper bounds.
    pub(crate) hi: Option<f64>,
}

impl WhereBox {
    /// The box of the param `path`: each conjunct of its `where` that compares the param with a constant (`<`, `<=`, `>`, `>=`,
    /// the param on either side) gives a bound; any other conjunct gives none.
    pub(crate) fn of(ir: &Ir, path: &ParamPath) -> WhereBox {
        let mut limits = WhereBox::default();
        let Some(instance) = ir.instance_at(&path.instance) else { return limits };
        let body = instance.body();
        let declared = body.params().iter().enumerate().find(|(_, param)| param.name == path.param);
        if let Some((index, check)) = declared.and_then(|(index, param)| Some((index as u32, param.check?))) {
            limits.narrow(ir, check, index);
        }
        limits
    }

    /// `value` moved to the nearest end when it is outside the box.
    pub(crate) fn clip(&self, value: f64) -> f64 {
        let raised = self.lo.map_or(value, |lo| value.max(lo));
        self.hi.map_or(raised, |hi| raised.min(hi))
    }

    /// Narrows the box by every bound the conjunction `condition` gives the param at `index`.
    fn narrow(&mut self, ir: &Ir, condition: ExpressionId, index: u32) {
        let Expression::Binary { operator, left, right } = ir.expression(condition) else { return };
        if *operator == BinaryOp::And {
            self.narrow(ir, *left, index);
            self.narrow(ir, *right, index);
            return;
        }
        let is_param = |side: ExpressionId| matches!(ir.expression(side), Expression::Param(at) if *at == index);
        let (constant, param_is_left) = match (is_param(*left), is_param(*right)) {
            (true, false) => (WhereBox::constant(ir, *right), true),
            (false, true) => (WhereBox::constant(ir, *left), false),
            _ => return,
        };
        let Some(bound) = constant.filter(|bound| bound.is_finite()) else { return };
        match (operator, param_is_left) {
            (BinaryOp::GreaterThan | BinaryOp::GreaterEqual, true) | (BinaryOp::LessThan | BinaryOp::LessEqual, false) => self.raise(bound),
            (BinaryOp::LessThan | BinaryOp::LessEqual, true) | (BinaryOp::GreaterThan | BinaryOp::GreaterEqual, false) => self.lower(bound),
            _ => {}
        }
    }

    /// Takes `bound` as a lower bound: the larger of two holds.
    fn raise(&mut self, bound: f64) {
        self.lo = Some(self.lo.map_or(bound, |lo| lo.max(bound)));
    }

    /// Takes `bound` as an upper bound: the smaller of two holds.
    fn lower(&mut self, bound: f64) {
        self.hi = Some(self.hi.map_or(bound, |hi| hi.min(bound)));
    }

    /// The value of `expression` when it is a real constant: a literal, or arithmetic over literals.
    fn constant(ir: &Ir, expression: ExpressionId) -> Option<f64> {
        match ir.expression(expression) {
            Expression::Real(value) => Some(value.get()),
            Expression::Unary { operator: UnaryOp::Neg, expression } => Some(-WhereBox::constant(ir, *expression)?),
            Expression::Binary { operator, left, right } => {
                let (left, right) = (WhereBox::constant(ir, *left)?, WhereBox::constant(ir, *right)?);
                match operator {
                    BinaryOp::Add => Some(left + right),
                    BinaryOp::Sub => Some(left - right),
                    BinaryOp::Mul => Some(left * right),
                    BinaryOp::Div => Some(left / right),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BinaryOp, BodyParam, BodySpec, Expression, ExpressionId, InstanceSpec, IrBuilder, IrOrigin, IrReal, TypeConstant, UnaryOp, ValueType};

    use super::WhereBox;
    use crate::session::ParamPath;

    /// The `where` of the param `p` of a top `Top`, which has a second param `q`.
    struct WhereSource {
        /// The design being built.
        builder: IrBuilder,
    }

    impl WhereSource {
        /// Where everything of the design is said to be written.
        fn origin() -> IrOrigin {
            IrOrigin { file: "top.msl".into(), line: 1, column: 1 }
        }

        /// The expression `kind` of type `value_type`.
        fn expression(&mut self, kind: Expression, value_type: ValueType) -> ExpressionId {
            self.builder.expression(kind, value_type, Self::origin())
        }

        /// The param at `index`: 0 is `p`, 1 is `q`.
        fn param(&mut self, index: u32) -> ExpressionId {
            self.expression(Expression::Param(index), ValueType::F64)
        }

        /// The constant `value`.
        fn real(&mut self, value: f64) -> ExpressionId {
            self.expression(Expression::Real(IrReal::new(value)), ValueType::F64)
        }

        /// `left operator right`, a flag.
        fn compare(&mut self, left: ExpressionId, operator: BinaryOp, right: ExpressionId) -> ExpressionId {
            self.expression(Expression::Binary { operator, left, right }, ValueType::Bool)
        }

        /// `p operator bound`.
        fn param_first(&mut self, operator: BinaryOp, bound: f64) -> ExpressionId {
            let (param, bound) = (self.param(0), self.real(bound));
            self.compare(param, operator, bound)
        }

        /// `bound operator p`.
        fn bound_first(&mut self, bound: f64, operator: BinaryOp) -> ExpressionId {
            let (bound, param) = (self.real(bound), self.param(0));
            self.compare(bound, operator, param)
        }

        /// The lower and the upper bound of `p` under the `where` that `condition` writes.
        fn limits(condition: impl FnOnce(&mut WhereSource) -> ExpressionId) -> (Option<f64>, Option<f64>) {
            let mut source = WhereSource { builder: IrBuilder::new() };
            let check = condition(&mut source);
            let mut builder = source.builder;
            let param = |name: &str, check| BodyParam { name: name.into(), value_type: ValueType::F64, default: None, check, check_label: None, structure: Default::default(), source: Default::default(), origin: Self::origin() };
            let body = builder.body(BodySpec { name: "Top".into(), origin: Self::origin(), params: vec![param("p", Some(check)), param("q", None)], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
            let params = vec![TypeConstant::Real(IrReal::new(2.0)); 2];
            let top = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params, origin: Self::origin() });
            let limits = WhereBox::of(&builder.finish(top), &ParamPath { instance: "Top".into(), param: "p".into() });
            (limits.lo, limits.hi)
        }
    }

    #[test]
    fn a_comparison_with_a_constant_is_a_bound_on_either_side() {
        for operator in [BinaryOp::GreaterThan, BinaryOp::GreaterEqual] {
            assert_eq!(WhereSource::limits(|source| source.param_first(operator, 3.0)), (Some(3.0), None), "p {operator:?} 3");
            assert_eq!(WhereSource::limits(|source| source.bound_first(3.0, operator)), (None, Some(3.0)), "3 {operator:?} p");
        }
        for operator in [BinaryOp::LessThan, BinaryOp::LessEqual] {
            assert_eq!(WhereSource::limits(|source| source.param_first(operator, 3.0)), (None, Some(3.0)), "p {operator:?} 3");
            assert_eq!(WhereSource::limits(|source| source.bound_first(3.0, operator)), (Some(3.0), None), "3 {operator:?} p");
        }
        // a constant the source writes as arithmetic: `p > -(1.0 / 4.0)`
        let computed = WhereSource::limits(|source| {
            let (one, four, param) = (source.real(1.0), source.real(4.0), source.param(0));
            let quarter = source.expression(Expression::Binary { operator: BinaryOp::Div, left: one, right: four }, ValueType::F64);
            let below = source.expression(Expression::Unary { operator: UnaryOp::Neg, expression: quarter }, ValueType::F64);
            source.compare(param, BinaryOp::GreaterThan, below)
        });
        assert_eq!(computed, (Some(-0.25), None));
    }

    #[test]
    fn a_conjunction_keeps_the_tightest_bounds_and_skips_what_is_no_bound() {
        let limits = WhereSource::limits(|source| {
            let (low, lower) = (source.param_first(BinaryOp::GreaterEqual, 1.0), source.param_first(BinaryOp::GreaterThan, -4.0));
            let (high, higher) = (source.param_first(BinaryOp::LessEqual, 5.0), source.param_first(BinaryOp::LessThan, 9.0));
            let (param, other) = (source.param(0), source.param(1));
            let below_other = source.compare(param, BinaryOp::LessThan, other);
            [lower, high, higher, below_other].into_iter().fold(low, |all, next| source.compare(all, BinaryOp::And, next))
        });
        assert_eq!(limits, (Some(1.0), Some(5.0)));
        // `p <= 0.4 || p >= 0.6` is no box
        let gap = WhereSource::limits(|source| {
            let (below, above) = (source.param_first(BinaryOp::LessEqual, 0.4), source.param_first(BinaryOp::GreaterEqual, 0.6));
            source.compare(below, BinaryOp::Or, above)
        });
        assert_eq!(gap, (None, None));
    }

    #[test]
    fn a_value_outside_the_box_is_clipped_to_its_end() {
        let limits = WhereBox { lo: Some(1.0), hi: Some(5.0) };
        assert_eq!([0.0, 1.0, 3.0, 9.0].map(|value| limits.clip(value)), [1.0, 1.0, 3.0, 5.0]);
        assert_eq!(WhereBox { lo: Some(1.0), hi: None }.clip(9.0), 9.0);
        assert_eq!(WhereBox::default().clip(-9.0), -9.0);
    }
}
