//! What the run records of each IR node it adds: its type, its continuity and its origin.

use piperine_ir::{ValueEnvironment, Expression, ExpressionRead, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};
use crate::pom::{BodyExpressionId};
use super::Elaboration;

impl<'d, 't> Elaboration<'d, 't> {
    /// Add an expression to the IR, remembering its type (the builder does not hand it back) and
    /// whether it is continuous (`events.rs`).
    pub(in crate::elaboration) fn emit(&mut self, kind: Expression, ty: ValueType, origin: IrOrigin) -> LoweredExpr {
        let kind = self.with_own_operands(kind);
        self.state.values.expression_types.push(ty.clone());
        self.state.values.placed.push(false);
        let continuous = self.continuous_kind(&kind);
        self.state.values.expression_continuous.push(continuous);
        self.state.values.expression_origins.push(origin.clone());
        self.state.builder.expression(kind, ty, origin)
    }

    /// Add a statement to the IR, remembering whether it reads a continuous value.
    pub(in crate::elaboration) fn statement(&mut self, mut stmt: Statement) -> LoweredStmt {
        for operand in stmt.operands_mut() {
            *operand = self.own(*operand);
        }
        let continuous = stmt.operands().iter().any(|e| self.continuous(*e));
        self.state.values.statement_continuous.push(continuous);
        let id = self.state.builder.statement(stmt.clone());
        self.state.values.divergences.note_statement(id, &stmt);
        id
    }

    /// `kind` over operands that are its own.
    fn with_own_operands(&mut self, kind: Expression) -> Expression {
        let operands = kind.operands();
        let own: Vec<LoweredExpr> = operands.iter().map(|operand| self.own(*operand)).collect();
        if own == operands {
            return kind;
        }
        kind.with_operands(&own).unwrap_or(kind)
    }

    /// `expression` for one place that reads it: itself the first time, and then a copy when it reads a place or is a constant,
    /// which computes nothing again. An expression has one parent, so any other value read twice is held in a local by the code that
    /// reads it, and `Ir::check` names the one that is not.
    pub(in crate::elaboration) fn own(&mut self, expression: LoweredExpr) -> LoweredExpr {
        if !std::mem::replace(&mut self.state.values.placed[expression.index()], true) || !self.reads_a_place(expression) {
            return expression;
        }
        let copy = self.read_again(expression);
        self.state.values.placed[copy.index()] = true;
        copy
    }

    /// `expression` for one place that reads it: itself the first time, and then a copy, whatever it computes. For the code of an
    /// event, which runs apart from every other and has no local to hold a value in: its guard, and the names of a function that gives it.
    pub(in crate::elaboration) fn own_copy(&mut self, expression: LoweredExpr) -> LoweredExpr {
        let own = if self.state.values.placed[expression.index()] { self.read_again(expression) } else { expression };
        self.state.values.placed[own.index()] = true;
        own
    }

    /// Each of `places`, the expressions a table of the body holds, made its own ([`Self::own`]).
    pub(in crate::elaboration) fn own_each<'a>(&mut self, places: impl IntoIterator<Item = &'a mut LoweredExpr>) {
        for place in places {
            *place = self.own(*place);
        }
    }

    /// A second read of `expression`: the same value computed again, the statements it runs copied with it, so the locals a block of
    /// it declares are declared again in a block of their own.
    pub(in crate::elaboration) fn read_again(&mut self, expression: LoweredExpr) -> LoweredExpr {
        let Some(form) = self.state.builder.expression_kind(expression).cloned() else { return expression };
        let operands: Vec<LoweredExpr> = form.operands().into_iter().map(|operand| self.read_again(operand)).collect();
        let statements = self.run_again(form.statements());
        let form = form.with_statements(statements);
        let (value_type, origin) = (self.type_of(expression), self.state.values.expression_origins[expression.index()].clone());
        self.emit(form.with_operands(&operands).unwrap_or(form), value_type, origin)
    }

    /// A copy of `statements`, each over operands of its own.
    pub(in crate::elaboration) fn run_again(&mut self, statements: &[LoweredStmt]) -> Vec<LoweredStmt> {
        let mut copies = Vec::with_capacity(statements.len());
        for id in statements {
            let Some(mut statement) = self.state.builder.statement_kind(*id).cloned() else { continue };
            for operand in statement.operands_mut() {
                *operand = self.read_again(*operand);
            }
            copies.push(self.statement(statement));
        }
        copies
    }

    /// Whether `expression` is a constant, a local, a param, a carrier, a probe or a part of one: a second read of it computes
    /// nothing again and places no site.
    pub(in crate::elaboration) fn reads_a_place(&self, expression: LoweredExpr) -> bool {
        let Some(form) = self.state.builder.expression_kind(expression) else { return false };
        match form {
            Expression::Noise(_) | Expression::Block { .. } | Expression::Loop { .. } | Expression::Break(_) | Expression::Return(_) | Expression::Continue => false,
            Expression::Field { .. } | Expression::VariantField { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } => {
                form.operands().iter().all(|operand| self.reads_a_place(*operand))
            }
            form => form.operands().is_empty(),
        }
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
        let reads_continuous = match kind.own_read() {
            ExpressionRead::Probe { .. } | ExpressionRead::Flow(_) | ExpressionRead::Derivative(_) | ExpressionRead::Delay(_) | ExpressionRead::Convolution(_) | ExpressionRead::LastAccepted(_) | ExpressionRead::Noise(_) => true,
            ExpressionRead::Environment(ValueEnvironment::Time | ValueEnvironment::Static | ValueEnvironment::Gmin | ValueEnvironment::SourceScale | ValueEnvironment::Frequency) => true,
            ExpressionRead::Environment(ValueEnvironment::Temperature | ValueEnvironment::TemperatureGiven | ValueEnvironment::Analysis(_)) => false,
            ExpressionRead::Called(function) => self.state.functions.variants.continuous(function),
            ExpressionRead::Nothing | ExpressionRead::Local(_) | ExpressionRead::Param(_) | ExpressionRead::ParamPrevious(_) | ExpressionRead::SessionParameter(_) | ExpressionRead::Fired(_) => false,
            ExpressionRead::Carrier(_) | ExpressionRead::CarrierPrevious(_) | ExpressionRead::CarrierChanged(_) | ExpressionRead::Others(_) | ExpressionRead::Drives(_) => false,
            ExpressionRead::Named(_) | ExpressionRead::Limit(_) | ExpressionRead::Stimulus(_) => false,
        };
        // a form is continuous too when what it evaluates is
        reads_continuous || any(&kind.operands()) || kind.statements().iter().any(|s| self.state.values.statement_continuous.get(s.index()).copied().unwrap_or(false))
    }
}
