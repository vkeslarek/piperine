//! Value code: POM expressions lowered to the IR node of the same form.
//!
//! One `ElaboratorScope` per owner (a module body, later a function) names the params, nodes and locals
//! an expression may read. A `const` read becomes its folded value; a param read stays a
//! `Param` read, never a number (a host `set` must reach the solver without re-elaboration).
//! An integer expression that reads only literals and constants is folded to one literal, by
//! the rules the compiled code follows (`ConstEval`).

use crate::elaboration::analog::AnalogLowering;
use super::ValueLowering;
use piperine_ir::{BinaryOp, TypeConstant, Expression, ExpressionId as LoweredExpr, FunctionId, Local, MathFn, ValueMethod as IrMethod, IrOrigin, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use crate::elaboration::digital::records::InlinedCall;
use crate::elaboration::digital::references::{ReferenceName, ReferenceSelection};
use super::compound::EnumLayout;
use super::operand_exits::{ExitArms, HeldOperand};
use super::state::OuterCall;
use crate::elaboration::constants::Bindings;
use crate::elaboration::structure::choices::ReducedArm;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::FunctionLowering;
use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::structure::callables::EnvironmentKey;
use crate::refusal::forms::ValueForm;
use crate::elaboration::constants::{CalledOperator, OperatorImplementation};
use crate::msl::Span;
use crate::pom::{BinaryOperator, CallClass, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, BodyPatternKind, PomResolution, BodyStatementId, BodyStatementKind, BodyWalk, SyntaxUnaryOperator};
use crate::types::{Callee, CalleeMethod, CheckedType};
use crate::evaluation::Evaluator;
use super::residual_lowering::ResidualValueLowering;

/// The IR type of a type of the subset.
pub(in crate::elaboration) struct ValueTypes<'a, 'd> {
    pub(in crate::elaboration) arena: &'a super::types::TypeArena,
    /// The function types whose values are held as a number.
    pub(in crate::elaboration) numbered: &'a super::numbered_types::NumberedFunctionTypes,
    /// The check, which knows the fields of a type.
    pub(in crate::elaboration) types: &'a crate::types::Types<'d>,
}

impl ValueTypes<'_, '_> {
    /// `None` for a type no value has in the IR: a node, a module.
    pub(in crate::elaboration) fn of(&self, ty: &CheckedType) -> Option<ValueType> {
        match ty {
            CheckedType::F64 => Some(ValueType::F64),
            CheckedType::F32 => Some(ValueType::F32),
            CheckedType::F16 => Some(ValueType::F16),
            CheckedType::F128 => Some(ValueType::F128),
            CheckedType::Bool => Some(ValueType::Bool),
            // an `Event` held where events are read is whether it fired in the microstep (§13 rule 2, `event_values.rs`)
            CheckedType::Event => Some(ValueType::Bool),
            CheckedType::Unit => Some(ValueType::Unit),
            CheckedType::UnsignedInteger(n) => Some(ValueType::UnsignedInteger(*n)),
            CheckedType::Integer(n) => Some(ValueType::Integer(*n)),
            // a function value the run chooses that belongs to its caller is the number of the function it is (`numbered_functions.rs`)
            CheckedType::Fn(..) if self.numbered.holds(self.types, ty) => Some(super::numbered_functions::NumberedFunctions::value_type()),
            // a `str` taken or given by a closure is the index of its text, as one held by a composite value
            CheckedType::Fn(params, ret, _) => {
                let params: Option<Vec<ValueType>> = params.iter().map(|p| self.part(p)).collect();
                Some(ValueType::Fn(params?, Box::new(self.part(ret)?)))
            }
            // A struct, an enum, a tuple and an array are the arena's entries and their composition.
            // a `str` held by a composite value is the leaf that selects its text (§22.9.1 rule 3)
            CheckedType::Struct(_) | CheckedType::Enum(_) | CheckedType::Tuple(_) | CheckedType::Array(..) => self.arena.of(ty, |part| self.part(part)),
            CheckedType::Node(_) | CheckedType::AnyNode | CheckedType::Module(_) | CheckedType::Carrier { .. } | CheckedType::Str | CheckedType::Never => None,
            // a range is its bounds and an iterator the function of its positions (`sequence_values.rs`)
            CheckedType::Range { element, .. } => self.part(element).map(ValueLowering::range_type),
            CheckedType::Iterator { element, .. } => self.part(element).map(ValueLowering::iterator_type),
            // a record type is the fields of a call, each lowered where it is written (§3.2.13): no value holds one
            CheckedType::Record(_) => None,
            // the elaborator reads types through the substitution (T32): a parameter never reaches the IR
            CheckedType::Param(_) | CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_) | CheckedType::GenericFloat { .. } => None,
        }
    }

    /// The IR type of `ty` as a part of another value: [`Self::of`], and for a `str` the index of its text
    /// (`ValueType::Text`, §22.9.1 rule 3).
    fn part(&self, ty: &CheckedType) -> Option<ValueType> {
        self.of(ty).or_else(|| matches!(ty, CheckedType::Str).then_some(ValueType::Text))
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The IR method a numeric row of Appendix H lowers to; `None` for the rows that lower
    /// elsewhere (`exp`, `ln`, `sqrt`, `abs` of `f64` are `Math`; `checked_*` and the `Option`
    /// and `bool` rows are pairs).
    pub(super) fn ir_method(method: CalleeMethod) -> Option<IrMethod> {
        Some(match method {
            CalleeMethod::Min => IrMethod::Min,
            CalleeMethod::Max => IrMethod::Max,
            CalleeMethod::Clamp => IrMethod::Clamp,
            CalleeMethod::Floor => IrMethod::Floor,
            CalleeMethod::Sin => IrMethod::Sin,
            CalleeMethod::Cos => IrMethod::Cos,
            CalleeMethod::Tan => IrMethod::Tan,
            CalleeMethod::Asin => IrMethod::Asin,
            CalleeMethod::Acos => IrMethod::Acos,
            CalleeMethod::Atan => IrMethod::Atan,
            CalleeMethod::Atan2 => IrMethod::Atan2,
            CalleeMethod::Sinh => IrMethod::Sinh,
            CalleeMethod::Cosh => IrMethod::Cosh,
            CalleeMethod::Tanh => IrMethod::Tanh,
            CalleeMethod::Powf => IrMethod::Powf,
            CalleeMethod::Powi => IrMethod::Powi,
            CalleeMethod::Log10 => IrMethod::Log10,
            CalleeMethod::Log2 => IrMethod::Log2,
            CalleeMethod::Ceil => IrMethod::Ceil,
            CalleeMethod::Round => IrMethod::Round,
            CalleeMethod::Trunc => IrMethod::Trunc,
            CalleeMethod::Fract => IrMethod::Fract,
            CalleeMethod::Signum => IrMethod::Signum,
            CalleeMethod::RemEuclid => IrMethod::RemEuclid,
            CalleeMethod::Hypot => IrMethod::Hypot,
            CalleeMethod::IsNan => IrMethod::IsNan,
            CalleeMethod::IsFinite => IrMethod::IsFinite,
            CalleeMethod::IsInfinite => IrMethod::IsInfinite,
            CalleeMethod::IntegerAbs => IrMethod::IntegerAbs,
            CalleeMethod::Pow => IrMethod::Pow,
            CalleeMethod::SaturatingAdd => IrMethod::SaturatingAdd,
            CalleeMethod::SaturatingSub => IrMethod::SaturatingSub,
            CalleeMethod::SaturatingMul => IrMethod::SaturatingMul,
            CalleeMethod::AbsDiff => IrMethod::AbsDiff,
            CalleeMethod::WrappingAdd => IrMethod::WrappingAdd,
            CalleeMethod::WrappingSub => IrMethod::WrappingSub,
            CalleeMethod::WrappingMul => IrMethod::WrappingMul,
            CalleeMethod::LeadingZeros => IrMethod::LeadingZeros,
            CalleeMethod::TrailingZeros => IrMethod::TrailingZeros,
            CalleeMethod::CountOnes => IrMethod::CountOnes,
            CalleeMethod::RotateLeft => IrMethod::RotateLeft,
            CalleeMethod::RotateRight => IrMethod::RotateRight,
            CalleeMethod::DivEuclid => IrMethod::DivEuclid,
            CalleeMethod::Copysign => IrMethod::Copysign,
            CalleeMethod::MulAdd => IrMethod::MulAdd,
            CalleeMethod::ToDegrees => IrMethod::ToDegrees,
            CalleeMethod::ToRadians => IrMethod::ToRadians,
            CalleeMethod::Cbrt => IrMethod::Cbrt,
            CalleeMethod::ExpM1 => IrMethod::ExpM1,
            CalleeMethod::Ln1p => IrMethod::Ln1p,
            _ => return None,
        })
    }

    /// `expr` lowered, or `None` after the diagnostics of what could not be: the residual the evaluator gives it at the
    /// position the scope stands in (`residual_lowering.rs`). An expression that fails while nothing has been reported is refused
    /// by name here, so no position (a statement, a definition, an event expression, a value input) can drop it silently.
    pub(in crate::elaboration) fn lower_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        let position = scope.values.position;
        let lowered = Evaluator::residual(expr, position, &mut ResidualValueLowering::new(self, scope)).map(|evaluated| evaluated.residual);
        if lowered.is_none() && self.state.diagnostics.is_empty() {
            self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(expr).span, "this expression reached lowering");
        }
        lowered
    }

    /// `expr` lowered as written, form by form: the residual of a position that asks no known value.
    pub(super) fn lower_expression_as_written(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        match self.state.types.lifted(expr).filter(|_| scope.values.payload != Some(expr) && !BodyWalk::new(self.state.design).always_leaves(expr)).cloned() {
            // an argument the checker lifted is the `lift` of its `Lift` impl applied to it (§3.2.3): `Some` of it for a `T?`
            Some(lift) => self.lower_expression_unchecked(scope, expr).and_then(|written| self.lower_lift(scope, expr, &lift, written)),
            None => self.lower_before_its_lift(scope, expr),
        }
    }

    /// `expr` lowered form by form, before any lift the checker recorded on it: one that never gives a value has the type its
    /// position gives it (§1.5.16). `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_before_its_lift(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        let lowered = self.lower_expression_unchecked(scope, expr)?;
        let of_a_choice = scope.values.chosen_operand.is_some() || scope.values.reference_selection.is_some();
        if of_a_choice || !self.state.values.divergences.diverges(lowered) || self.state.types.lifted(expr).is_some() {
            return Some(lowered);
        }
        let wanted = self.typed(expr).filter(|wanted| *wanted != CheckedType::Never).and_then(|wanted| self.computed_value_type(&wanted));
        Some(match wanted {
            Some(wanted) => self.fit_to(lowered, &wanted),
            None => lowered,
        })
    }

    /// Lowers an expression to IR, returning `None` on failure without the caller's fallback diagnostic.
    pub(super) fn lower_expression_unchecked(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        match scope.values.held.get(&expr) {
            None => {}
            Some(held) => {
                let held = held.clone();
                return self.read_held_operand(scope, expr, held);
            }
        }
        if let Some(index) = scope.digital.array_indexes.get(&expr).copied() {
            return self.read_held_operand(scope, expr, HeldOperand::Value(index));
        }
        if BodyWalk::new(self.state.design).an_operand_leaves(expr) {
            let origin = self.expression_origin(expr);
            return self.lower_left_by_an_operand(scope, expr, origin);
        }
        if self.reads_an_unsettled_operand(scope, expr) {
            return self.lower_after_operands(scope, expr);
        }
        let leaving = self.operands_that_may_end_a_call(scope, expr);
        if !leaving.is_empty() {
            return self.lower_unless_an_operand_ends(scope, expr, &leaving);
        }
        if self.reorders_arguments(scope, expr) {
            return self.lower_in_written_order(scope, expr);
        }
        let node = self.state.design.expression_node(expr).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        let origin = self.expression_origin(expr);
        // Where a reference is being bound, an expression that gives it is lowered as the pair of the place it names, and a call
        // that does not is a value of its own (`digital/references.rs`).
        let selects = scope.values.reference_selection.as_ref().map(|selection| selection.selects(expr) && self.typed(expr) != Some(CheckedType::Never) && !BodyWalk::new(self.state.design).always_leaves(expr));
        match (selects, &node.kind) {
            (Some(true), BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Parenthesized(_)) => {}
            (Some(true), BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. }) => {
                if !self.digital().note_returned_references(scope, expr) {
                    return None;
                }
            }
            (Some(true), _) => return self.digital().lower_selected_place(scope, expr),
            (Some(false), BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Closure { .. }) => {
                let selection = scope.values.reference_selection.take();
                let lowered = self.lower_expression_unchecked(scope, expr);
                scope.values.reference_selection = selection;
                return lowered;
            }
            _ => {}
        }
        // a field of a bundle the run chose is read of each under the test that chose it (`structure/bundle_references.rs`); under a
        // probe a node field is the probe of it
        let probed = scope.values.chosen_operand.as_ref().is_some_and(|chosen| chosen.value_type_of(expr).is_some());
        if !probed && let Some(name) = self.structure().bundle_read_by(scope, expr) {
            return self.structure().lower_over_bundle(scope, name, |structure, scope| structure.values().lower_expression(scope, expr));
        }
        // Under a probe of a node chosen at run time, the choice gives the probe: an arm that names a node is the probe of it
        // (`node_choice.rs`).
        let chosen = scope.values.chosen_operand.as_ref().and_then(|chosen| chosen.value_type_of(expr));
        if chosen.is_some()
            && !matches!(node.kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Parenthesized(_))
            && self.analog().node_function(expr).is_none()
        {
            return self.analog().lower_chosen_node(scope, expr);
        }
        // `!` is no value: a diverging expression is `()` until its position gives it a type (`exits.rs`).
        let typed = match self.typed(expr) {
            // a cast to a width a call computes over a const parameter has its type once the call is evaluated
            Some(CheckedType::GenericInteger { .. }) => match self.state.constants.settled_type(expr) {
                Ok(settled) => settled,
                Err(fault) => {
                    self.const_fault(&fault, "the width of a cast");
                    return None;
                }
            },
            typed => typed,
        };
        let ty = match typed {
            _ if chosen.is_some() => chosen,
            _ if selects == Some(true) => Some(ReferenceSelection::value_type()),
            Some(CheckedType::Never) => Some(ValueType::Unit),
            // a name of a value with a node in a part is read by a pattern, a probe or a call that names it, never as a value (§3.1.5)
            Some(_) if self.names_held_nodes(scope, expr) => None,
            // an instance of a generic type that only a module's parameters name (`A<N>` under `M<2>`) is entered in the
            // IR's types where its first value is read
            other => other.and_then(|t| {
                self.register_instances(&t);
                self.computed_value_type(&t).filter(|_| t.array_past_limit().is_none())
            }),
        };
        // an exit has no value where it stands, whatever its position holds: a node a pattern names, too
        let leaves = matches!(node.kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Break(_) | BodyExpressionKind::Continue);
        let ty = ty.or_else(|| leaves.then_some(ValueType::Unit));
        let Some(ty) = ty else {
            let checked = self.typed(expr);
            self.refuse_type_with_no_value(file, node.span, checked.as_ref());
            return None;
        };
        // a value of a closure group lowered as an enum over its leaves has that enum's type (`leaf_values.rs`)
        let ty = self.grouped_type(scope, expr).unwrap_or(ty);
        // a function item of such a group is the variant of its leaf
        if matches!(node.kind, BodyExpressionKind::Path(_)) && self.is_leaf_site(scope, expr) {
            return self.lower_leaf(scope, expr, origin);
        }
        // An event read as a `bool` is `fired(k)` (§13 rules 2 and 9, `event_reads.rs`); one a local holds, or a choice among
        // them, is the `bool` it was evaluated to, lowered form by form below (`event_values.rs`).
        if (self.state.types.event_read(expr) || self.typed(expr) == Some(CheckedType::Event)) && !self.digital().event_is_held(scope, expr) {
            return self.digital().lower_event_read(scope, expr);
        }
        // a text known here is its place in the table; one chosen at run time is lowered form by form below
        if ty == ValueType::Text && let Some(text) = self.digital().text_of(scope, expr) {
            let index = self.state.builder.text(&text);
            return Some(self.emit(Expression::Integer(i128::from(index)), ty, origin));
        }
        if let Some(folded) = self.lower_folded_expression(scope, expr, &ty, &origin) {
            return folded;
        }
        // a range or an iterator written here, or a name that stands for one, as a value (`sequence_values.rs`)
        if let Some(sequence) = self.lower_sequence_value(scope, expr, &ty, &origin) {
            return sequence;
        }
        match &node.kind {
            BodyExpressionKind::Literal(_) => self.lower_literal(expr, ty, origin),
            BodyExpressionKind::Parenthesized(inner) => self.lower_expression(scope, *inner),
            BodyExpressionKind::Path(_) => self.lower_path(scope, expr, ty, origin),
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } if self.digital().may_reach_no_element(scope, expr) => Some(self.digital().fault_of_no_element(&ty, &origin)),
            BodyExpressionKind::Field { expression: recv, name, .. } => self.lower_field_expression(scope, expr, *recv, &name.text, ty, origin),
            BodyExpressionKind::Struct { path, fields, .. } => self.lower_struct_expression(scope, expr, *path, fields, ty, origin),
            BodyExpressionKind::Tuple(items) => self.lower_tuple(scope, items, ty, origin),
            BodyExpressionKind::Array(items) => self.lower_array(scope, items, ty, origin),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => self.lower_array_repeat(scope, (*elem, *len), origin),
            BodyExpressionKind::Index { expression: base, index } => self.lower_index(scope, expr, *base, *index, origin),
            // `||` and `&&` the checker resolved to the `impl` function of `LogicalOr` or `LogicalAnd` pass the right operand as a closure
            BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left: lhs, right: rhs } if let Some(Callee::Method(function)) = self.state.types.callee(expr) => self.lower_logical_call(scope, expr, function, (*lhs, *rhs), origin),
            // an operator the checker resolved to the `impl` function of an operator trait is a call of it (Appendix H.10)
            BodyExpressionKind::Unary { expression: operand, .. } if let Some(Callee::Method(function)) = self.state.types.callee(expr) => self.lower_method_call(scope, expr, function, *operand, &[], origin),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } if let Some(Callee::Method(function)) = self.state.types.callee(expr) => self.lower_method_call(scope, expr, function, *lhs, &[*rhs], origin),
            // `||` and `&&` on a type parameter: the `impl` the instance picks, the right operand passed as its closure (H.10)
            BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left: lhs, right: rhs } if let Some(Callee::Bound { item }) = self.state.types.callee(expr) && matches!(self.bound_operator_implementation(expr, *lhs), Some(OperatorImplementation::Written)) => self.lower_bound_logical_call(scope, expr, item, (*lhs, *rhs), origin),
            // an operator on a type parameter is the trait function its bound gives, which the instance dispatches to its `impl`
            BodyExpressionKind::Unary { expression: operand, .. } if let Some(Callee::Bound { item }) = self.state.types.callee(expr) && matches!(self.bound_operator_implementation(expr, *operand), Some(OperatorImplementation::Written)) => self.lower_bound_call(scope, expr, item, *operand, &[], origin),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } if let Some(Callee::Bound { item }) = self.state.types.callee(expr) && matches!(self.bound_operator_implementation(expr, *lhs), Some(OperatorImplementation::Written)) => self.lower_bound_call(scope, expr, item, *lhs, &[*rhs], origin),
            // an operator through a bound that no impl and no derive gives for the instance's type is refused by name, never run as the structural one
            BodyExpressionKind::Unary { expression: operand, .. } | BodyExpressionKind::Binary { left: operand, .. } if matches!(self.state.types.callee(expr), Some(Callee::Bound { .. })) && matches!(self.bound_operator_implementation(expr, *operand), Some(OperatorImplementation::Missing)) => {
                self.internal_error("the checker met this bound with an impl the instance does not have");
                None
            }
            // `||` and `&&` of a struct or an enum with no chosen `impl` is never lowered as the `bool` operator: refused by name
            BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left: lhs, .. } if matches!(self.typed(*lhs), Some(CheckedType::Struct(_) | CheckedType::Enum(_))) => {
                let span = self.state.design.expression_node(expr).span;
                self.broken_invariant(scope.values.file, span, "a method call reached lowering");
                None
            }
            BodyExpressionKind::Unary { op, expression: operand } => self.lower_unary(scope, *op, *operand, ty, origin),
            BodyExpressionKind::Binary { op, left: lhs, right: rhs } => self.lower_engine_binary(scope, (expr, *op), (*lhs, *rhs), ty, origin),
            // an `if let` over a value known at elaboration whose arm makes structure: the arm it takes (`choices.rs`)
            BodyExpressionKind::If { condition: cond, then, else_ } if matches!(self.state.design.expression_node(*cond).kind, BodyExpressionKind::Let { .. }) => match self.structure().reduced_arm_of(scope, expr) {
                Some(arm) => {
                    let holds = arm.position == 0;
                    let outside = arm.enter(scope);
                    let lowered = self.lower_folded_if(scope, expr, holds, &then.statements, *else_, origin);
                    outside.restore(scope);
                    lowered
                }
                None => self.lower_if_let(scope, *cond, then, *else_, ty, origin),
            },
            // A condition that reads only key params and constants is folded: only the arm it
            // selects is lowered (`structural.rs`, §11 rule 3).
            BodyExpressionKind::If { condition: cond, then, else_ } if let Some(holds) = self.analog().folded_decision(scope, *cond).or_else(|| self.structure().reduced_arm_of(scope, expr).map(|taken| taken.position == 0)) => self.lower_folded_if(scope, expr, holds, &then.statements, *else_, origin),
            BodyExpressionKind::If { condition: cond, then, else_ } => self.lower_if(scope, expr, *cond, &then.statements, *else_, ty, origin),
            BodyExpressionKind::Block(block) => self.lower_block(scope, file, &block.statements, node.span),
            BodyExpressionKind::Assign { .. } => self.lower_assignment_expression(scope, expr, origin),
            BodyExpressionKind::While { condition: cond, body } => self.lower_looped(scope, false, origin.clone(), |values, scope| values.lower_while(scope, *cond, body, origin)),
            BodyExpressionKind::Loop { body } => {
                let never_ends = matches!(self.typed(expr), Some(CheckedType::Never));
                self.lower_looped(scope, never_ends, origin.clone(), |values, scope| values.lower_loop(scope, body, ty, never_ends, origin))
            }
            BodyExpressionKind::For { pattern: pat, iter, body } => self.lower_looped(scope, false, origin.clone(), |values, scope| values.lower_for(scope, *pat, *iter, body, origin)),
            BodyExpressionKind::Break(value) => self.lower_break(scope, *value, node.span, origin),
            BodyExpressionKind::Continue => self.lower_continue(scope, origin),
            BodyExpressionKind::Return(value) => self.lower_return(scope, *value, node.span, origin),
            // `?` the checker resolved to the `impl` function of `Try` for a model's own type is the call of it
            BodyExpressionKind::Try(inner) if let Some(Callee::Method(function)) = self.state.types.callee(expr) => self.lower_try_impl(scope, expr, function, *inner, node.span, origin),
            BodyExpressionKind::Try(_) => {
                self.internal_error("a `?` whose `Try` impl the checker did not record");
                None
            }
            // an operator written by its trait's function (`Add::add(a, b)`, `a.add(b)`) that the engine runs is that operator (H.10 rule 5)
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if let Some(operator) = self.state.constants.called_operator(expr) => match operator {
                CalledOperator::Unary(op, operand) => self.lower_unary(scope, op, operand, ty, origin),
                CalledOperator::Binary(op, lhs, rhs) => self.lower_engine_binary(scope, (expr, op), (lhs, rhs), ty, origin),
            },
            BodyExpressionKind::Call { arguments: args, class, .. } => self.lower_call(scope, expr, &args.iter().map(|a| a.value).collect::<Vec<_>>(), *class, ty, origin),
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, method: method_name, .. } => self.lower_method_expression(scope, expr, *recv, &args.iter().map(|a| a.value).collect::<Vec<_>>(), &method_name.text, ty, origin),
            BodyExpressionKind::Cast { expression: operand, .. } => self.lower_cast(scope, expr, *operand, ty, origin),
            // A scrutinee over the key params folds: only the arm it selects is lowered (`structural.rs`).
            BodyExpressionKind::Match { scrutinee, arms } if let Some(selected) = self.analog().folded_selection(scope, *scrutinee, arms).map(ReducedArm::at).or_else(|| self.structure().reduced_arm_of(scope, expr)) => {
                let body = arms[selected.position].body;
                let outside = selected.enter(scope);
                let lowered = self.lower_expression(scope, body);
                outside.restore(scope);
                lowered
            }
            BodyExpressionKind::Match { scrutinee, arms } => self.lower_decided_match(scope, *scrutinee, arms, ty, origin),
            BodyExpressionKind::Closure { params, body, .. } => self.lower_closure(scope, expr, params, *body, origin),
            _ => {
                self.broken_invariant(file, node.span, "an expression that gives no value here reached lowering");
                None
            }
        }
    }

    /// The read of an integer name whose value is known (`names_known_value`), or a method of a module type run on the
    /// template its param holds (§3.1.4, §8.4.5), folded at elaboration: the fold's result (`None` after a diagnostic), or
    /// `None` when `expr` is neither.
    fn lower_folded_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: &ValueType, origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        if ty.is_integer() && self.names_known_value(expr) {
            // the value as written: the caller lifts what it lowered, so a lifted argument is not folded through its `lift` twice
            return Some(match self.state.constants.written_value(expr, &Bindings::new()) {
                Ok(value) => Some(self.constant_expression(value, ty.clone(), origin.clone())),
                Err(fault) => {
                    self.const_fault(&fault, "a constant expression");
                    None
                }
            });
        }
        // a method of a module type (`fet.gain()`, `N: Mosfet`) runs at elaboration on the template the param holds (§3.1.4, §8.4.5)
        if let Some(called) = self.lower_receiver_method(scope, expr, origin) {
            return Some(called);
        }
        // a part of a param that holds a template or a `str` beside it (`p.1` of `(str, f64)`): the param is a value of the elaboration, so
        // its part is one (`structure/templates.rs`)
        if self.is_part_of_held_param(expr) {
            let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
            return Some(match self.structure().fold_param_value(expr, &bindings) {
                Ok(value) => Some(self.constant_expression(value, ty.clone(), origin.clone())),
                Err(fault) => {
                    self.const_fault(&fault, "a part of a param fixed at elaboration");
                    None
                }
            });
        }
        if self.is_template_method(expr) {
            let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
            return Some(match self.state.constants.value(expr, &bindings) {
                Ok(value) => Some(self.constant_expression(value, ty.clone(), origin.clone())),
                Err(fault) => {
                    self.const_fault(&fault, "a method of a template");
                    None
                }
            });
        }
        None
    }

    /// A unary `-` or `!`.
    fn lower_unary(&mut self, scope: &mut ElaboratorScope, op: SyntaxUnaryOperator, operand: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let op = match op {
            SyntaxUnaryOperator::Neg => UnaryOp::Neg,
            SyntaxUnaryOperator::Not => UnaryOp::Not,
        };
        let operand = self.lower_expression(scope, operand)?;
        Some(self.emit(Expression::Unary { operator: op, expression: operand }, ty, origin))
    }

    /// The binary operator `op` at `expr` that the engine runs, over the operands `lhs` and `rhs`: a comparison of two texts known here is its
    /// answer, `==` and `!=` over a derive whose parts some written impl compares go part by part, each through its own impl (H.8
    /// rule 2), and any other is the operator of the values.
    fn lower_engine_binary(&mut self, scope: &mut ElaboratorScope, (expr, op): (BodyExpressionId, BinaryOperator), (lhs, rhs): (BodyExpressionId, BodyExpressionId), ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let is_equality = matches!(op, BinaryOperator::Eq | BinaryOperator::Ne);
        let is_ordering = matches!(op, BinaryOperator::LessThan | BinaryOperator::LessEqual | BinaryOperator::GreaterThan | BinaryOperator::GreaterEqual);
        if is_equality && self.equality_compares_by_parts(lhs) {
            return self.lower_equality_by_parts(scope, expr, op, (lhs, rhs), origin);
        }
        if (is_equality || is_ordering) && matches!(self.typed(lhs), Some(CheckedType::Str)) && self.digital().is_text_known(scope, lhs) && self.digital().is_text_known(scope, rhs) {
            return self.digital().lower_text_comparison(scope, op, lhs, rhs, origin);
        }
        self.lower_binary(scope, op, lhs, rhs, ty, origin)
    }

    /// A binary operator of two values; the right operand of `&&` and `||` is conditional exactly like an `if` arm.
    fn lower_binary(&mut self, scope: &mut ElaboratorScope, op: BinaryOperator, lhs: BodyExpressionId, rhs: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // The right operand of `&&`/`||` runs only when the left does not decide: it is
        // conditional exactly like an `if` arm.
        let short_circuit = matches!(op, BinaryOperator::And | BinaryOperator::Or);
        let lhs = self.lower_expression(scope, lhs);
        // the right operand is the closure `|| rhs` (H.10): one its `return` or `?` leaves is made and called
        let rhs = match short_circuit {
            true if self.leaves_early(rhs) => self.lower_operand_call(scope, rhs, origin.clone()),
            true => self.lower_in_block(scope, |values, scope| values.lower_expression(scope, rhs)),
            false => self.lower_expression(scope, rhs),
        };
        let (lhs, rhs) = (lhs?, rhs?);
        let op = Self::binary_op(op);
        Some(self.emit(Expression::Binary { operator: op, left: lhs, right: rhs }, ty, origin))
    }

    /// An `if` whose condition reads only key params and constants: only the arm it selects is lowered (`structural.rs`,
    /// §11 rule 3).
    fn lower_folded_if(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, holds: bool, then: &[BodyStatementId], else_: Option<BodyExpressionId>, origin: IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(expr);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        if holds {
            return self.lower_block(scope, file, then, span);
        }
        match else_ {
            Some(else_) => self.lower_expression(scope, else_),
            None => Some(self.emit(Expression::Unit, ValueType::Unit, origin)),
        }
    }

    /// An `if` with both arms lowered, each under its own condition.
    fn lower_if(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, cond: BodyExpressionId, then: &[BodyStatementId], else_: Option<BodyExpressionId>, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(expr);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        let cond = self.lower_expression(scope, cond);
        scope.values.decisions += 1;
        let arm = AnalogLowering::enter_arm(scope, cond, true);
        let then = self.lower_block(scope, file, then, span);
        AnalogLowering::leave_arm(scope, arm);
        let arm = AnalogLowering::enter_arm(scope, cond, false);
        let otherwise = match else_ {
            Some(else_) => self.lower_in_block(scope, |values, scope| values.lower_expression(scope, else_)),
            None => Some(self.emit(Expression::Unit, ValueType::Unit, origin.clone())),
        };
        AnalogLowering::leave_arm(scope, arm);
        scope.values.decisions -= 1;
        let (cond, then, otherwise) = (cond?, then?, otherwise?);
        let (then, otherwise) = (self.fit_to(then, &ty), self.fit_to(otherwise, &ty));
        let whole = self.emit(Expression::If { condition: cond, then, otherwise }, ty, origin);
        self.note_branch(whole, cond, then, otherwise);
        Some(whole)
    }

    /// The call `expr` of the engine's row `row` of Appendix H on `recv`, by the dot or by the method's path: a loop over a
    /// sequence, a math function, an IR method, or a row whose result is an `Option`.
    fn lower_method_row(&mut self, scope: &mut ElaboratorScope, (expr, row): (BodyExpressionId, CalleeMethod), recv: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        if row.is_sequence_row() {
            return self.lower_sequence_method(scope, expr, row, recv, args, ty, origin);
        }
        let f = match row {
            CalleeMethod::Exp => MathFn::Exp,
            CalleeMethod::Ln => MathFn::Ln,
            CalleeMethod::Sqrt => MathFn::Sqrt,
            CalleeMethod::Abs => MathFn::Abs,
            row if Self::ir_method(row).is_some() => {
                let method = Self::ir_method(row)?;
                let receiver = self.lower_expression(scope, recv);
                let mut lowered = Vec::new();
                for arg in args {
                    lowered.push(self.lower_expression(scope, *arg));
                }
                let (receiver, args) = (receiver?, lowered.into_iter().collect::<Option<Vec<_>>>()?);
                return Some(self.emit(Expression::Method { method, receiver, arguments: args }, ty, origin));
            }
            CalleeMethod::Unwrap => return self.lower_unwrap(scope, recv, ty, origin),
            // the rows whose result is a `T?` (`checked_*`, `then`, `then_some`, `first`, `last`, `get`)
            _ => return self.lower_option_row(scope, expr, row, recv, args, ty, origin),
        };
        let recv = self.lower_expression(scope, recv)?;
        Some(self.emit(Expression::Math { function: f, arguments: vec![recv] }, ty, origin))
    }

    /// A field read: of a struct or tuple value, of one element of an array of bundles, or of a node of a bundle.
    fn lower_field_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, recv: BodyExpressionId, name: &str, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // `self.m` in the `count` of an `InstanceMultiplicity`: the param of the instance, a value of the run (`multipliers.rs`)
        if let Some(instance) = self.analog().instance_receiver(scope, recv) {
            return self.structure().lower_receiver_param(scope, instance, (expr, name), ty, origin);
        }
        // a name the result of an instance does not have is an item of its module (§8.2.8)
        if self.is_part_of_value(recv, name) && self.structure().bundle_leaf(scope, expr).is_none() {
            return self.lower_field_value(scope, recv, name, ty, origin);
        }
        // a field of an element of an array of bundles (`ps[k].b`) is one element of its leaf (struct of arrays, `elements.rs`)
        if self.structure().is_bundle_element_field(scope, expr) {
            return self.structure().lower_bundle_element(scope, expr, origin);
        }
        self.structure().lower_field(scope, expr, ty, origin)
    }

    /// A method call, by what the checker resolved it to: a method of the project, a method through a bound, a row of the
    /// sequence methods, a read of a built-in, or a row of Appendix H.
    fn lower_method_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], name: &str, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(row) = self.state.constants.called_row(expr) {
            return self.lower_method_row(scope, (expr, row), recv, args, ty, origin);
        }
        if let Some(Callee::Method(function)) = self.state.types.callee(expr) {
            return self.lower_method_call(scope, expr, function, recv, args, origin);
        }
        if let Some(Callee::Bound { item }) = self.state.types.callee(expr) {
            return self.lower_bound_call(scope, expr, item, recv, args, origin);
        }
        if let Some(builtin) = self.state.types.builtin(expr) {
            return self.digital().lower_builtin_read(scope, expr, builtin, recv, ty, origin);
        }
        // `x.encode()` of a `T: Repr` parameter has no method row: its levels are written out per instance
        if args.is_empty() && let Some(levels) = self.lower_parameter_encode(scope, expr, recv, name, origin) {
            return levels;
        }
        let node = self.state.design.expression_node(expr);
        let file = self.state.design.declaration_data(node.owner).file;
        self.broken_invariant(file, node.span, "a method outside the catalogue reached lowering");
        None
    }

    /// A literal, folded to its constant as written: `lower_expression` lifts the value it lowered, so a lifted argument is not
    /// folded through its `lift` twice.
    fn lower_literal(&mut self, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        match self.state.constants.written_value(expr, &Bindings::new()) {
            Ok(value) => Some(self.constant_expression(value, ty, origin)),
            Err(fault) => {
                self.const_fault(&fault, "a literal");
                None
            }
        }
    }

    /// An `as` cast of `operand` to the type of the expression.
    fn lower_cast(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, operand: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // a type to the same type is the value: a definition, not an impl (§1.4.5)
        if self.is_cast_to_its_own_type(expr, operand) {
            return self.lower_expression(scope, operand);
        }
        let operand = self.lower_expression(scope, operand)?;
        Some(self.emit(Expression::Cast { expression: operand, to: ty.clone() }, ty, origin))
    }

    /// Whether the cast `expr` of `operand` is to the operand's own type, which gives the value (§1.4.5).
    pub(super) fn is_cast_to_its_own_type(&self, expr: BodyExpressionId, operand: BodyExpressionId) -> bool {
        matches!((self.typed(operand), self.typed(expr)), (Some(from), Some(to)) if from == to)
    }

    /// A `match` that is a decision of the code it sits in.
    fn lower_decided_match(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, arms: &[crate::pom::BodyArm], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        scope.values.decisions += 1;
        let lowered = self.lower_match(scope, scrutinee, arms, ty, origin);
        scope.values.decisions -= 1;
        lowered
    }

    /// A read of a param of the module: its index in the body, the constant its placement bound, or the value it was given
    /// read in place.
    fn lower_param_path(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        match (scope.values.params.get(&decl), self.state.structure.frames.get(scope.values.frame).and_then(|f| f.params.get(&decl)).copied()) {
            (Some(index), _) if scope.values.frame == 0 => {
                let read = scope.values.param_locals.get(index).map_or(Expression::Param(*index), |local| Expression::Local(*local));
                Some(self.emit(read, ty, origin))
            }
            // A param of a hoisted module is the constant its placement bound (`hoist.rs`).
            (_, Some(value)) => Some(self.constant_expression(value, ty, origin)),
            // a param of a reach frame whose given value does not fold is read in place (`reach/placement_params.rs`)
            _ if scope.values.frame != 0 && self.state.structure.frames.get(scope.values.frame).is_some_and(|frame| frame.deferred_params.contains_key(&decl)) => self.structure().lower_deferred_param(scope, decl),
            // a placement of the frame that leaves the param out (`reach/fields.rs`)
            _ if scope.values.frame != 0 => {
                self.structure().report_unbound_param(scope, scope.values.frame, decl, span);
                None
            }
            _ => {
                self.internal_error("a param of another module read by its name");
                None
            }
        }
    }

    /// A read of a port or a signal: an element of the carrier a generation made, the carrier itself, the expression a
    /// hoisted module's caller gave it, or the empty array.
    pub(in crate::elaboration) fn lower_carrier_path(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        // the signal's own name in its `where` is the value being committed (§5.1.11)
        if let Some((signal, value)) = scope.values.committed_value
            && signal == decl
        {
            return Some(value);
        }
        // a carrier declared inside generation, read inside its loops, is the iteration's element (§8.2.23)
        if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Signal(_)) && !self.digital().generated_carrier_levels(scope, expr).is_empty() {
            return match self.digital().element_lookup(scope, expr) {
                crate::elaboration::digital::elements::ElementLookup::Found(element) => Some(self.digital().carrier_element_read(scope, element, origin)),
                crate::elaboration::digital::elements::ElementLookup::Part(run) => Some(self.digital().run_read(scope, &run, &origin)),
                _ => None,
            };
        }
        let separate = self.digital().separate_array(scope.values.frame, decl);
        let carrier = if separate.is_none() { self.structure().frame_carrier(scope.values.frame, decl) } else { None };
        self.digital().whole_array(scope.values.frame, decl, scope.values.file, span)?;
        if let Some((base, shape)) = separate {
            return Some(self.digital().whole_read(scope, base, shape, &origin));
        }
        match (carrier, self.structure().input_of(scope, decl)) {
            (Some(index), _) if self.state.digital.structure.carriers[index as usize].count.is_some() => self.digital().whole_array_read(scope, decl, index, origin),
            (Some(index), _) => Some(self.digital().carrier_read(index, origin)),
            // one that reads a local of the block: the local its placement bound (`analog/placement_inputs.rs`)
            (None, Some(Some(_))) if let Some(local) = self.analog().placed_input(scope, decl) => Some(self.emit(Expression::Local(local), ty, origin)),
            // A value input of a hoisted module: the caller's expression, in the caller's frame.
            (None, Some(Some(given))) => self.structure().in_caller(scope, |this, scope| this.values().lower_expression(scope, given)),
            // A value input its placement leaves out: `Omittable::omitted()` of its type (§3.2.2).
            (None, Some(None)) => self.structure().lower_omitted_input(scope, decl),
            // a value input of an instance that keeps its own body: the param it is (`hoist.rs`)
            (None, None) if scope.values.frame == 0 && let Some(index) = scope.values.params.get(&decl).copied() => Some(self.emit(Expression::Param(index), ty, origin)),
            // an array of carriers of length 0 read whole is the empty array (§1.2.3)
            (None, None) if self.state.structure.frames.get(scope.values.frame).is_some_and(|f| f.empty_arrays.contains(&decl)) => Some(self.emit(Expression::Array(Vec::new()), ty, origin)),
            (None, None) => {
                self.broken_invariant(scope.values.file, span, "a node or a port read as a value reached lowering");
                None
            }
        }
    }

    /// A read of a function parameter or a binding: the constant of the unrolled iteration or call, the carrier a handle was
    /// bound to, a local, a `let` of the body written in generation or not, or a block-local `let` read as its source.
    pub(in crate::elaboration) fn lower_binding_path(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        // a name that stands for a function value whose body its caller writes out is read as its number (`numbered_functions.rs`)
        if let Some(callable) = scope.digital.emitting.get(&decl).cloned() {
            return self.number_function(scope, (expr, callable), origin);
        }
        // The loop variable of an unrolled analog loop and the parameter of an expanded recursion
        // are the constant of this iteration or call (`unroll.rs`).
        if let Some(value) = scope.analog.values.get(&decl).copied() {
            return Some(self.own_copy(value));
        }
        // a name that stands for a source that holds an event (`event_values.rs`)
        if let Some(value) = self.digital().event_source_value(scope, decl) {
            return value;
        }
        if let Some(read) = self.read_bound_reference(scope, decl, &origin) {
            return read;
        }
        if let Some(value) = scope.values.unrolled.get(decl) {
            return Some(self.constant_expression(value, ty, origin));
        }
        match scope.values.local_index.get(&decl) {
            Some(index) => {
                let ty = scope.values.locals[*index as usize].value_type.clone();
                Some(self.emit(Expression::Local(*index), ty, origin))
            }
            // a `let` written in generation: the iteration's value inside its loops, the array of them outside (§8.2.23)
            None if self.body_let_source(decl).is_some() && self.state.structure.generated.of(self.state.design.declaration_data(decl).parent?).is_some() => self.structure().lower_generated_let(scope, expr, decl, ty, origin),
            // A module-body `let`: bound once by the root that reads it (Appendix C.1.1, `bound_lets.rs`, `hoist.rs`).
            None if self.body_let_source(decl).is_some() => self.lower_body_binding(scope, decl, origin),
            // a closure that differentiates stands for its source, read among the names it was bound among
            None if scope.values.callable_environments.contains_key(&decl) => {
                let source = scope.values.let_sources.get(&decl).copied()?;
                self.analog().in_callable_environment(scope, Some(decl), |analog, scope| analog.values().lower_expression(scope, source))
            }
            // A `let` that holds no value of its own stands for its source expression, in code that binds no local
            None if (scope.digital.no_locals || scope.values.inline_lets || self.holds_function_in_a_module_body(decl)) && scope.values.let_sources.contains_key(&decl) => self.read_let_source(scope, decl),
            None => {
                self.broken_invariant(scope.values.file, span, "a name with no value here reached lowering");
                None
            }
        }
    }

    /// A reference read: the carrier the parameter or the `let` `decl` of a reference type stands for (`references.rs`). `None` where
    /// `decl` stands for none.
    fn read_bound_reference(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId, origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        if !self.state.types.handle(decl) {
            return None;
        }
        if let Some(reference) = scope.digital.references.get(&ReferenceName::Declared(decl)).cloned() {
            return Some(self.digital().read_reference(scope, &reference, origin.clone()));
        }
        let bound = scope.digital.handles.get(&decl).copied()?;
        Some(self.digital().read_written_element(scope, bound, origin))
    }

    /// The internal error of a function or a closure that holds a site or writes a record of its caller read as a value where no number
    /// stands for it: every type of one that is a value of the run is held as a number (`numbered_types.rs`).
    pub(super) fn site_value_without_a_number(&mut self) -> Option<LoweredExpr> {
        self.internal_error("a function value whose body belongs to the code that calls it is read as a value, and its type is held as no number");
        None
    }

    /// The IR function `request` gives for the call `call`: a diagnostic of its body, in another file than the call's, is labelled with
    /// the call. `None` after a diagnostic.
    pub(super) fn reached_function(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, request: impl FnOnce(&mut FunctionLowering<'_, '_, '_>) -> Option<(FunctionId, ValueType)>) -> Option<(FunctionId, ValueType)> {
        let before = self.state.diagnostics.len();
        let given = request(&mut self.functions());
        if self.state.diagnostics.len() > before {
            let written = OuterCall { file: scope.values.file, span: self.state.design.expression_node(call).span };
            self.label_first_call(before, scope.values.file, scope.values.called_from.unwrap_or(written));
        }
        given
    }

    /// A call: of a function of the reachable set (one `Call` node, the function lowered once
    /// however many bodies call it), or of a core primitive or a probe (see `analog.rs`).
    fn lower_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyExpressionId], class: CallClass, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        // `Reversible::rev(r)`, `Range::contains(r, x)` (§3.7.8): a method of the engine called by its path is the method call
        if let Some(row) = self.state.constants.called_row(expr)
            && let Some((receiver, rest)) = args.split_first()
        {
            return self.lower_method_row(scope, (expr, row), *receiver, rest, ty, origin);
        }
        // `logic`, `matches_bits`, `table_model`, `parse_table` and `parse_hex` read the characters of a `str`: typed as any generic
        // function, lowered by their §22 contract (`intrinsics.rs`)
        if let Some(Callee::Function(function)) = self.state.types.callee(expr)
            && let Some(reader) = self.state.design.language_items().item(function).filter(|item| item.reads_text())
        {
            return self.lower_intrinsic(scope, expr, reader, args, origin);
        }
        // `Changes::prev(x)` and the like (§3.1.3): the carrier method called by its path reads as the method call does
        if let Some(builtin) = self.state.types.builtin(expr)
            && let Some(receiver) = args.first()
        {
            return self.digital().lower_builtin_read(scope, expr, builtin, *receiver, ty, origin);
        }
        // `S::default()`, `T::default()`, `Default::default()` where a type is expected: the default of that type in this instance,
        // its written `impl` first, else built from its parts (`methods.rs`)
        if let Some(own) = self.state.constants.default_read(expr) {
            return self.lower_default_of_type(scope, expr, &own, origin);
        }
        // `T::decode(levels)` of a `T: Repr` parameter and `Type::decode(levels)` of a built-in or a derived type: the `T?` the
        // levels give (`levels.rs`)
        if let Some(decoded) = self.lower_decode(scope, expr, &ty, &origin) {
            return decoded;
        }
        // `W::f(..)`, `Self::f(..)`, `S::f(..)`: the function the instance dispatches to, for its instance (`methods.rs`)
        if let Some(dispatched) = self.associated_function(scope, expr) {
            let (function, instance) = dispatched?;
            let slots = self.call_slots(expr);
            if let Some(inlined) = self.lower_inlined_call(scope, (expr, function), &slots, &instance, &origin) {
                return inlined;
            }
            let lowered = self.lower_arguments(scope, expr)?;
            let (id, ret) = self.reached_function(scope, expr, |functions| functions.request_instance(function, instance))?;
            return Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin));
        }
        // a call of a function value that writes records and has no value of its own runs its body here (`emitting_callables.rs`)
        if let Some(run) = self.digital().lower_emitting_value_call(scope, expr, args, &origin) {
            return run;
        }
        // a call of a function or a closure value that reaches an analog intrinsic is inlined where it stands (`intrinsic_reach.rs`)
        if let Some(inlined) = self.analog().lower_intrinsic_value_call(scope, expr, args, &origin) {
            return inlined;
        }
        // a call of a generic function is typed (generics T20 to T23) and instantiated by T33 and T34: until
        // then the elaborator names it and stops
        // a call of a function that declares a named variadic is inlined for its record type (§3.2.14)
        if self.state.types.record_arguments(expr).is_some() {
            return self.digital().inline_variadic_value(scope, expr, origin);
        }
        if let Some(Callee::Function(function)) = self.state.types.callee(expr)
            && self.state.design.declaration_data(function).generics_span.is_some()
            && !self.is_generic_impl_item(function)
        {
            // a generic `extern` function types like any generic function but has no body to instantiate: its call is
            // refused by name until the feature that runs it (`params-and-io`: `parse_table`, `parse_hex`, `table_model`)
            if matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(f) if f.abi.is_some()) {
                let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                self.refuse_with(scope.values.file, span, ValueForm::CallOfGenericExternFunction, [name.to_string()]);
                return None;
            }
            // the instance is folded and checked (`instances.rs`) and lowered once for its arguments (`variants.rs`)
            let instance = self.functions().concrete_instance(expr)?;
            // a function generic over a nature takes handles, and one whose type parameter is `str` here takes a text: inlined for the
            // arguments it is instantiated at, which say whether it is
            let slots = self.call_slots(expr);
            if let Some(inlined) = self.lower_inlined_call(scope, (expr, instance.item), &slots, &instance.arguments, &origin) {
                return inlined;
            }
            let lowered = self.lower_arguments(scope, expr)?;
            // an argument chosen at run time specialises the function for its leaves too (P3.3, third class)
            let leaves = self.leaf_arguments(scope, expr, instance.item);
            let (id, ret) = self.reached_function(scope, expr, |functions| functions.request_specialisation(instance.item, instance.arguments, leaves))?;
            return Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin));
        }
        // an associated function of a generic `impl` runs for the arguments the checker read from the call (`Logic::from(b)`)
        if let Some(Callee::Function(function)) = self.state.types.callee(expr)
            && self.is_generic_impl_item(function)
            && let Some(recorded) = self.state.types.instantiation(expr).cloned()
        {
            // its own parameters after those of the `impl`, as for a generic method (§3.8.5)
            let own = self.state.types.method_arguments(expr).map(<[_]>::to_vec).unwrap_or_default();
            let values = recorded.arguments.iter().chain(&own).map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?;
            let slots = self.call_slots(expr);
            if let Some(inlined) = self.lower_inlined_call(scope, (expr, function), &slots, &values, &origin) {
                return inlined;
            }
            let lowered = self.lower_arguments(scope, expr)?;
            let (id, ret) = self.reached_function(scope, expr, |functions| functions.request_instance(function, values))?;
            return Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin));
        }
        match (class, self.state.types.callee(expr)) {
            _ if self.state.design.call_is_probe(expr) => self.analog().lower_probe(scope, expr, ty, origin),
            // A function that emits is no IR function: its call is inlined where it stands (§19 rule 10). A recursion that makes
            // structure, reached from an `analog` block, is expanded there; any other is a residual recursive function (§3 rule 12).
            (_, Some(Callee::Function(function))) => {
                let slots = self.call_slots(expr);
                if let Some(inlined) = self.lower_inlined_call(scope, (expr, function), &slots, &[], &origin) {
                    return inlined;
                }
                let lowered = self.lower_arguments(scope, expr)?;
                let (id, ret) = self.reached_function(scope, expr, |functions| functions.request(function))?;
                Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin))
            }
            (_, Some(Callee::Core(item))) if item.is_core_module() => self.analog().lower_core_module(scope, expr, item, args, origin),
            (_, Some(Callee::Core(item))) => self.analog().lower_core_function(scope, expr, item, args, ty, origin),
            // A module with a result is hoisted: its result is read where the placement stands.
            (_, Some(Callee::Module(_)) | None) if self.structure().result_callee(expr).is_some() => self.structure().lower_result(scope, expr),
            (_, Some(Callee::Module(_))) => {
                // the checker reports the ones it types; the module a template gives is known here only
                self.report(scope.values.file, crate::msl::Diagnostic::new("E0333", "a module without a result is not a value (§8.2.14)".to_string(), span, "an instance without a result used as a value"));
                None
            }
            // A method of the project is typed (generics T25) and lowered by its own task (T35).
            // `Tr::f(x, ..)` by path: the first argument is the receiver
            (_, Some(Callee::Method(function))) if let Some((receiver, rest)) = args.split_first() => self.lower_method_call(scope, expr, function, *receiver, rest, origin),
            (_, Some(Callee::Bound { item })) if let Some((receiver, rest)) = args.split_first() => self.lower_bound_call(scope, expr, item, *receiver, rest, origin),
            (_, Some(Callee::Method(_) | Callee::Bound { .. })) => {
                self.broken_invariant(scope.values.file, span, "a method call reached lowering");
                None
            }
            (_, None) if let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(expr).kind && let Some(owner) = self.constructed_declaration(*callee) => self.lower_constructor_call(scope, args, owner, ty, origin),
            // a param that holds a closure or a function (`callable_params.rs`)
            (_, None) if let Some(holder) = self.called_callable(scope, expr) => self.lower_callable_call(scope, expr, holder, args, origin),
            (_, None) if scope.digital.no_locals && let Some(expanded) = self.expand_closure_call(scope, expr, args) => expanded,
            (_, None) if let Some(decl) = self.called_local(scope, expr) => self.lower_value_call(scope, expr, decl, args, origin),
            // a callee that is an expression whose value is a function (`(|y: f64| y * 2.0)(x)`, `doubler()(x)`, `(twice)(x)`)
            (_, None) if let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(expr).kind && self.is_function_valued(*callee) => {
                let callee = *callee;
                self.lower_expression_call(scope, callee, args, origin)
            }
            (_, None) => {
                self.broken_invariant(scope.values.file, span, "a call the checker did not resolve");
                None
            }
        }
    }

    /// The arguments of the call `expr`, one IR argument per parameter in parameter order, from the checker's binding of the call
    /// (§3.2). `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_arguments(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<Vec<LoweredExpr>> {
        let Some(binding) = self.state.types.binding(expr).map(<[_]>::to_vec) else {
            self.elaboration.broken_invariant(scope.values.file, self.state.design.expression_node(expr).span, "a call whose arguments the checker did not bind");
            return None;
        };
        self.lower_slots(scope, expr, &binding)
    }

    /// The arguments of the call `expr`, one per parameter of its callee in parameter order: the checker's binding (§3.2), a
    /// slot the call leaves out `None` where it stands; for a call the checker records no binding of, the arguments as
    /// written, by position.
    pub(in crate::elaboration) fn call_slots(&self, expr: BodyExpressionId) -> Vec<Option<BodyExpressionId>> {
        if let Some(slots) = self.state.types.binding(expr) {
            return slots.to_vec();
        }
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| Some(argument.value)).collect(),
            _ => Vec::new(),
        }
    }

    /// The arguments `slots` of the call `expr`, one per parameter of its callee in parameter order
    /// (the checker's binding, §3.2), lowered: a parameter left out is `Omittable::omitted()` of its type (§3.2.2). `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn lower_slots(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, slots: &[Option<BodyExpressionId>]) -> Option<Vec<LoweredExpr>> {
        let mut lowered = Vec::new();
        let mut ok = true;
        for (index, slot) in slots.iter().copied().enumerate() {
            let argument = match slot {
                Some(arg) => self.lower_expression(scope, arg),
                None => self.lower_omitted(scope, expr, index),
            };
            match argument {
                Some(arg) => lowered.push(arg),
                None => ok = false,
            }
        }
        ok.then_some(lowered)
    }

    /// `let local = init;` appended to `out`.
    pub(in crate::elaboration) fn bind_let(&mut self, out: &mut Vec<LoweredStmt>, local: u32, init: LoweredExpr) {
        out.push(self.statement(Statement::Let { local, initial_value: init }));
    }

    /// Allocate the local a `Binding` declaration names: its name and its type, in declaration
    /// order, assignable exactly when the body assigns it (§1.5.12). `None` after a diagnostic
    /// when the checker typed it with a non-value type.
    pub(in crate::elaboration) fn bind_local(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId) -> Option<u32> {
        let assignable = self.state.types.is_assigned(binding);
        self.bind_local_as(scope, binding, assignable)
    }

    /// `bind_local` with the assignable flag given: a loop's own variable is bound with `false`
    /// and copied (`assignable_copy`), so the loop's counter is never written.
    pub(super) fn bind_local_as(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, assignable: bool) -> Option<u32> {
        let data = self.state.design.declaration_data(binding);
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let (file, span) = (data.file, data.span);
        let checked = self.typed_local(binding);
        let Some(ty) = checked.as_ref().and_then(|t| {
            self.register_instances(t);
            self.computed_value_type(t).filter(|_| t.array_past_limit().is_none())
        }) else {
            self.refuse_type_with_no_value(file, span, checked.as_ref());
            return None;
        };
        let ty = self.leaf_type_of_binding(scope, binding).unwrap_or(ty);
        let index = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name, value_type: ty, mutable: assignable });
        scope.values.local_index.insert(binding, index);
        Some(index)
    }

    /// The statements of a block as one expression: a block with statements is a `Block`, one
    /// that is only its value is that value (`{ x }` is `x`).
    pub(super) fn lower_block(&mut self, scope: &mut ElaboratorScope, file: FileId, stmts: &[BodyStatementId], span: Span) -> Option<LoweredExpr> {
        let origin = self.state.locator.origin(file, span);
        let (stmts, value) = self.lower_statements(scope, stmts)?;
        match (stmts.is_empty(), value) {
            (true, Some(value)) => Some(value),
            (_, value) => {
                let ty = value.map_or(ValueType::Unit, |v| self.type_of(v));
                let block = self.emit(Expression::Block { statements: stmts.clone(), value }, ty, origin);
                self.note_block(block, &stmts, value);
                Some(block)
            }
        }
    }

    /// The statements of a block in order and its value (the last expression without `;`).
    /// `None` after the diagnostics of every statement that could not be lowered. A block that runs a loop or assigns runs over its
    /// locals in every code it is lowered in: where a `let` stands for its source (a drive, an event), the source of a `let` that is
    /// assigned is not its value, and a read before an assignment is not one after it.
    pub(in crate::elaboration) fn lower_statements(&mut self, scope: &mut ElaboratorScope, stmts: &[BodyStatementId]) -> Option<(Vec<LoweredStmt>, Option<LoweredExpr>)> {
        if !(scope.values.inline_lets || scope.digital.no_locals) || !self.runs_in_order(scope, stmts) {
            return self.lower_block_statements(scope, stmts);
        }
        let rules = (std::mem::replace(&mut scope.values.inline_lets, false), std::mem::replace(&mut scope.digital.no_locals, false));
        let lowered = self.lower_block_statements(scope, stmts);
        (scope.values.inline_lets, scope.digital.no_locals) = rules;
        lowered
    }

    /// Whether a statement among `stmts` that is lowered here holds a loop or an assignment, at any depth.
    fn runs_in_order(&self, scope: &ElaboratorScope, stmts: &[BodyStatementId]) -> bool {
        let design = self.state.design;
        let lowered = stmts.iter().filter(|stmt| !scope.analog.slice.as_ref().is_some_and(|slice| slice.drops(**stmt)));
        let walk = crate::pom::BodyWalk::new(design);
        let mut inside = Vec::new();
        lowered.flat_map(|stmt| walk.statement_children(*stmt)).for_each(|root| walk.descendants_depth_first(root, &mut inside));
        inside.into_iter().any(|at| design.expression_node(at).kind.is_loop_or_assignment())
    }

    /// The statements of [`Self::lower_statements`], under the rules `scope` has for its `let`s.
    fn lower_block_statements(&mut self, scope: &mut ElaboratorScope, stmts: &[BodyStatementId]) -> Option<(Vec<LoweredStmt>, Option<LoweredExpr>)> {
        let mut out = Vec::new();
        let mut value = None;
        let mut ok = true;
        let outer = std::mem::take(&mut scope.values.pending);
        let (mut arms, held) = (ExitArms::opened_in(scope), scope.values.held.clone());
        scope.values.named.open(scope.values.locals.len());
        for (i, stmt) in stmts.iter().enumerate() {
            // a statement a parent's read of an `analog` `let` does not need (`analog_slice.rs`)
            if scope.analog.slice.as_ref().is_some_and(|slice| slice.drops(*stmt)) {
                continue;
            }
            let node = self.state.design.statement_node(*stmt).clone();
            let file = self.state.design.declaration_data(node.owner).file;
            let carried = std::mem::replace(&mut ok, true);
            // the operands before an exit of an unrolled loop run first, and the statement only where it did not leave (`operand_exits.rs`)
            let binds_an_exit = self.binds_an_exit(&node) || self.leaves_by_a_node_here(scope, &node);
            let settled = if binds_an_exit { Some(true) } else { self.settle_statement(scope, &mut out, &mut arms, &node) };
            let start = out.len();
            ok &= match settled {
                Some(true) => self.lower_statement(scope, &mut out, &mut arms, &node, (i, stmts.len()), &mut value),
                Some(false) => true,
                None => false,
            };
            // a statement that failed to lower while nothing was reported is refused by name: nothing vanishes silently (a failure that rests on an earlier diagnostic, such as an unreadable file, keeps that one)
            if !ok && self.state.diagnostics.is_empty() {
                self.broken_invariant(file, node.span, "this statement reached lowering");
            }
            ok &= carried;
            self.place_declared(scope, &mut out, start);
            // a `break` or `continue` of an unrolled loop was decided in this statement: the statements after it are not lowered
            if scope.values.unrolled_exit.is_some() {
                break;
            }
            if self.end_code_of_a_call(scope, &mut out, start) || binds_an_exit {
                break;
            }
            // nothing follows the tail: its own exits guard no statement of this block
            if value.is_some() {
                continue;
            }
            // one decided in the run was met: the statements after it are lowered in the arm where it did not happen
            self.enter_exit_arms(scope, &mut arms, out.len());
        }
        // the tail of a block runs only where no exit before it did
        let value = self.close_exit_arms(scope, &mut out, arms, value);
        scope.values.held = held;
        scope.values.named.close();
        scope.values.pending = outer;
        ok.then_some((out, value))
    }

    /// One statement of a block lowered into `out`: `position` is its index and the count of the statements of the block, `value`
    /// takes the tail expression a block ends with, and `arms` the arms after an exit inside it. `false` after a diagnostic.
    fn lower_statement(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, node: &crate::pom::StatementNode, position: (usize, usize), value: &mut Option<LoweredExpr>) -> bool {
        let file = self.state.design.declaration_data(node.owner).file;
        let (i, count) = position;
        let mut ok = true;
        match &node.kind {
            // an optional node left out takes the exit of its `?` or of its `else`
            _ if self.leaves_by_a_node_here(scope, node) => match self.lower_node_exit_of(scope, node) {
                Some(exit) => out.push(self.statement(Statement::Expression(exit))),
                None => ok = false,
            },
            // the initializer never gives the value the names would hold: the statement is the exit it is
            BodyStatementKind::Let { initial_value: Some(init), .. } if self.binds_an_exit(node) => match self.lower_expression(scope, *init) {
                Some(exit) => out.push(self.statement(Statement::Expression(exit))),
                None => ok = false,
            },
            // A module with no result placed inside an `analog` block is an instance, and no statement (§8.3.4, §10 rule 9)
            BodyStatementKind::Let { initial_value: Some(placed), .. } | BodyStatementKind::Expression { expression: placed, .. } if self.structure().places_in_block(scope, *placed) => {
                ok &= self.structure().place_in_block(scope, *placed);
            }
            BodyStatementKind::Let { pattern: pat, initial_value: Some(init), else_: None, .. } => ok &= self.lower_let(scope, out, *pat, *init, file, node.span),
            // `let x;`: a local first assigned later (§1.7.5, `control.rs`).
            BodyStatementKind::Let { pattern: pat, initial_value: Some(init), else_: Some(otherwise), .. } => ok &= self.lower_let_else(scope, out, arms, (*pat, *init), otherwise),
            BodyStatementKind::Let { pattern: pat, initial_value: None, else_: None, .. } => ok &= self.lower_deferred_let(scope, out, *pat, file, node.span),
            // `place = value;` and `place op= value;` (§1.5.12, `control.rs`).
            BodyStatementKind::Expression { expression: expr, .. } if matches!(self.state.design.expression_node(*expr).kind, BodyExpressionKind::Assign { .. }) => ok &= self.lower_assignment(scope, out, *expr),
            // A loop of an `analog` block that contributes or places is its unrolling (`unroll.rs`).
            BodyStatementKind::Expression { expression: expr, .. } if let Some(lowered) = self.analog().lower_analog_loop(scope, out, *expr) => ok &= lowered,
            // `emit` and a call of a function that emits are statements (`records.rs`); such a call that ends a block with a value
            // is the value of the block, its records written where it is read.
            BodyStatementKind::Expression { expression: expr, semi } if (*semi || i + 1 != count || matches!(self.typed(*expr), Some(CheckedType::Unit))) && let Some(lowered) = self.digital().lower_record_statement(scope, out, *expr) => ok &= lowered,
            // `bound_step(dt);` is a statement of the analog block (`analog.rs`).
            BodyStatementKind::Expression { expression: expr, .. } if let Some(lowered) = self.analog().lower_bound_step(scope, out, *expr) => ok &= lowered,
            // A `cross` or an `at` that stands alone in an `analog` block is watched by no reaction: it holds no value (§13 rule 10)
            BodyStatementKind::Expression { expression: expr, .. } if scope.analog.in_analog_block && matches!(self.typed(*expr), Some(CheckedType::Event)) => ok &= self.digital().judge_unwatched_event(scope, *expr),
            // `b?;` of an optional node given: the statement leaves nothing to run
            BodyStatementKind::Expression { expression: expr, semi: true } if self.tries_a_node(*expr) => {}
            BodyStatementKind::Expression { expression: expr, semi } => match self.lower_expression(scope, *expr) {
                Some(lowered) if i + 1 == count && !semi => *value = Some(lowered),
                Some(lowered) => out.push(self.statement(Statement::Expression(lowered))),
                None => ok = false,
            },
            // an item of a block is a declaration, used where its name is (§1.5): the statement itself runs nothing
            BodyStatementKind::Empty | BodyStatementKind::Item(_) => {}
            BodyStatementKind::Contribution { left: lhs, right: rhs } => ok &= self.analog().lower_contribution(scope, out, *lhs, *rhs, node.span),
            BodyStatementKind::Commit { place, value, after } => ok &= self.digital().lower_commit(scope, out, *place, *value, *after),
            _ => {
                self.broken_invariant(file, node.span, "this statement reached lowering");
                ok = false;
            }
        }
        ok
    }

    /// `let pat = init;`: a name or a tuple (one local per component). `false` after a diagnostic.
    fn lower_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, pat: crate::pom::PatternId, init: BodyExpressionId, file: FileId, span: Span) -> bool {
        if self.digital().holds_emitting_callable(scope, out, pat, init) {
            return true;
        }
        match self.state.design.pattern_node(pat).kind.clone() {
            // a `str` chosen at run time, or one a statement assigns, is no text of the name's own: it falls through to a local holding its index
            BodyPatternKind::Identifier { binding, sub: None, .. } if matches!(self.typed_local(binding), Some(CheckedType::Str)) && !self.state.types.is_assigned(binding) && self.digital().is_text_known(scope, init) => self.digital().lower_text_let(scope, binding, init),
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.holds_function_in_a_module_body(binding) => {
                self.bind_source(scope, binding, init);
                true
            }
            // A function or a closure that reaches a site or a `ddx` stands for its source, inlined where it is called, unless the name is
            // assigned: it then holds a value of the run
            BodyPatternKind::Identifier { binding, sub: None, .. } if !self.state.types.is_assigned(binding) && self.analog().intrinsic_callable(scope, init).is_some() => {
                self.analog().bind_callable(scope, out, binding, init);
                true
            }
            // A range or an iterator written here holds no value: the name stands for its source
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.stands_for_sequence(scope, binding, init) => {
                self.bind_source(scope, binding, init);
                true
            }
            // A `cross` or an `at` placed in an `analog` block is watched by no reaction: the name holds no value (§13 rule 10)
            BodyPatternKind::Identifier { binding, sub: None, .. } if scope.analog.in_analog_block && matches!(self.typed_local(binding), Some(CheckedType::Event)) => {
                self.bind_source(scope, binding, init);
                self.digital().judge_unwatched_event(scope, init)
            }
            // A `let` of a bundle holds no value: the name stands for the bundle (§7 rule 9)
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.is_bundle(self.typed_local(binding).as_ref()) => self.structure().bind_bundle(scope, out, binding, init),
            // A `let` of a discrete reference type holds no value: the name stands for the carrier (§3.1.6)
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.state.types.handle(binding) && matches!(self.typed_local(binding), Some(CheckedType::Carrier { .. })) => self.digital().lower_reference_let(scope, out, binding, init),
            // A `let` of an array of carriers or of nodes stands for the array it names (§3.1.6, §5.1.3)
            BodyPatternKind::Identifier { binding, sub: None, .. } if matches!(self.typed_local(binding), Some(held @ CheckedType::Array(..)) if self.state.types.handle(binding) || matches!(held.innermost(), CheckedType::Node(_) | CheckedType::AnyNode)) => self.digital().lower_array_reference_let(scope, out, binding, init),
            // A `let` bound to a node holds no value: the name stands for the node, as a handle does (`let y = x; v(y)`, §6 rule 4)
            BodyPatternKind::Identifier { binding, sub: None, .. } if matches!(self.typed_local(binding), Some(CheckedType::Node(_) | CheckedType::AnyNode)) => {
                let Some(node) = self.analog().node_bound_to(scope, init) else { return false };
                scope.digital.handles.insert(binding, node);
                true
            }
            // A `let` of an optional node stands for the node given, or for none (`analog/optional_nodes.rs`): no run assigns it another
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.holds_optional_node(self.typed_local(binding).as_ref()) => {
                if self.state.types.is_assigned(binding) {
                    let held = self.typed_local(binding);
                    self.refuse_type_with_no_value(file, span, held.as_ref());
                    return false;
                }
                self.analog().optional_argument(scope, binding, init).bind(scope);
                true
            }
            _ if self.holds_optional_node(self.typed(init).as_ref()) => self.analog().bind_matched(scope, pat, init).is_some(),
            // In the argument of an event a `let` stands for its source expression: nothing binds a local (SM-15)
            BodyPatternKind::Identifier { binding, sub: None, .. } if scope.values.inline_lets => {
                self.bind_source(scope, binding, init);
                true
            }
            BodyPatternKind::Identifier { binding, sub: None, .. } => {
                let local = self.bind_local(scope, binding);
                let name = self.state.design.declaration_data(binding).name.as_ref().map(|n| n.text.clone());
                scope.analog.limit_name = name.map(|n| (self.state.design.inside_parentheses(init), n));
                let init_expression = init;
                let init = self.lower_expression(scope, init);
                scope.analog.limit_name = None;
                match (local, init) {
                    (Some(local), Some(init)) => {
                        self.analog().note_observable(scope, binding, local, init_expression);
                        // A local is what its initializer is.
                        let mutable = scope.values.locals[local as usize].mutable;
                        let ty = self.type_of(init);
                        scope.values.locals[local as usize].value_type = ty;
                        if !mutable {
                            scope.values.local_initializers.insert(local, init);
                        }
                        self.bind_let(out, local, init);
                        true
                    }
                    _ => false,
                }
            }
            // `let (a, b) = (x, y);` is one local per component; any other value is bound once and
            // taken apart by its pattern (`aggregate.rs`).
            // In the argument of an event a tuple `let` of names stands for the source expression of each name (SM-15)
            BodyPatternKind::Tuple(pats) if scope.values.inline_lets && self.is_component_let(&pats, init) => self.inline_tuple_let(scope, &pats, init),
            BodyPatternKind::Tuple(pats) if self.is_component_let(&pats, init) => self.lower_tuple_let(scope, out, &pats, init, file, span),
            _ => self.lower_destructuring_let(scope, out, pat, init),
        }
    }

    /// Makes the `let` `binding`, which holds no value of its own, stand for its source `source`.
    pub(in crate::elaboration) fn bind_source(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, source: BodyExpressionId) {
        scope.values.let_sources.insert(binding, source);
    }

    /// The source of the `let` `binding` lowered where the name is read.
    pub(super) fn read_let_source(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId) -> Option<LoweredExpr> {
        let source = scope.values.let_sources.get(&binding).copied()?;
        crate::stack::Stack::deep(|| self.lower_expression(scope, source))
    }

    /// Whether `binding` is a `let` of a block in a module body whose value is a function held by a variant: such a value
    /// builds nothing until it is called (§3 rule 6), so the name stands for its source and is read where it is called.
    fn holds_function_in_a_module_body(&self, binding: DeclarationId) -> bool {
        let mut held = self.typed_local(binding);
        let mut wrapped = false;
        while let Some(payload) = held.as_ref().and_then(|ty| ty.optional_payload(self.state.design)).cloned() {
            held = Some(payload);
            wrapped = true;
        }
        let parent = self.state.design.declaration_data(binding).parent;
        let in_a_module_body = parent.is_some_and(|owner| matches!(self.state.design.declaration_data(owner).kind, DeclarationKind::Let(_) | DeclarationKind::Module(_)));
        wrapped && matches!(held, Some(CheckedType::Fn(..))) && in_a_module_body && !self.state.types.is_assigned(binding)
    }

    /// The IR operator corresponding to a source binary operator.
    pub(in crate::elaboration) fn binary_op(op: BinaryOperator) -> BinaryOp {
        match op {
            BinaryOperator::Add => BinaryOp::Add,
            BinaryOperator::Sub => BinaryOp::Sub,
            BinaryOperator::Mul => BinaryOp::Mul,
            BinaryOperator::Div => BinaryOp::Div,
            BinaryOperator::LessThan => BinaryOp::LessThan,
            BinaryOperator::LessEqual => BinaryOp::LessEqual,
            BinaryOperator::GreaterThan => BinaryOp::GreaterThan,
            BinaryOperator::GreaterEqual => BinaryOp::GreaterEqual,
            BinaryOperator::Eq => BinaryOp::Eq,
            BinaryOperator::Ne => BinaryOp::Ne,
            BinaryOperator::And => BinaryOp::And,
            BinaryOperator::Or => BinaryOp::Or,
            BinaryOperator::Rem => BinaryOp::Rem,
            BinaryOperator::BitXor => BinaryOp::BitXor,
            BinaryOperator::BitAnd => BinaryOp::BitAnd,
            BinaryOperator::BitOr => BinaryOp::BitOr,
            BinaryOperator::Shl => BinaryOp::Shl,
            BinaryOperator::Shr => BinaryOp::Shr,
        }
    }

    /// Whether `expr` calls a method on a value of a module type: a template, which exists at elaboration only.
    fn is_template_method(&self, expr: BodyExpressionId) -> bool {
        matches!(&self.state.design.expression_node(expr).kind, BodyExpressionKind::MethodCall { receiver: recv, .. } if matches!(self.typed(*recv), Some(CheckedType::Module(_))))
    }

    /// Whether `expr` is the read of a name whose value a required position fixed: a `const` item (its initializer, T1 row 1),
    /// a unit variant, or the `WIDTH` of a type (§2). A use of such a name is a copy of its value (§3.9.6). An operator, a cast
    /// or a method over such reads is lowered as written: a run computes it, and a panic there is the run's (`E0105`), never
    /// a value substituted at elaboration (P3.3).
    fn names_known_value(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.names_known_value(*inner),
            BodyExpressionKind::Path(path) => self.state.types.width(expr).is_some() || matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(d)) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Const(_) | DeclarationKind::Variant(_))),
            _ => false,
        }
    }

    /// A folded value as the IR expression of its type; an integer takes `ty`, its expression's
    /// value type.
    pub(in crate::elaboration) fn constant_expression(&mut self, value: TypeConstant, ty: ValueType, origin: IrOrigin) -> LoweredExpr {
        match value {
            TypeConstant::Real(r) => self.emit(Expression::Real(r), ValueType::F64, origin),
            TypeConstant::Bool(b) => self.emit(Expression::Bool(b), ValueType::Bool, origin),
            // A unit variant is folded to its position among the enum's variants.
            TypeConstant::Integer(v) if let ValueType::Enum(id) = ty => self.emit(Expression::VariantOf { value_type: id, variant: v as u32, fields: Vec::new() }, ty, origin),
            TypeConstant::Integer(v) => self.emit(Expression::Integer(v), ty, origin),
            TypeConstant::FloatBits(bits) => self.emit(Expression::FloatBits(bits), ty, origin),
            TypeConstant::Wide(id) => self.emit(Expression::Wide(id), ty, origin),
            // A composite constant of the IR's arena (a param of a hoisted placement) is written out as the expression that builds it
            // (`consts/imported.rs`).
            TypeConstant::Aggregate(id) => {
                let tree = self.imported_tree(value);
                match self.tree_expression(&tree, &ty, &origin) {
                    Some(built) => built,
                    // the checker's types exclude a composite with no form at its type: reaching here is the elaborator's bug, said
                    // as one, and the run gives no `Ir` (the stand-in below never reaches the transpiler)
                    None => {
                        self.internal_error(&format!("the composite constant agg{} has no constant form at its type {ty:?}", id.0));
                        self.emit(Expression::Integer(0), ty, origin)
                    }
                }
            }
        }
    }

    /// The read `expr` of the `const` item `decl`, folded under the substitution in force: a composite one written out where it
    /// is read (`consts/imported.rs`).
    pub(super) fn lower_constant(&mut self, scope: &mut ElaboratorScope, decl: crate::pom::DeclarationId, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // a value that holds a function value has no constant form: the `const` is read as its expression, which gives the
        // value it folds to wherever it is evaluated (§3.9.2)
        if let Some(value) = self.state.constants.function_constant_expression(decl) {
            return self.lower_expression(scope, value);
        }
        if self.state.constants.is_composite_constant(decl) {
            return self.lower_composite_constant(scope, decl, expr, ty, origin);
        }
        match Evaluator::over(&mut self.elaboration.state.constants).constant(decl).map(|known| known.scalar()) {
            Ok(Some(value)) => Some(self.constant_expression(value, ty, origin)),
            // a composite `const` is written out above, so one here holds no scalar its type could take
            Ok(None) => {
                let span = self.state.design.expression_node(expr).span;
                self.elaboration.report(scope.values.file, crate::msl::Diagnostic::new("E0180", "a composite `const` where a scalar is required (§1.5)".to_string(), span, "a value of the wrong type"));
                None
            }
            Err(fault) => {
                self.const_fault(&fault, "a `const`");
                None
            }
        }
    }

    /// The call `call` of `function` at the generic arguments `instance`, with the arguments `slots`, when it is inlined or expanded where
    /// it stands (`DigitalLowering::inlines_call`); `None` for a call of an IR function, `Some(None)` after a diagnostic.
    pub(super) fn lower_inlined_call(&mut self, scope: &mut ElaboratorScope, (call, function): (BodyExpressionId, DeclarationId), slots: &[Option<BodyExpressionId>], instance: &[ConcreteValue], origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        let under = (!instance.is_empty()).then(|| self.instance_substitution(function, instance));
        if !self.digital().inlines_call(scope, function, under.as_ref(), slots) {
            return None;
        }
        Some(self.digital().inline_emitting_value(scope, &InlinedCall { call, slots, function, under }, origin.clone()))
    }

    /// The const parameter `decl` read at `expr`: the constant of its argument in the instance being lowered.
    fn lower_generic_parameter(&mut self, scope: &ElaboratorScope, decl: DeclarationId, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let value = match self.state.constants.substitution().get(decl) {
            Some(crate::types::GenericValue::Const(crate::types::ConstTerm::Value(value))) => TypeConstant::Integer(*value),
            Some(crate::types::GenericValue::Const(crate::types::ConstTerm::Bool(flag))) => TypeConstant::Bool(*flag),
            _ => {
                let span = self.state.design.expression_node(expr).span;
                self.broken_invariant(scope.values.file, span, "a generic parameter read as a value reached lowering");
                return None;
            }
        };
        Some(self.constant_expression(value, ty, origin))
    }

    /// A name: a `const` (folded), a param of the body (a read), a local.
    fn lower_path(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Path(path) = &node.kind else { return None };
        let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        if let Some(levels) = self.state.constants.parameter_levels(expr) {
            return Some(self.constant_expression(TypeConstant::Integer(i128::from(levels)), ty, origin));
        }
        // `W::GIVEN`: the constant of the `impl` the type `W` stands for chooses, or its trait's default for that `impl` (§3.7.1),
        // as the constant evaluator reads it; `u8::MAX` is the constant of an inherent `impl`
        match self.state.constants.associated_item(expr) {
            Ok(Some(read)) => {
                let outer = self.state.constants.set_substitution(read.substitution);
                let lowered = self.lower_constant(scope, read.item, expr, ty, origin);
                self.state.constants.set_substitution(outer);
                return lowered;
            }
            Ok(None) => {}
            Err(fault) => {
                self.const_fault(&fault, "a `const`");
                return None;
            }
        }
        let PomResolution::Declaration(decl) = res else {
            self.broken_invariant(scope.values.file, node.span, "a built-in name used as a value reached lowering");
            return None;
        };
        // a name the closure being lowered captured: a value of its environment, or the constant it was bound with (`callable_params.rs`)
        if let Some(read) = scope.values.environment.get(&EnvironmentKey::direct(decl)).cloned() {
            return Some(self.environment_expression(read, origin));
        }
        // a param that holds a closure or a function, or a name a closure captured one under, read as a value (`callable_params.rs`)
        if self.bound_callable(scope, decl).is_some() {
            return self.lower_callable_value(scope, expr, decl, ty, origin);
        }
        match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Param(_) | DeclarationKind::Port(_) if let Some(value) = scope.values.unrolled.get(decl) => Some(self.constant_expression(value, ty, origin)),
            DeclarationKind::Const(_) => self.lower_constant(scope, decl, expr, ty, origin),
            // A unit variant is a value of its enum (§1.3.5).
            DeclarationKind::Variant(_) => match (EnumLayout::variant_tag(self.state.design, decl), &ty) {
                (Some(position), ValueType::Enum(id)) => Some(self.emit(Expression::VariantOf { value_type: *id, variant: position as u32, fields: Vec::new() }, ty, origin)),
                _ => {
                    self.broken_invariant(scope.values.file, node.span, "a variant outside its enum reached lowering");
                    None
                }
            },
            DeclarationKind::Param(_) => self.lower_param_path(scope, decl, expr, ty, origin),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => self.lower_carrier_path(scope, decl, expr, ty, origin),
            DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => self.lower_binding_path(scope, decl, expr, ty, origin),
            // a const parameter read in the body of an instance is the constant of its argument (T33, GN-02)
            DeclarationKind::GenericParam(_) => self.lower_generic_parameter(scope, decl, expr, ty, origin),
            DeclarationKind::Fn(_) => self.lower_function_value(scope, (expr, decl), ty, origin),
            DeclarationKind::Struct(_) => self.lower_unit_struct(ty, origin),
            _ => {
                self.broken_invariant(scope.values.file, node.span, "this name as a value reached lowering");
                None
            }
        }
    }
}
