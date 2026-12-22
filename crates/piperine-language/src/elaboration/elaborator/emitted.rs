//! What the run records of each IR node it adds: its type, its continuity and its origin.

use piperine_ir::{ValueEnvironment, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};
use crate::pom::{BodyExpressionId};
use super::Elaboration;

impl<'d, 't> Elaboration<'d, 't> {
    /// Add an expression to the IR, remembering its type (the builder does not hand it back) and
    /// whether it is continuous (`events.rs`).
    pub(in crate::elaboration) fn emit(&mut self, kind: Expression, ty: ValueType, origin: IrOrigin) -> LoweredExpr {
        self.state.values.expression_types.push(ty.clone());
        let continuous = self.continuous_kind(&kind);
        self.state.values.expression_continuous.push(continuous);
        self.state.values.expression_origins.push(origin.clone());
        self.state.builder.expression(kind, ty, origin)
    }

    /// Add a statement to the IR, remembering whether it reads a continuous value.
    pub(in crate::elaboration) fn statement(&mut self, stmt: Statement) -> LoweredStmt {
        let continuous = stmt.operands().iter().any(|e| self.continuous(*e));
        self.state.values.statement_continuous.push(continuous);
        let id = self.state.builder.statement(stmt.clone());
        self.state.values.divergences.note_statement(id, &stmt);
        id
    }

    /// The type of an expression already added.
    pub(in crate::elaboration) fn type_of(&self, expr: LoweredExpr) -> ValueType {
        self.state.values.expression_types[expr.index()].clone()
    }

    /// The origin of an expression: where its construct starts.
    pub(in crate::elaboration) fn expression_origin(&self, expr: BodyExpressionId) -> IrOrigin {
        let node = self.state.design.expression_node(expr);
        self.state.locator.origin(self.state.design.declaration_data(node.owner).file, node.span)
    }

    /// Whether the lowered expression `expr` is continuous.
    pub(in crate::elaboration) fn continuous(&self, expr: LoweredExpr) -> bool {
        self.state.values.expression_continuous.get(expr.index()).copied().unwrap_or(false)
    }

    /// Whether an expression of kind `kind`, whose operands are lowered already, is continuous.
    pub(in crate::elaboration) fn continuous_kind(&self, kind: &Expression) -> bool {
        let any = |es: &[LoweredExpr]| es.iter().any(|e| self.continuous(*e));
        match kind {
            Expression::Probe { .. } | Expression::Flow { .. } | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::Environment(ValueEnvironment::Time | ValueEnvironment::Static | ValueEnvironment::Gmin | ValueEnvironment::SourceScale | ValueEnvironment::Frequency) => true,
            Expression::Environment(ValueEnvironment::Temperature | ValueEnvironment::TemperatureGiven | ValueEnvironment::Analysis(_)) | Expression::SessionParameter { .. } | Expression::Fired(_) | Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Param(_) | Expression::ParamPrevious(_) | Expression::Others(_) | Expression::Resolve { .. } | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Carrier(_) | Expression::Previous(_) => false,
            Expression::Unary { expression: expr, .. } | Expression::Cast { expression: expr, .. } | Expression::Table { abscissa: expr, .. } | Expression::TableSlope { abscissa: expr, .. } | Expression::TableDerivative { abscissa: expr, .. } => self.continuous(*expr),
            Expression::CarrierElement { index, .. } | Expression::ElementPrevious { index, .. } | Expression::ElementChanged { index, .. } => self.continuous(*index),
            Expression::Binary { left: lhs, right: rhs, .. } => any(&[*lhs, *rhs]),
            Expression::Unwrap { is, value, .. } => any(&[*is, *value]),
            Expression::Same { first: a, second: b } => any(&[*a, *b]),
            Expression::LevelCast { expression: expr, .. } => self.continuous(*expr),
            Expression::If { condition: cond, then, otherwise } => any(&[*cond, *then, *otherwise]),
            Expression::Block { statements: stmts, value } => stmts.iter().any(|s| self.state.values.statement_continuous.get(s.index()).copied().unwrap_or(false)) || value.is_some_and(|v| self.continuous(v)),
            Expression::Call { function, arguments: args } => self.state.functions.variants.continuous(*function) || any(args),
            Expression::Math { arguments: args, .. } => any(args),
            Expression::Method { receiver, arguments: args, .. } => self.continuous(*receiver) || any(args),
            Expression::Closure { body, .. } => self.continuous(*body),
            Expression::Limit { unlimited: x, limiter: f, seed, .. } => any(&[*x, *f]) || seed.is_some_and(|s| self.continuous(s)),
            Expression::Stimulus { magnitude: mag, phase, .. } => self.continuous(*mag) || phase.is_some_and(|p| self.continuous(p)),
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) | Expression::CallValue { .. } | Expression::Dispatch { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::OptionPack { .. } | Expression::OptionPart { .. } | Expression::Default(_) => {
                any(&kind.operands()) || kind.statements().iter().any(|s| self.state.values.statement_continuous.get(s.index()).copied().unwrap_or(false))
            }
        }
    }
}
