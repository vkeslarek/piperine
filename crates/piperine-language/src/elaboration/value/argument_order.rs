//! The order the arguments of a call run in (§3.2.17): the order written, named ones included. The lowering of a call reads its
//! arguments in the order of the parameters, so where the two differ and an argument has an effect, each is held in a local first,
//! in the order written, and the call reads the locals. A call whose arguments have no effect is lowered as it stands.

use piperine_ir::{Expression, ExpressionId as LoweredExpr, Local, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::ValueLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationKind, LanguageItem, PomResolution};
use crate::types::{Callee, CheckedType, RecordArgument};

impl ValueLowering<'_, '_, '_> {
    /// Whether the arguments of the call `call` must be held before it is lowered: one is written before an argument of an earlier
    /// parameter, one has an effect, and one that a local holds is not held yet. A placement is structure, which no order runs; a
    /// scope that holds no locals assigns none.
    pub(in crate::elaboration) fn reorders_arguments(&self, scope: &ElaboratorScope, call: BodyExpressionId) -> bool {
        if scope.digital.no_locals || matches!(self.state.types.callee(call), Some(Callee::Module(_))) {
            return false;
        }
        let written = self.state.design.written_arguments(call);
        let positions = self.parameter_positions(call, &written);
        positions.windows(2).any(|pair| pair[0] > pair[1])
            && written.iter().any(|value| self.has_effect(*value))
            && self.held_operands(call).into_iter().any(|operand| !scope.values.held.contains_key(&operand))
    }

    /// The position of the parameter, or of the field of a named variadic after them (§3.2.12), that each of `written` binds.
    fn parameter_positions(&self, call: BodyExpressionId, written: &[BodyExpressionId]) -> Vec<usize> {
        let slots = self.state.types.binding(call).unwrap_or_default();
        let fields = self.state.types.record_arguments(call).unwrap_or_default();
        let position = |value: &BodyExpressionId| {
            let parameter = slots.iter().position(|slot| *slot == Some(*value));
            parameter.or_else(|| fields.iter().position(|field| matches!(field, RecordArgument::Field { value: given, .. } if given == value)).map(|field| slots.len() + field))
        };
        written.iter().filter_map(position).collect()
    }

    /// Whether running `argument` may write a place or a record, or fault in code of its own: it holds an assignment, a block or a
    /// choice (whose statements may), or a call of a function.
    fn has_effect(&self, argument: BodyExpressionId) -> bool {
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(argument, &mut inside);
        inside.into_iter().any(|expression| match self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Assign { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } => true,
            BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::MethodCall { .. } => true,
            BodyExpressionKind::Call { .. } => !matches!(self.state.types.callee(expression), Some(Callee::CoreFunction(_) | Callee::CoreModule(_))),
            // an operator that runs a written `impl`
            _ => self.state.types.callee(expression).is_some(),
        })
    }

    /// The operands of the call `call` a local holds, its receiver first and its arguments in the order written.
    fn held_operands(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        let receiver = match self.state.design.expression_node(call).kind {
            BodyExpressionKind::MethodCall { receiver, .. } => Some(receiver),
            _ => None,
        };
        let operands = receiver.into_iter().chain(self.state.design.written_arguments(call));
        operands.map(|operand| self.peel_parentheses(operand)).filter(|operand| self.is_held_in_a_local(*operand)).collect()
    }

    /// Whether `operand` is a value a local holds: not a literal, a closure, a variant or a constant, which no argument changes, and
    /// not a text, a function, a node or a handle, which are read by name.
    fn is_held_in_a_local(&self, operand: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(operand).kind {
            BodyExpressionKind::Literal(_) | BodyExpressionKind::Closure { .. } => return false,
            BodyExpressionKind::Path(path) => {
                let resolution = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |segment| segment.resolution);
                if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) || matches!(resolution, PomResolution::Declaration(declaration) if matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Const(_) | DeclarationKind::Variant(_))) {
                    return false;
                }
            }
            _ => {}
        }
        self.typed(operand).is_some_and(|ty| !matches!(ty, CheckedType::Str | CheckedType::Fn(..) | CheckedType::Never) && self.value_type(&ty).is_some())
    }

    /// Holds the operands of the call `call`, their `let`s appended to `out`. `None` after a diagnostic.
    pub(in crate::elaboration) fn hold_written_arguments(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, call: BodyExpressionId) -> Option<()> {
        for operand in self.held_operands(call) {
            if scope.values.held.contains_key(&operand) {
                continue;
            }
            // the value before any `lift`, which the read of the local applies (§3.2.3)
            let value = self.lower_expression_unchecked(scope, operand)?;
            out.append(&mut scope.values.pending);
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("argument${local}"), value_type: self.type_of(value), mutable: false });
            let span = self.state.design.expression_node(operand).span;
            self.bind_let(scope, out, local, value, span);
            scope.values.held.insert(operand, (local, self.continuous(value)));
        }
        Some(())
    }

    /// The read of the local that holds the argument `expr`, when one does.
    pub(in crate::elaboration) fn read_held_argument(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        let (local, continuous) = *scope.values.held.get(&self.peel_parentheses(expr))?;
        let origin = self.expression_origin(expr);
        let read = self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin);
        self.state.values.expression_continuous[read.index()] = continuous;
        Some(read)
    }

    /// The call `call`, whose arguments are not written in the order of the parameters they bind, as a block that runs them in the
    /// order written and then the call. `None` after a diagnostic.
    pub(super) fn lower_in_written_order(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<LoweredExpr> {
        let held = scope.values.held.clone();
        let outer = std::mem::take(&mut scope.values.pending);
        let mut statements = Vec::new();
        let lowered = self.hold_written_arguments(scope, &mut statements, call).and_then(|()| self.lower_expression_unchecked(scope, call));
        statements.append(&mut scope.values.pending);
        scope.values.pending = outer;
        scope.values.held = held;
        let value = lowered?;
        if statements.is_empty() {
            return Some(value);
        }
        let ty: ValueType = self.type_of(value);
        let origin = self.expression_origin(call);
        Some(self.emit(Expression::Block { statements, value: Some(value) }, ty, origin))
    }
}
