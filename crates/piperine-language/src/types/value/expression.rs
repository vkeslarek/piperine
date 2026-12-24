//! Value expressions: `check` against an expected type where the position gives one, `infer`
//! otherwise. A mismatch is one `E0180` at the expression and the expression then takes the
//! expected type, so one mistake is one diagnostic.

use crate::refusal::RefusedForm;
use crate::msl::lexer::NumberLiteral;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyWalk, CallClass, DeclarationId, NumberFamily, BodyArgument, BinaryOperator, BlockNode, ExpressionNode, FileId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FnParamData, GenericParamData, LanguageItem, LiteralKind, BodyPatternKind, PomResolution, BodyStatementId, BodyStatementKind, PathId, StructClass, SyntaxUnaryOperator};
use crate::stack::Stack;
use crate::types::check::TypeCheckContext;
use crate::types::generics::GenericsSolver;

use super::ExpressionTyping;
use crate::types::traits::derives::DerivedTrait;
use super::flow::Assigned;
use super::operators::{OperatorTyping, OperatorTrait};
use super::waiting::OpenLiteralKind;
use super::widths::FloatText;
use crate::types::generics::bounds::BoundCheck;
use crate::types::generics::inference::Inference;
use crate::types::{Capture, ConstTerm, GenericValue, CheckedType};

/// What an operand says of its type by itself, from the most to the least: of two operands of one type the one that says
/// more is typed first (`ExpressionTyping::in_typing_order`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum OperandType {
    /// A type of its own.
    Own,
    /// A float literal with no suffix: `Float<_>`, fixed by the other operand (`2.0 * b` with `b: f16`, §1.4.4).
    FloatLiteral,
    /// An integer literal with no suffix: `{integer}`. It is typed after a float literal, so in `1 + 1.0` the integer literal is
    /// the one that does not convert (§1 rule 7).
    IntegerLiteral,
    /// Nothing until its position gives the type (`None`, `[]`, a `panic`, §1.4.4).
    Waiting,
    /// An item read through a template, which takes the type the other operand wants (§8.4.8).
    TemplateRead,
}

/// What typing the two operands of an operator that takes one type found.
enum OperandsTyping {
    /// The operator takes operands of this type.
    Accepted(CheckedType),
    /// The operands were held to `f64`.
    Floats,
    /// The operator does not accept the first operand, and the diagnostic is given: the operation has no type.
    Refused,
}

impl ExpressionTyping<'_, '_> {
    /// Check `expr` against `expected`. A mismatch is one diagnostic; the expression then takes
    /// the expected type.
    pub(in crate::types) fn check(&mut self, expr: BodyExpressionId, expected: &CheckedType) {
        self.check_as(expr, expected, "E0180");
    }

    /// `check` of an argument of a call, a connection of a placement or a value of a param block: one that does not unify
    /// with `expected` is lifted by the one `Lift` impl that accepts it (§3.2.3, `lift.rs`).
    pub(in crate::types) fn check_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType) {
        if matches!(expected, CheckedType::Carrier { .. }) {
            self.modules().handle_argument(expr, expected);
            return;
        }
        if self.optional_reference_argument(expr, expected) {
            return;
        }
        self.lifted_argument(expr, expected);
    }

    /// `check`, where a mismatch of `expr` itself carries `code` (a rule of the specification
    /// with a code of its own, `E0318` for a `where`) instead of the plain `E0180`.
    pub(in crate::types) fn check_as(&mut self, expr: BodyExpressionId, expected: &CheckedType, code: &'static str) {
        Stack::deep(|| {
            let node = self.state.design.expression_node(expr).clone();
            let file = self.file_of_expression(expr);
            if *expected == CheckedType::Event {
                self.state.values.event_slot = Some(expr);
            }
            // a position of a bundle type names the bundle (§7 rule 9, `bundle_references.rs`)
            if self.modules().is_bundle_type(expected) {
                self.modules().note_bundle_position(expr);
            }
            // An item read through a template takes the value type the context wants (§8.4.8, `template_items.rs`).
            if self.modules().template_read_of(expr).is_some() && expected.is_value() {
                self.infer(expr);
                if self.modules().fix_template_read(expr, expected) {
                    self.state.result.expressions[expr.index()] = Some(expected.clone());
                    return;
                }
            }
            // a position that names a reference type keeps the reference (§3.1.6, `references.rs`)
            if self.reference_stands(expr, expected) {
                return;
            }
            let found = self.expected_flow(expr, &node, file, expected, code);
            self.report_found_mismatch(expr, file, node.span, found.clone(), expected, code);
            // the value of a branch or a block that stays a reference is read as what the carrier holds
            match expected {
                CheckedType::Carrier { .. } | CheckedType::Array(..) if expected.is_carrier_element() && matches!(node.kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_)) => {
                    self.state.result.expressions[expr.index()] = Some(crate::types::module::ModuleTyping::handle_read_type(expected));
                }
                _ => self.settle_checked(expr, found, expected),
            }
        })
    }

    /// Records the type of `expr`, checked against `expected` and found to be `found`: the expected type, unless the found one
    /// carries a length the expected one hides; a closure found where a function pointer is expected is converted to it.
    pub(super) fn settle_checked(&mut self, expr: BodyExpressionId, found: Option<CheckedType>, expected: &CheckedType) {
        if let Some(found) = &found {
            self.convert_capture(expr, found, expected);
        }
        // the value takes the type wanted: a float literal's width either carries is fixed by the other (§1.4.4)
        if let Some(found) = &found {
            self.meet_literals(expr, found, expected);
        }
        let (found, expected) = (found.map(|found| self.resolved(&found)), self.resolved(expected));
        // a length only the placement knows is not the value's own
        let expected = found.as_ref().map_or(expected.clone(), |found| expected.with_the_lengths_of(found));
        let own = found.as_ref().is_some_and(|found| self.generics().length_is_written_in_the_definition(found, &expected));
        let recorded = found.filter(|found| own || found.has_a_length_the_expected_expression_hides(&expected));
        self.state.result.expressions[expr.index()] = Some(recorded.unwrap_or(expected));
    }

    /// Where the expected type flows into the parts of `expr`, which is `node`: the value of a block or of the arms of an
    /// `if` is where a mismatch is reported. The type the expression is found to have, or `None` after a diagnostic.
    pub(super) fn expected_flow(&mut self, expr: BodyExpressionId, node: &ExpressionNode, file: FileId, expected: &CheckedType, code: &'static str) -> Option<CheckedType> {
        match &node.kind {
            _ if self.computes_from_an_exit(expr) => self.infer(expr),
            BodyExpressionKind::Parenthesized(inner) => {
                self.check_as(*inner, expected, code);
                Some(expected.clone())
            }
            BodyExpressionKind::Block(block) => self.statements_as(&block.statements, Some(expected), code),
            BodyExpressionKind::Closure { .. } => self.closure(expr, expected),
            BodyExpressionKind::Path(_) if let CheckedType::Fn(params, result, _) = expected && let Some(function) = self.generic_function_named(expr) => self.expected_generic_function(expr, function, params, result),
            BodyExpressionKind::If { condition: cond, then, else_: Some(else_) } => self.if_as(*cond, then, *else_, expected, code),
            // `100` where an `f64` is required: an integer literal with no suffix never converts (§1 rule 7); a suffixed one has
            // its own type, which the mismatch names.
            BodyExpressionKind::Literal(_) if self.integer_literal_waits(expr) && expected.is_float() => {
                self.checker.mismatch_coded(file, node.span, code, &expected.name(self.checker.state.design), "an integer literal");
                Some(expected.clone())
            }
            BodyExpressionKind::Match { .. } => self.match_expression(expr, Some(expected)),
            // The expected aggregate type flows into the parts of a tuple and an array.
            BodyExpressionKind::Tuple(items) => self.tuple_expression(items, Some(expected)),
            BodyExpressionKind::Array(items) => self.array_expression(expr, items, Some(expected)),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => self.array_repeat(expr, *elem, *len, Some(expected)),
            BodyExpressionKind::Loop { body } => self.loop_expression(body, Some(expected)),
            // `Name { params }` where a module type is expected: a template value (PI-04); a module's bare name is
            // `Name {}` (§8.4.1 amendment)
            BodyExpressionKind::Struct { class: StructClass::Template(module), fields, .. } if matches!(expected, CheckedType::Module(_)) => {
                let fields = self.state.design.fields_through_alias(self.state.design.alias_named_by(expr), fields);
                self.modules().template_value(expr, *module, &fields, Some(expected))
            }
            BodyExpressionKind::Path(_) if matches!(expected, CheckedType::Module(_)) && let Some(module) = self.modules().bare_module(expr) => {
                let fields = self.state.design.fields_through_alias(self.state.design.alias_named_by(expr), &[]);
                self.modules().template_value(expr, module, &fields, Some(expected))
            }
            // `..` where a range is expected takes the range's element type (§1.4.4); with none it has no type to give (§1.5.11). It has
            // no bound, so it is no iterator (H.6 rule 3)
            BodyExpressionKind::Range { low: None, high: None, .. } if let CheckedType::Range { element, .. } = expected => Some(CheckedType::Range { element: element.clone(), iterable: false }),
            // An integer literal where an integer type is expected takes that type (§1 rule 7).
            BodyExpressionKind::Literal(lit) if expected.is_integer() && matches!(&lit.kind, LiteralKind::Integer(text) if !FloatText::is(text)) => {
                let LiteralKind::Integer(text) = &lit.kind else { return None };
                self.integer_literal(file, node.span, text, Some(expected), false)
            }
            // `1.5` where a float type is expected takes that type (§1.4.2); one past the type's range is `E0909`.
            BodyExpressionKind::Literal(lit) if expected.is_float() && matches!(&lit.kind, LiteralKind::Float { raw, .. } if NumberLiteral::new(raw).float_suffix().is_empty()) => {
                let LiteralKind::Float { raw, .. } = &lit.kind else { return None };
                self.check_float_literal(file, node.span, raw, expected);
                self.state.literals.literal_of(file, node.span, raw, expected);
                Some(expected.clone())
            }
            // `-256` where an `i16` is expected: the minus takes the expected type, and a literal
            // operand may reach the magnitude of the type's minimum.
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: operand } if expected.is_integer() => {
                self.negated_integer_as(file, expr, *operand, expected)
            }
            // An operator whose result has its operands' type passes the expected integer type
            // down to both, with the rule's code (`count <- count + 1.0` is `E0432`); a shift
            // passes it to its left operand only.
            BodyExpressionKind::Binary { op: op @ (BinaryOperator::Add | BinaryOperator::Sub | BinaryOperator::Mul | BinaryOperator::Div | BinaryOperator::Rem | BinaryOperator::BitAnd | BinaryOperator::BitOr | BinaryOperator::BitXor), left: lhs, right: rhs } if (expected.is_integer() || expected.is_other_float()) && let Some(operator) = OperatorTrait::of_binary(*op) => {
                if let Some(own) = self.operand_of_an_impl(operator, *lhs, Some(*rhs), expected, code) {
                    return self.operator_call(expr, operator, *lhs, &own, Some(*rhs));
                }
                self.check_right_operand(expr, *lhs, *rhs, expected, code);
                Some(expected.clone())
            }
            BodyExpressionKind::Binary { op: op @ (BinaryOperator::Shl | BinaryOperator::Shr), left: lhs, right: rhs } if expected.is_integer() && let Some(operator) = OperatorTrait::of_binary(*op) => {
                if let Some(own) = self.operand_of_an_impl(operator, *lhs, Some(*rhs), expected, code) {
                    return self.operator_call(expr, operator, *lhs, &own, Some(*rhs));
                }
                self.shift_amount(*rhs);
                Some(expected.clone())
            }
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Not, expression: operand } if expected.is_integer() => match self.operand_of_an_impl(OperatorTrait::Not, *operand, None, expected, code) {
                Some(own) => self.operator_call(expr, OperatorTrait::Not, *operand, &own, None),
                None => Some(expected.clone()),
            },
            // a call, a method call, a struct expression and a constructor name may take the arguments of a generic type from the
            // type expected (`let total: u8 = xs.iter().fold(0, f)` gives `A = u8`, H.7)
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } | BodyExpressionKind::Struct { .. } | BodyExpressionKind::Path(_) => {
                self.state.values.call_expected.insert(expr, expected.clone());
                self.state.values.deferred_call = self.state.values.lift_site.take_if(|site| site.argument == expr);
                self.infer(expr)
            }
            _ => self.infer(expr),
        }
    }

    /// Checks `rhs`, the right operand of `whole`, where a number of the type `expected` is wanted of the operator. When `lhs` was refused
    /// and `rhs` has the type `lhs` has, the operation is of that type and its place wants another: one mistake, said at `lhs`.
    fn check_right_operand(&mut self, whole: BodyExpressionId, lhs: BodyExpressionId, rhs: BodyExpressionId, expected: &CheckedType, code: &'static str) {
        self.state.values.refused_operands.remove(&whole);
        let refused = self.state.values.refused_operands.get(&self.state.design.same_value(lhs)).cloned();
        if let Some(own) = refused {
            self.state.values.refused_operands.insert(whole, own.clone());
            let says_its_type = matches!(self.operand_type(rhs), OperandType::Own | OperandType::FloatLiteral);
            if says_its_type && self.infer(rhs).is_none_or(|found| found.fits(&own)) {
                return;
            }
        }
        self.check_as(rhs, expected, code);
    }

    /// An `if` with an `else` where `expected` is the type of both branches: the condition, then each branch against `expected`.
    fn if_as(&mut self, cond: BodyExpressionId, then: &BlockNode, else_: BodyExpressionId, expected: &CheckedType, code: &'static str) -> Option<CheckedType> {
        self.condition(cond);
        let before = self.state.values.flow.assigned.clone();
        self.statements_as(&then.statements, Some(expected), code);
        let after_then = self.state.values.flow.end_branch(&before);
        self.check_as(else_, expected, code);
        self.state.values.flow.assigned = Assigned::join([after_then, self.state.values.flow.assigned.clone()]);
        Some(expected.clone())
    }

    /// `-256` where an `i16` is expected: the minus takes the expected type, and a literal operand may reach the magnitude of the
    /// type's minimum. An operand that takes `-` from an `impl` of its own type makes `whole` the call of it, of the `Out` it gives.
    fn negated_integer_as(&mut self, file: FileId, whole: BodyExpressionId, operand: BodyExpressionId, expected: &CheckedType) -> Option<CheckedType> {
        match self.integer_literal_text(operand) {
            Some(text) => {
                let span = self.state.design.expression_node(operand).span;
                let found = self.integer_literal(file, span, &text, Some(expected), true);
                if let Some(found) = &found
                    && found != expected
                {
                    self.mismatch(file, span, expected, found);
                }
                self.state.result.expressions[operand.index()] = Some(expected.clone());
            }
            None => {
                if let Some(own) = self.operand_of_an_impl(OperatorTrait::Neg, operand, None, expected, "E0180") {
                    return self.operator_call(whole, OperatorTrait::Neg, operand, &own, None);
                }
            }
        }
        Some(expected.clone())
    }

    /// The code of a committed value: the one place the mismatch of an elaboration value is worded by its missing `Repr`.
    const COMMITTED_VALUE_CODE: &'static str = "E0432";

    /// `found`, the type `expr` was found to have where `expected` was wanted, is a mismatch of `expr` unless the two are
    /// compatible; an event read is the carrier concern's to report. Whether it is a mismatch.
    pub(super) fn report_found_mismatch(&mut self, expr: BodyExpressionId, file: FileId, span: Span, found: Option<CheckedType>, expected: &CheckedType, code: &'static str) -> bool {
        if let Some(found) = found
            && !self.generics().compatible(expr, &found, expected)
            && found != CheckedType::Never
        {
            if self.state.result.event_reads.contains(&expr) || found == CheckedType::Event {
                if found == CheckedType::Event && self.modules().event_result_out_of_place(expr) {
                    return true;
                }
                self.carriers().event_where_another_type_is_expected(expr, expected);
            } else if code == Self::COMMITTED_VALUE_CODE && found.is_elaboration_value() {
                // `E0432` is the code of a committed value alone: an elaboration value has no `Repr` to be committed by
                let message = format!("`{}` has no `Repr`: a carrier holds only a type that implements it (part I §2)", found.name(self.state.design));
                self.coded(file, "E0112", span, message, "no `Repr`");
            } else {
                let (expected_name, found_name) = (expected.name(self.state.design), found.name(self.state.design));
                self.mismatch_coded(file, span, code, &expected_name, &found_name);
            }
            return true;
        }
        false
    }

    /// The function a plain path names, if it names one.
    fn function_named(&self, expr: BodyExpressionId) -> Option<crate::pom::DeclarationId> {
        match self.callee_resolution(expr) {
            Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Fn(_)) => Some(decl),
            _ => None,
        }
    }

    /// An alias's bare name `expr` is the template `Alias {}` of its module, bound by its chain (§8.6.9); a target that names no
    /// module was reported by name resolution.
    fn alias_template(&mut self, expr: BodyExpressionId, alias: crate::pom::DeclarationId) -> Option<CheckedType> {
        let module = self.state.design.alias_module(alias)?;
        let fields = self.state.design.fields_through_alias(Some(alias), &[]);
        self.modules().template_value(expr, module, &fields, None)
    }

    /// The type of the value the template expression `expr` applies again (P5.5): the read of the declaration `base`.
    pub(in crate::types) fn template_base_type(&mut self, expr: BodyExpressionId, base: crate::pom::DeclarationId) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        self.declaration_value(expr, base, file, span)
    }

    /// A function's name used as a value: reached, typed from its signature.
    fn function_value(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let decl = self.function_named(expr)?;
        self.require_visible_at(expr, decl);
        self.reach(decl);
        // `f::<{N + 1}>`: the arguments written after the name instantiate it, as they do at a call (§3.8.5)
        if self.generic_function_named(expr).is_some() && self.writes_generic_arguments(expr) {
            return self.generics().generic_function_value(expr, decl, &[], None);
        }
        if self.state.design.declaration_data(decl).generics_span.is_some() {
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            let message = "a generic function used as a value takes its arguments from the function type expected of it or from the first call of the `let` that holds it: nothing here gives them (§1.4.4)".to_string();
            self.coded(file, "E0181", span, message, "generic arguments unknown");
            return None;
        }
        let (params, ret) = self.signature(decl)?;
        Some(CheckedType::Fn(params, Box::new(ret), Capture::nothing()))
    }

    /// Whether the path `expr` writes generic arguments after the name it ends in.
    fn writes_generic_arguments(&self, expr: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return false };
        let segment = self.state.design.path_node(*path).segments.last();
        !GenericsSolver::angle_arguments(segment.and_then(|segment| segment.arguments.clone())).is_empty()
    }

    /// The generic function `expr` names, `None` for any other expression.
    pub(in crate::types) fn generic_function_named(&self, expr: BodyExpressionId) -> Option<crate::pom::DeclarationId> {
        self.function_named(expr).filter(|decl| self.state.design.declaration_data(*decl).generics_span.is_some())
    }

    /// A generic function's name where a function type is expected: its arguments are what the expected type gives
    /// (§1.4.4, §3.8.6). `None` after a diagnostic.
    fn expected_generic_function(&mut self, expr: BodyExpressionId, function: crate::pom::DeclarationId, params: &[CheckedType], result: &CheckedType) -> Option<CheckedType> {
        self.generic_function_for(expr, function, params, Some(result))
    }

    /// A generic function's name where its parameters are known, and its result when the position says it: the instance the
    /// name stands for, recorded at `expr`. `None` after a diagnostic.
    pub(in crate::types) fn generic_function_for(&mut self, expr: BodyExpressionId, function: crate::pom::DeclarationId, params: &[CheckedType], result: Option<&CheckedType>) -> Option<CheckedType> {
        self.require_visible_at(expr, function);
        self.reach(function);
        let params: Vec<Option<CheckedType>> = params.iter().cloned().map(Some).collect();
        let found = self.generics().generic_function_value(expr, function, &params, result)?;
        self.state.result.expressions[expr.index()] = Some(found.clone());
        Some(found)
    }

    /// The type of `expr` from the expression alone; `None` after a diagnostic.
    pub(in crate::types) fn infer(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        // a value part of a form typed at a `Lift` position is typed at that position
        if let Some(alternatives) = self.state.values.lift_parts.remove(&expr) {
            return self.typed_at_lift_site(expr, alternatives);
        }
        Stack::deep(|| {
            let in_event_position = self.state.values.enters_event_position(expr);
            if in_event_position {
                let parts = self.event_position_parts(expr);
                self.state.values.hand_event_position_to(parts);
            }
            let left = BodyWalk::new(self.state.design).an_operand_leaves(expr);
            let typed = if self.computes_from_an_exit(expr) { self.left_by_an_operand(expr) } else { self.infer_kind(expr) };
            // the operands are checked, and what they are for never runs (§1.5.16)
            let typed = typed.map(|typed| if left { CheckedType::Never } else { typed });
            let mut ty = typed.map(|ty| self.resolved(&ty)).and_then(|ty| self.modules().bundle_result(expr, ty));
            if ty == Some(CheckedType::Event) && !in_event_position && !self.carriers().is_analog_event_placement(expr) {
                ty = Some(self.carriers().event_out_of_place(expr));
            }
            self.modules().record_node_choice(expr, ty.as_ref());
            self.state.result.expressions[expr.index()] = ty.clone();
            ty
        })
    }

    /// Whether an operand of `expr` is written as an exit and gives `expr` its type: `expr` then has no type of its own (§1.5.16). The
    /// arguments of a call, the fields of a struct, a condition and an assigned value are checked against types an exit fits.
    fn computes_from_an_exit(&self, expr: BodyExpressionId) -> bool {
        let walk = BodyWalk::new(self.state.design);
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Call { .. } | BodyExpressionKind::Struct { .. } | BodyExpressionKind::Assign { .. } | BodyExpressionKind::Return(_) | BodyExpressionKind::Break(_) => false,
            BodyExpressionKind::MethodCall { receiver, .. } => walk.always_leaves(*receiver),
            BodyExpressionKind::If { condition, .. } | BodyExpressionKind::While { condition, .. } => walk.tested(*condition) != *condition && walk.an_operand_leaves(expr),
            _ => walk.an_operand_leaves(expr),
        }
    }

    /// The type of `expr`, one of whose operands is an exit: `!`, its operands typed as they are written.
    fn left_by_an_operand(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        for operand in BodyWalk::new(self.state.design).run_first(expr) {
            self.infer(operand);
        }
        Some(CheckedType::Never)
    }

    /// The expressions that give `expr`, which stands in an event position, its value, and so stand in one too (§13 rule 8: an
    /// `Event` is chosen by an `if` or a `match`, held in an aggregate, passed and returned): the sources of its value, the parts of a
    /// tuple and an array, the aggregate a part is taken from, the arguments of a call.
    fn event_position_parts(&self, expr: BodyExpressionId) -> Vec<BodyExpressionId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Tuple(items) | BodyExpressionKind::Array(items) => items.clone(),
            BodyExpressionKind::ArrayRepeat { element, .. } => vec![*element],
            // the aggregate an event is taken from may be written in place
            BodyExpressionKind::Field { expression, .. } | BodyExpressionKind::Index { expression, .. } => vec![*expression],
            BodyExpressionKind::Call { arguments, class: CallClass::Function | CallClass::Unclassified, .. } | BodyExpressionKind::MethodCall { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            _ => BodyWalk::new(self.state.design).value_sources(expr),
        }
    }

    /// The type of `init`, the value of a `let` that writes no type: in a `fn` and a module body a name may hold an `Event` (§13
    /// rule 8), so the value stands in an event position there; in a reaction body an event is read (§13 rule 2).
    pub(in crate::types) fn infer_let_value(&mut self, init: BodyExpressionId) -> Option<CheckedType> {
        self.modules().note_bundle_position(init);
        self.infer_held(init)
    }

    /// The type of `held`, a value a name takes or a part of one, which no type is expected of: an `Event` may be one where a name
    /// may hold it, in a `fn` and in a module body (§13 rule 8).
    pub(super) fn infer_held(&mut self, held: BodyExpressionId) -> Option<CheckedType> {
        if matches!(self.state.values.context(), TypeCheckContext::Function | TypeCheckContext::Module) {
            self.state.values.set_event_slot(held);
        }
        self.infer(held)
    }

    /// The type of `expr` read off the kind of its node, with no type expected of it.
    fn infer_kind(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        match &node.kind {
            BodyExpressionKind::Literal(lit) => self.literal(&lit.kind, file, node.span),
            BodyExpressionKind::Path(_) => self.path(expr),
            BodyExpressionKind::Parenthesized(inner) => {
                if self.state.values.event_slot == Some(expr) {
                    self.state.values.event_slot = Some(*inner);
                }
                self.infer(*inner)
            }
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: operand } => {
                if let Some(text) = self.integer_literal_text(*operand) {
                    let span = self.state.design.expression_node(*operand).span;
                    let ty = self.integer_literal(file, span, &text, None, true);
                    self.state.result.expressions[operand.index()] = ty.clone();
                    return ty;
                }
                match self.infer(*operand) {
                    Some(t) if t.is_integer() || t.is_other_float() || t.is_open_float() => Some(t),
                    Some(CheckedType::F64) | None => Some(CheckedType::F64),
                    // a struct, an enum or a type parameter takes `-` from the `impl` of `Neg` (Appendix H.10)
                    Some(t) if Self::takes_operator_traits(&t) => self.operator_call(expr, OperatorTrait::Neg, *operand, &t, None),
                    // `-c0.cs`: the minus of an item read through a template is an `f64`, as the M1 operators are
                    Some(_) if self.modules().template_read_of(*operand).is_some() => {
                        self.check(*operand, &CheckedType::F64);
                        Some(CheckedType::F64)
                    }
                    Some(other) => {
                        let span = self.state.design.expression_node(*operand).span;
                        self.mismatch(file, span, &CheckedType::F64, &other);
                        None
                    }
                }
            }
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Not, expression: operand } => {
                // An `Event` operand is judged here, as a missing `Not`, not as an `Event` out of place.
                self.state.values.event_slot = Some(*operand);
                match self.infer(*operand) {
                    Some(t) if t.is_integer() => Some(t),
                    Some(CheckedType::Bool) | None => Some(CheckedType::Bool),
                    Some(CheckedType::Event) => self.carriers().negated_event(expr, *operand),
                    // a struct or an enum takes `!` from the `impl` of `Not` (Appendix H.10)
                    Some(t) if Self::takes_operator_traits(&t) => self.operator_call(expr, OperatorTrait::Not, *operand, &t, None),
                    // the operation has no type: the place it stands in says nothing of a result it never had
                    Some(other) => {
                        let message = format!("mismatched types: the operator `!` does not accept `{}` (§1.5)", other.name(self.state.design));
                        self.coded(file, "E0180", node.span, message, "no such operator for this operand");
                        None
                    }
                }
            }
            BodyExpressionKind::Assign { op, left: lhs, right: rhs } => self.assignment(expr, *op, *lhs, *rhs),
            BodyExpressionKind::While { condition: cond, body } => self.while_loop(*cond, body),
            BodyExpressionKind::Loop { body } => {
                self.modules().note_bundle_breaks(expr, body);
                self.loop_expression(body, None)
            }
            BodyExpressionKind::For { pattern: pat, iter, body } => self.for_loop(*iter, *pat, body),
            BodyExpressionKind::Break(value) => self.break_expression(expr, *value),
            BodyExpressionKind::Continue => self.continue_expression(expr),
            BodyExpressionKind::Return(value) => self.return_expression(expr, *value),
            BodyExpressionKind::Try(operand) => self.try_expression(expr, *operand),
            BodyExpressionKind::Cast { expression: operand, value_type: ty } => self.cast(*operand, *ty),
            BodyExpressionKind::Binary { op, left: lhs, right: rhs } => self.binary(expr, *op, *lhs, *rhs),
            BodyExpressionKind::Block(block) => self.statements(&block.statements, None),
            BodyExpressionKind::If { condition: cond, then, else_ } => self.conditional(*cond, then, *else_),
            BodyExpressionKind::Call { .. } => self.call(expr),
            BodyExpressionKind::Match { .. } => self.match_expression(expr, None),
            BodyExpressionKind::MethodCall { .. } => self.method_call(expr),
            BodyExpressionKind::Field { .. } => self.modules().field_read(expr),
            BodyExpressionKind::Tuple(items) => self.tuple_expression(items, None),
            BodyExpressionKind::Array(items) => self.array_expression(expr, items, None),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => self.array_repeat(expr, *elem, *len, None),
            // an element of an array of bundles named as a reference
            BodyExpressionKind::Index { .. } if self.modules().stands_as_bundle_reference(expr) && self.state.design.bundle_named(expr).is_some() => self.modules().bundle_read(expr),
            BodyExpressionKind::Index { expression: base, index } => self.index_expression(expr, *base, *index),
            BodyExpressionKind::Range { low: lo, high: hi, .. } => self.range_expression(file, node.span, *lo, *hi),
            BodyExpressionKind::Struct { path, fields, class: StructClass::StructLiteral } => self.struct_expression(expr, *path, fields),
            BodyExpressionKind::Closure { .. } => self.closure_value(expr),
            // a bundle literal is read only as a connection (`bundle.rs`), never as a value (§7 rules 8, 9)
            BodyExpressionKind::Struct { class: StructClass::BundleLiteral, .. } => self.modules().literal_outside_connection(expr),
                        BodyExpressionKind::Struct { class: StructClass::Template(module), fields, .. } => {
                            let fields = self.state.design.fields_through_alias(self.state.design.alias_named_by(expr), fields);
                            self.modules().template_value(expr, *module, &fields, None)
                        }
            // a name that is no struct: the diagnostic says what it is
            BodyExpressionKind::Struct { path, fields, class: StructClass::Unclassified } => self.struct_expression(expr, *path, fields),
            // a `let` is read by the condition it is (§1.8.2), and a malformed expression has the parser's diagnostic
            BodyExpressionKind::Let { .. } | BodyExpressionKind::Error => {
                self.broken_invariant(file, node.span, "an expression no rule types reached the checker");
                None
            }
        }
    }

    /// `include_str(path)` is the text of a file, a `str`, and a const expression wherever an expression stands (§20 rule 1): its
    /// one argument is a position of row 6 of T1, so a path later than `const` is `E0611` (the judge says it). Its one
    /// argument is a `str`.
    pub(super) fn include_str(&mut self, expr: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        if let [argument] = args {
            self.state.positions.note(argument.value, 6, "the path of `include_str`");
        }
        self.apply(expr, &[CheckedType::Str], args)?;
        Some(CheckedType::Str)
    }

    /// Notes that the value of `expr`, an arithmetic expression through parentheses, is bound by a `let` with no type, so an
    /// open integer literal in it stays open until a later use fixes it (§1.4.9): the choice of `Int<_>` an operator makes
    /// for operands that are open literals is made where the value is read for a type, not where it is bound.
    fn wait_for_use(&mut self, expr: BodyExpressionId) {
        self.state.values.binding_results.insert(expr);
        if let BodyExpressionKind::Parenthesized(inner) = self.state.design.expression_node(expr).kind {
            self.wait_for_use(inner);
        }
    }

    /// Whether the value of `whole` waits for a use, and so do its operands, which are noted before they are typed.
    fn operands_wait_for_use(&mut self, whole: BodyExpressionId, lhs: BodyExpressionId, rhs: BodyExpressionId) -> bool {
        let waits = self.state.values.binding_results.contains(&whole);
        if waits {
            self.wait_for_use(lhs);
            self.wait_for_use(rhs);
        }
        waits
    }

    /// The type of the binary operation `whole`, `lhs op rhs`: the operands are typed under the rule of `op` (§1.5).
    pub(super) fn binary(&mut self, whole: BodyExpressionId, op: BinaryOperator, lhs: BodyExpressionId, rhs: BodyExpressionId) -> Option<CheckedType> {
        let file = self.file_of_expression(lhs);
        let span = self.state.design.expression_node(whole).span;
        match op {
            BinaryOperator::Add | BinaryOperator::Sub | BinaryOperator::Mul | BinaryOperator::Div | BinaryOperator::LessThan | BinaryOperator::LessEqual | BinaryOperator::GreaterThan | BinaryOperator::GreaterEqual => {
                let comparison = matches!(op, BinaryOperator::LessThan | BinaryOperator::LessEqual | BinaryOperator::GreaterThan | BinaryOperator::GreaterEqual);
                let waits = self.operands_wait_for_use(whole, lhs, rhs);
                let typed = match self.operator_by_trait(whole, op, lhs, rhs) {
                    OperatorTyping::Call(typed) => return typed,
                    OperatorTyping::BuiltIn(first_ty) => self.operands_of(first_ty, lhs, rhs, comparison, |t| t.is_integer() || t.is_other_float() || t.is_open_float()),
                    OperatorTyping::Untouched => self.operands(lhs, rhs, comparison, |t| t.is_integer() || t.is_other_float() || t.is_open_float()),
                };
                let ty = match (typed, OperatorTrait::of_binary(op)) {
                    (OperandsTyping::Accepted(t), Some(operator)) if !waits => Some(self.operands_chosen_by_trait(operator, &t)),
                    (OperandsTyping::Accepted(t), _) => Some(t),
                    (OperandsTyping::Floats, _) => Some(CheckedType::F64),
                    (OperandsTyping::Refused, _) => None,
                };
                if comparison { Some(CheckedType::Bool) } else { ty }
            }
            BinaryOperator::And | BinaryOperator::Or => self.carriers().logical(whole, op == BinaryOperator::And, lhs, rhs),
            BinaryOperator::Eq | BinaryOperator::Ne => {
                let (first, second) = self.in_typing_order(lhs, rhs);
                let first_ty = self.infer(first);
                // a struct or an enum with an `impl` of `PartialEq` takes `==` from it, whatever its `Out` (Appendix H.10)
                if let (Some(ty), Some(operator), true) = (&first_ty, OperatorTrait::of_binary(op), first == lhs)
                    && Self::takes_operator_traits(ty)
                    && self.has_operator_impl(operator, ty)
                    && !self.parts_take(operator.trait_item(), ty, rhs)
                {
                    return self.operator_call(whole, operator, lhs, ty, Some(rhs));
                }
                // a value of a type parameter takes `==` from the `PartialEq` its bounds give, which the instance dispatches to its `impl`
                if let (Some(CheckedType::Param(param)), Some(operator), true) = (&first_ty, OperatorTrait::of_binary(op), first == lhs)
                    && self.bound_gives_operator(*param, operator)
                {
                    return self.operator_call(whole, operator, lhs, &CheckedType::Param(*param), Some(rhs));
                }
                match first_ty {
                    Some(t @ (CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_) | CheckedType::GenericFloat { .. } | CheckedType::Str)) => self.check(second, &t),
                    // §1.3.10, H.8 rule 7: an enum, a struct, a tuple, an array, `()` or an `Option` compares
                    // when it implements `PartialEq`.
                    // a function type has no `PartialEq` (§1.2.10, H.10): `E0180` by the same rule as any type that lacks it
                    Some(t) if t.is_composite() || matches!(t, CheckedType::Param(_) | CheckedType::Unit | CheckedType::Fn(..)) => {
                        self.check(second, &t);
                        let span = self.state.design.expression_node(first).span;
                        self.trait_typing().require_trait(file, span, &t, DerivedTrait::PartialEq);
                        self.trait_typing().reach_part_equal_functions(&t);
                    }
                    // any other type compares when it implements the trait, and the core gives none to it (H.8)
                    Some(t) => {
                        self.infer(second);
                        let span = self.state.design.expression_node(first).span;
                        self.trait_typing().require_trait(file, span, &t, DerivedTrait::PartialEq);
                    }
                    None => {
                        self.infer(second);
                    }
                }
                Some(CheckedType::Bool)
            }
            BinaryOperator::Rem | BinaryOperator::BitXor | BinaryOperator::BitAnd | BinaryOperator::BitOr => {
                let bitwise = op != BinaryOperator::Rem;
                let waits = self.operands_wait_for_use(whole, lhs, rhs);
                let (first, _) = self.in_typing_order(lhs, rhs);
                let mark = self.state.diagnostics.count();
                // `%` of two floats of one width is the truncated remainder (§1.5.22); a struct, an enum or a type parameter takes the operator from the `impl` of its trait; a built-in type does when the
                // project writes an `impl` of the trait for it and the right operand is no bare literal (Appendix H.10)
                let first_ty = match self.operator_by_trait(whole, op, lhs, rhs) {
                    OperatorTyping::Call(typed) => return typed,
                    OperatorTyping::BuiltIn(first_ty) => first_ty,
                    OperatorTyping::Untouched => self.infer(first),
                };
                match self.operands_of(first_ty, lhs, rhs, false, |t| t.is_integer() || (bitwise && *t == CheckedType::Bool) || (!bitwise && t.is_float())) {
                    OperandsTyping::Accepted(t) => Some(OperatorTrait::of_binary(op).filter(|_| !waits).map_or_else(|| t.clone(), |operator| self.operands_chosen_by_trait(operator, &t))),
                    // `%` whose first operand has its error already reads as the M1 operators do, an `f64`
                    OperandsTyping::Floats if !bitwise => Some(CheckedType::F64),
                    OperandsTyping::Floats | OperandsTyping::Refused => {
                        self.mistyped_operator(file, span, op, mark);
                        None
                    }
                }
            }
            BinaryOperator::Shl | BinaryOperator::Shr => {
                let mark = self.state.diagnostics.count();
                match self.infer(lhs) {
                    Some(t) if t.is_integer() => {
                        self.shift_amount(rhs);
                        Some(t)
                    }
                    Some(t) if Self::takes_operator_traits(&t) => OperatorTrait::of_binary(op).and_then(|operator| self.operator_call(whole, operator, lhs, &t, Some(rhs))),
                    _ => {
                        self.mistyped_operator(file, span, op, mark);
                        None
                    }
                }
            }
        }
    }

    /// `E0180` at `span` for operands the operator `op` does not accept (§1.5), unless typing them, from `mark` on,
    /// already said what is wrong.
    fn mistyped_operator(&mut self, file: FileId, span: Span, op: BinaryOperator, mark: usize) {
        let Some(operator) = OperatorTrait::of_binary(op) else { return };
        if self.state.diagnostics.count() == mark {
            let symbol = operator.symbol();
            self.coded(file, "E0180", span, format!("mismatched types: the operator `{symbol}` does not accept these operands (§1.5)"), "no such operator for these operands");
        }
    }

    /// The two operands of an operator that takes one type, typed in the order `in_typing_order` gives, the second checked
    /// against the first. That type when `accepts` it; otherwise both operands are held to `f64`,
    /// as the M1 operators always were, unless the first is refused (`OperandsTyping`). An `ordering` operator (`<`, `<=`,
    /// `>`, `>=`) also takes an enum that derives `PartialOrd` (§2 rule 5), compared in
    /// declaration order; the result is then that enum.
    fn operands(&mut self, lhs: BodyExpressionId, rhs: BodyExpressionId, ordering: bool, accepts: impl Fn(&CheckedType) -> bool) -> OperandsTyping {
        let (first, _) = self.in_typing_order(lhs, rhs);
        let first_ty = self.infer(first);
        self.operands_of(first_ty, lhs, rhs, ordering, accepts)
    }

    /// [`ExpressionTyping::operands`] with the type of the first operand already inferred.
    fn operands_of(&mut self, first_ty: Option<CheckedType>, lhs: BodyExpressionId, rhs: BodyExpressionId, ordering: bool, accepts: impl Fn(&CheckedType) -> bool) -> OperandsTyping {
        let (first, second) = self.in_typing_order(lhs, rhs);
        match first_ty {
            Some(t) if accepts(&t) => {
                self.check(second, &t);
                OperandsTyping::Accepted(t)
            }
            Some(t) if ordering && (t.is_composite() || matches!(t, CheckedType::Param(_))) => {
                self.check(second, &t);
                let file = self.file_of_expression(first);
                let span = self.state.design.expression_node(first).span;
                self.trait_typing().require_trait(file, span, &t, DerivedTrait::PartialOrd);
                OperandsTyping::Accepted(t)
            }
            // both operands read through a template: the M1 operators are `f64`
            _ if self.modules().template_read_of(first).is_some() => {
                self.check(first, &CheckedType::F64);
                self.check(second, &CheckedType::F64);
                OperandsTyping::Floats
            }
            found => {
                if let Some(found) = found
                    && !self.state.literals.takes(&found, &CheckedType::F64)
                {
                    let file = self.file_of_expression(first);
                    let span = self.state.design.expression_node(first).span;
                    self.mismatch(file, span, &CheckedType::F64, &found);
                    // the operator takes neither operand's type: that is one mistake, and the second is read for its own
                    self.infer(second);
                    return OperandsTyping::Refused;
                }
                self.check(second, &CheckedType::F64);
                OperandsTyping::Floats
            }
        }
    }

    /// The two operands of one type in the order they are typed: the one that says more of that type first, so the other is
    /// checked against it (`OperandType`); as written when neither says more.
    pub(super) fn in_typing_order(&mut self, lhs: BodyExpressionId, rhs: BodyExpressionId) -> (BodyExpressionId, BodyExpressionId) {
        if self.operand_type(lhs) > self.operand_type(rhs) { (rhs, lhs) } else { (lhs, rhs) }
    }

    /// What the operand `expr` says of its type by itself.
    fn operand_type(&mut self, expr: BodyExpressionId) -> OperandType {
        if self.modules().template_read_of(expr).is_some() {
            return OperandType::TemplateRead;
        }
        if self.is_panic_call(expr) || self.waiting_form(expr).is_some_and(|form| form.needs_its_expected_type()) {
            return OperandType::Waiting;
        }
        match self.open_literal(expr) {
            Some(OpenLiteralKind::Integer) => OperandType::IntegerLiteral,
            Some(OpenLiteralKind::Float) => OperandType::FloatLiteral,
            None => OperandType::Own,
        }
    }

    /// Whether `expr` is a call of `panic`, whose result its position types.
    fn is_panic_call(&self, expr: BodyExpressionId) -> bool {
        self.panic_path(expr).is_some()
    }

    /// Whether `expr` is a call of `panic` that writes no `::<T>`.
    fn is_panic_without_type(&self, expr: BodyExpressionId) -> bool {
        self.panic_path(expr).is_some_and(|path| {
            let segment = self.state.design.path_node(path).segments.last();
            GenericsSolver::angle_arguments(segment.and_then(|segment| segment.arguments.clone())).is_empty()
        })
    }

    /// The path the call `expr` names `panic` by; `None` for any other expression.
    fn panic_path(&self, expr: BodyExpressionId) -> Option<PathId> {
        let design = self.state.design;
        let BodyExpressionKind::Call { callee, .. } = &design.expression_node(design.same_value(expr)).kind else { return None };
        let BodyExpressionKind::Path(path) = &design.expression_node(*callee).kind else { return None };
        let PomResolution::Declaration(declaration) = design.path_node(*path).segments.last()?.resolution else { return None };
        (design.language_items().item(declaration) == Some(LanguageItem::Panic)).then_some(*path)
    }

    /// The right operand of `<<` or `>>`: any integer type; a bare literal there
    /// expects nothing and is `i32`.
    fn shift_amount(&mut self, rhs: BodyExpressionId) {
        match self.infer(rhs) {
            Some(t) if t.is_integer() => {}
            Some(other) => {
                let file = self.file_of_expression(rhs);
                let span = self.state.design.expression_node(rhs).span;
                self.checker.mismatch_text(file, span, "an integer type", &other.name(self.checker.state.design));
            }
            None => {}
        }
    }

    /// `expr as T`: between any two of the integer types and `f64`, from `bool` to an integer
    /// type (§1 rule 1), and from any type to itself, which gives the value; any other pair is `E0182` naming both types (§1.4.5).
    fn cast(&mut self, operand: BodyExpressionId, ty: crate::pom::BodyTypeId) -> Option<CheckedType> {
        let target = self.lower_type(ty);
        // `c0.n as f64`: `as` gives its result a type, never its operand (§1.4.5), so an item read through a template there has
        // no type the checker can give (§8.4.8, `E0181`)
        if self.modules().untyped_template_operand(operand) {
            return target;
        }
        let source = self.infer(operand);
        let target = target?;
        if let Some(source) = &source
            && *source != target
            && !self.cast_has_impl(source, &target)
            && !self.is_own_type_once_literals_meet(source, &target)
        {
            let file = self.file_of_expression(operand);
            let span = self.state.design.expression_node(operand).span;
            let (found, wanted) = (source.name(self.state.design), target.name(self.state.design));
            self.coded(file, "E0182", span, format!("no `as` conversion from `{found}` to `{wanted}`"), &format!("`{found}` does not convert `as` `{wanted}`"));
        }
        // a cast to the same type is the value, with the warning `W0101` (§1.4.5), and a conversion like any other: a value
        // that may be a closure that captures does not become a written function pointer through it (§1.2.10, §1.2.11)
        if let Some(source) = source.filter(|found| *found == target) {
            let file = self.file_of_expression(operand);
            let span = self.state.design.expression_node(operand).span;
            let name = target.name(self.state.design);
            // a closure that captures has no function pointer type: its cast to one is `E0180`, not a cast to its own type
            if !self.may_capture(&source) {
                self.checker.warn(file, "W0101", span, format!("`as {name}` casts a `{name}` to its own type: the value is unchanged"), &format!("already a `{name}`"));
            }
            self.convert_capture(operand, &source, &target);
        }
        Some(target)
    }

    /// Whether `source`, whose open literals (`(Float<_>, Float<_>)` of `(2.0, 1.0)`) take the types at their places in `target`,
    /// is `target` itself: the cast is then to its own type, which gives the value (§1.4.4, §1.4.5). The literals are met only
    /// when they admit the target.
    fn is_own_type_once_literals_meet(&mut self, source: &CheckedType, target: &CheckedType) -> bool {
        if !self.state.literals.admits(source, target) || self.state.literals.meet(source, target).is_err() {
            return false;
        }
        self.resolved(source) == *target
    }

    /// Whether `source as target` is the function of an `impl As<target> for source` that `std` writes, one per row of §1.4.5: the
    /// impl's self type and its argument read against the two types by the one comparison, the impl's parameters free.
    fn cast_has_impl(&mut self, source: &CheckedType, target: &CheckedType) -> bool {
        let design = self.state.design;
        // a type parameter casts as its bounds say (`T: As<f64>`), as every item through a bound is read
        if let CheckedType::Param(param) = source {
            return self.bound_gives_cast(*param, target);
        }
        let (Some(trait_declaration), Some(function)) = (design.language_items().declaration(LanguageItem::As), design.language_items().declaration(LanguageItem::AsCastFunction)) else { return false };
        let name = design.declaration_data(function).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        // the impls that apply to the source: written for it, or blanket with every bound met (an enum without fields, `EnumWithoutFields`)
        let table = std::rc::Rc::clone(&self.state.traits);
        let owners: Vec<DeclarationId> = table.implementing(source, trait_declaration, &mut |candidate, bound| BoundCheck::new(&mut *self).satisfies(candidate, bound)).iter().map(|entry| entry.declaration).collect();
        owners.into_iter().any(|owner| {
            let Some((Some(self_type), arguments)) = BoundCheck::new(self).impl_header(owner, trait_declaration, source) else { return false };
            let Some(GenericValue::Type(wanted)) = arguments.first() else { return false };
            let signature = self.generics().generic_signature(owner);
            let mut inference = Inference::new(&signature);
            inference.unify(&self_type, source);
            inference.unify(wanted, target);
            let found = inference.found();
            self.state.traits.item(owner, &name).is_some() && found.apply(&self_type).fits(source) && found.apply(wanted).fits(target)
        })
    }

    /// Whether a bound of the type parameter `param` gives `As<target>`: written (`T: As<u8>`), or by an `impl` a bound implies
    /// (`T: EnumWithoutFields` and the blanket `As<UInt<M>>` of `std`), the `cast` with the target its argument.
    fn bound_gives_cast(&mut self, param: DeclarationId, target: &CheckedType) -> bool {
        let design = self.state.design;
        let (Some(trait_declaration), Some(function)) = (design.language_items().declaration(LanguageItem::As), design.language_items().declaration(LanguageItem::AsCastFunction)) else { return false };
        let name = design.declaration_data(function).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let given = self.generics().trait_member_candidates(param, crate::types::AssociatedName::function(&name));
        let written = given.into_iter().any(|(item, arguments)| {
            design.declaration_data(item).parent == Some(trait_declaration) && arguments.is_some_and(|arguments| matches!(arguments.values.first(), Some(GenericValue::Type(wanted)) if wanted == target))
        });
        // an `impl` a bound implies gives the cast too, read as the bound check reads it (`T: EnumWithoutFields` has `As<u8>`)
        written || BoundCheck::new(self).implements_trait(&CheckedType::Param(param), trait_declaration, vec![GenericValue::Type(target.clone())])
    }

    /// `if cond { then } else { else_ }`: with an `else` the common type of the two blocks;
    /// without one, `()`.
    fn conditional(&mut self, cond: BodyExpressionId, then: &BlockNode, else_: Option<BodyExpressionId>) -> Option<CheckedType> {
        self.condition(cond);
        let before = self.state.values.flow.assigned.clone();
        let (found, after_then, after_else) = match else_ {
            // `if c { 0 } else { count + 1 }`: the first arm that is not a bare integer literal gives
            // the type the literal takes (local literal typing).
            Some(else_) if self.block_waits(then) => {
                // the arms meet in the `if`'s type (§1.2.11)
                let else_ty = self.infer(else_).map(|found| self.opened_choice(&found));
                let after_else = self.state.values.flow.end_branch(&before);
                self.statements(&then.statements, else_ty.as_ref());
                (else_ty, self.state.values.flow.end_branch(&before), after_else)
            }
            _ => {
                let then_ty = self.statements(&then.statements, None);
                let after_then = self.state.values.flow.end_branch(&before);
                let (found, after_else) = match (else_, then_ty) {
                    // a `then` that never completes takes the type of the `else`
                    (Some(else_), Some(CheckedType::Never)) => (self.infer(else_), self.state.values.flow.end_branch(&before)),
                    (Some(else_), Some(t)) => {
                        let t = self.opened_choice(&t);
                        self.check(else_, &t);
                        (Some(t), self.state.values.flow.end_branch(&before))
                    }
                    (Some(else_), None) => {
                        self.infer(else_);
                        (None, self.state.values.flow.end_branch(&before))
                    }
                    (None, Some(CheckedType::Never)) => (Some(CheckedType::Unit), before.clone()),
                    (None, Some(t)) if t != CheckedType::Unit => {
                        let file = self.file_of_expression(cond);
                        self.mismatch(file, then.span, &CheckedType::Unit, &t);
                        (Some(CheckedType::Unit), before.clone())
                    }
                    (None, t) => (t, before.clone()),
                };
                (found, after_then, after_else)
            }
        };
        self.state.values.flow.assigned = Assigned::join([after_then, after_else]);
        found
    }

    /// The type of a literal of `kind` written at `span` of `file`, with no type expected of it (§1.4).
    fn literal(&mut self, kind: &LiteralKind, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        match kind {
            // §1.4.2: a suffix gives the type; an SI-suffixed literal is always an `f64` (A.2 rule 1)
            LiteralKind::Float { raw, .. } if NumberLiteral::new(raw).has_single_suffix() => {
                self.check_float_literal(file, span, raw, &CheckedType::F32);
                Some(CheckedType::F32)
            }
            // an unsuffixed literal with no expected type is `Float<_>`, its width a variable its uses fix, `f64` when none
            // does (§1.4.2, §1.4.4); its range is judged in the width it settles to (`E0909`, A.8 rule 8, QD5)
            LiteralKind::Float { raw, .. } if NumberLiteral::new(raw).float_suffix().is_empty() => Some(self.state.literals.float_literal(file, span, raw)),
            // an SI-suffixed literal is always an `f64` (A.2 rule 1)
            LiteralKind::Float { .. } => Some(CheckedType::F64),
            LiteralKind::Bool(_) => Some(CheckedType::Bool),
            LiteralKind::Integer(text) if FloatText::is(text) => {
                let ty = FloatText::suffix(text);
                if let Some(ty) = &ty {
                    self.check_float_literal(file, span, text, ty);
                }
                ty
            }
            LiteralKind::Integer(text) => self.integer_literal(file, span, text, None, false),
            LiteralKind::Str { .. } => Some(CheckedType::Str),
        }
    }

    /// The type of the integer literal `text`: its suffix, else `expected`, else `{integer}`, an inference variable whose sign
    /// and width its uses fix and the end of the body gives the default `i32` (§1.4.2, §1.4.4). A suffix of another type than
    /// `expected` is a mismatch; a value outside the type's range is `E0909`, judged where the type is known (at the end of the
    /// body for a literal typed by a variable); a suffix that names no integer type is the lexer's to refuse. With
    /// `negated` the literal is the operand of a unary `-`.
    pub(super) fn integer_literal(&mut self, file: FileId, span: Span, text: &str, expected: Option<&CheckedType>, negated: bool) -> Option<CheckedType> {
        let suffix = NumberLiteral::new(text).integer_suffix_text();
        let ty = match suffix {
            // no type, or an open one, expected: the literal's own variable, met with the open type
            _ if suffix.is_empty() && expected.is_none_or(CheckedType::is_open_integer) => {
                let value = NumberLiteral::new(text).integer_value().unwrap_or(u128::MAX);
                let own = self.state.literals.integer_literal(file, span, text, (value, negated));
                return match expected {
                    Some(expected) => {
                        let _met = self.state.literals.meet(&own, expected);
                        Some(expected.clone())
                    }
                    None => Some(own),
                };
            }
            _ if suffix.is_empty() => {
                let expected = expected.cloned().unwrap_or(CheckedType::Integer(32));
                self.state.literals.integer_literal_takes(file, span, &expected);
                expected
            }
            _ => {
                match NumberFamily::of_name(suffix) {
                    Some((NumberFamily::Unsigned, width)) => CheckedType::UnsignedInteger(u32::from(width)),
                    Some((NumberFamily::Signed, width)) => CheckedType::Integer(u32::from(width)),
                    _ if suffix.starts_with(['u', 'i']) => {
                        self.broken_invariant(file, span, "a suffix that names no integer type passed the lexer");
                        return None;
                    }
                    _ => {
                        self.broken_invariant(file, span, "a suffix that names no number type passed the lexer");
                        return None;
                    }
                }
            }
        };
        if let Some(expected) = expected
            && *expected != ty
        {
            return Some(ty);
        }
        self.check_integer_literal_range(file, span, text, &ty, negated);
        Some(ty)
    }

    /// `E0909` at `span` of `file` when the integer literal `text`, the operand of a unary `-` when `negated`, is beyond the
    /// range of its type `ty` (A.8 rule 8). A type whose width is a const term of the generic item (`Int<N>`) is judged in each
    /// instance: the literal is recorded for the elaborator (§1.4.9).
    pub(super) fn check_integer_literal_range(&mut self, file: FileId, span: Span, text: &str, ty: &CheckedType, negated: bool) {
        if matches!(ty, CheckedType::GenericInteger { width, .. } if !matches!(width, ConstTerm::Value(_))) {
            self.state.result.generic_width_literals.insert((file, span), negated);
        }
        let value = NumberLiteral::new(text).integer_value();
        if let (Some(value), Some(max)) = (value, ty.literal_max(negated))
            && value > max
        {
            let name = ty.name(self.state.design);
            let message = format!("`{text}` is out of range: an integer literal beyond the range of `{name}`");
            self.report(file, Diagnostic::new("E0909", message, span, "literal out of range").with_help("write a value the type holds, or a wider type"));
        }
    }

    /// The text of `expr` when it is an integer literal without an `f64` suffix, through parens.
    pub(in crate::types) fn integer_literal_text(&self, expr: BodyExpressionId) -> Option<String> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.integer_literal_text(*inner),
            BodyExpressionKind::Literal(lit) => match &lit.kind {
                LiteralKind::Integer(text) if !FloatText::is(text) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the value of `block` takes its type from another arm: an integer literal with no
    /// suffix, or `None`.
    fn block_waits(&mut self, block: &BlockNode) -> bool {
        self.state.design.block_tail(block).is_some_and(|value| self.integer_literal_waits(value) || self.is_open_unit_variant(value))
    }

    /// Whether `expr` is an integer literal with no suffix, through parentheses: its type is the one its position gives.
    pub(super) fn integer_literal_waits(&self, expr: BodyExpressionId) -> bool {
        self.open_literal(expr) == Some(OpenLiteralKind::Integer)
    }

    /// The read `expr` of the `const` `decl`, of the written type `value_type`: visible where it is read, read through a type
    /// as a trait function with no parameter is called (§3.7.1, §3.7.8), and reached, so its value is checked.
    fn constant_read(&mut self, expr: BodyExpressionId, decl: crate::pom::DeclarationId, value_type: crate::pom::BodyTypeId) -> Option<CheckedType> {
        self.require_visible_at(expr, decl);
        let value = self.associated_constant(expr, decl, value_type);
        self.reach(decl);
        value
    }

    /// A name: a param, a constant, a parameter or local binding, or a function as a value.
    fn path(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Path(path) = &node.kind else { return None };
        let file = self.file_of_expression(expr);
        let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
        match res {
            // `T::WIDTH` (§2): the level count of the owner's `Repr`, which the core knows for every type that has one
            PomResolution::Declaration(decl) if self.state.design.language_items().item(decl) == Some(LanguageItem::ReprWidth) => self.repr_width_path(expr, decl, file, node.span),
            // a primitive type is no value (`bool`, `u8` below)
            PomResolution::Declaration(_) if self.state.design.language_items().primitive(res).is_some() => self.primitive_as_value(*path, file, node.span),
            PomResolution::Declaration(decl) => self.declaration_value(expr, decl, file, node.span),
            PomResolution::Ground => Some(CheckedType::AnyNode),
            PomResolution::PreludeFamily { .. } => self.primitive_as_value(*path, file, node.span),
            PomResolution::Deferred(_) => match self.carriers().width_read(expr) {
                Some(width) => Some(width),
                None if let Some(read) = self.primitive_owned_constant(expr) => read,
                None => {
                    let written = self.state.design.path_node(*path).segments.iter().map(|segment| segment.name.text.as_str()).collect::<Vec<_>>().join("::");
                    self.coded(file, "E0161", node.span, format!("`{written}` does not resolve (§1.1)"), "names nothing");
                    None
                }
            },
            PomResolution::Unresolved => {
                self.broken_invariant(file, node.span, "a name the resolver left unresolved reached the checker with no diagnostic");
                None
            }
        }
    }

    /// The value the path `expr` reads when it names the declaration `decl`, at `span` of `file`: a `const`, a param, a carrier,
    /// a local, a constructor, a function, a module's template; a name of another kind is no value. `None` after a diagnostic.
    fn declaration_value(&mut self, expr: BodyExpressionId, decl: crate::pom::DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        let kind = self.state.design.declaration_data(decl).kind.clone();
        match kind {
            DeclarationKind::Const(c) => self.constant_read(expr, decl, c.value_type),
            DeclarationKind::Param(p) => self.lower_type(p.value_type),
            // §3.8.3: a const parameter is a const expression of its declared type wherever it is in scope
            DeclarationKind::GenericParam(GenericParamData::Const { value_type: ty, .. }) => self.lower_type(ty),
            // a type parameter names a type: read where a value is, it has no value to give its position (§1.4.4)
            DeclarationKind::GenericParam(GenericParamData::Type { .. }) => {
                let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                self.report(file, Diagnostic::new("E0180", format!("mismatched types: expected a value, found the type parameter `{name}`, which names a type"), span, "a type where a value is"));
                None
            }
            // a bundle is no value: it is named where a reference is (§7 rule 9)
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) if self.state.design.is_bundle_owner(decl) => self.modules().bundle_read(expr),
            DeclarationKind::Port(p) => self.carriers().read_type(decl, p.value_type),
            DeclarationKind::Signal(s) => self.carriers().read_type(decl, s.value_type).map(|read| self.modules().generated_read(expr, decl, read)),
            DeclarationKind::FnParam(FnParamData::Variadic { .. }) => self.variadic_read(file, span, decl),
            DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => self.local_read(expr, decl, file, span),
            DeclarationKind::Struct(_) | DeclarationKind::Variant(_) => self.constructor_value(expr, decl, file, span),
            // §1.2.10: a function's name is a value of type `fn(T..) -> U`
            DeclarationKind::Fn(_) => self.function_value(expr),
            // §8.4.1 amendment: a module's name is the template `Name {}`, every param at its default
            DeclarationKind::Module(_) => self.modules().template_value(expr, decl, &[], None),
            DeclarationKind::Alias(_) => self.alias_template(expr, decl),
            other => {
                self.declaration_that_is_no_value(decl, &other, file, span);
                None
            }
        }
    }

    /// The name of `decl`, of the kind `kind`, where a value goes: a type or a nature is no value (`E0180`), and a namespace, an
    /// `use` or a trait names nothing a value position takes (`E0161`), as in a call of it.
    fn declaration_that_is_no_value(&mut self, decl: crate::pom::DeclarationId, kind: &DeclarationKind, file: crate::pom::FileId, span: crate::msl::Span) {
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let what = RefusedForm::declaration_name(kind);
        if matches!(kind, DeclarationKind::Namespace(_) | DeclarationKind::Use(_) | DeclarationKind::Trait(_)) {
            self.coded(file, "E0161", span, format!("`{name}` names no value: it is a {what} (§1.5)"), "names no value");
        } else {
            self.mismatch_text(file, span, "a value", &format!("`{name}`, a {what}"));
        }
    }

    /// A primitive type written where a value goes (`u8`, `bool`): a type is no value (`E0180`).
    fn primitive_as_value(&mut self, path: crate::pom::PathId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        let written = self.state.design.path_node(path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone());
        self.mismatch_text(file, span, "a value", &format!("the type `{written}`"));
        None
    }

    /// `Owner::WIDTH`, the item `width` of `Repr` read through a type (§2): a `u32` known for every type with a `Repr`;
    /// `E0112` naming the member for a type without one.
    fn repr_width_path(&mut self, expr: BodyExpressionId, width: crate::pom::DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        if let Some(levels) = self.carriers().width_read(expr) {
            return Some(levels);
        }
        let named = |item: Option<crate::pom::DeclarationId>| item.and_then(|item| self.state.design.declaration_data(item).name.as_ref()).map_or_else(String::new, |name| name.text.clone());
        let member = format!("{}::{}", named(self.state.design.declaration_data(width).parent), named(Some(width)));
        self.coded(file, "E0112", span, format!("`{member}` is read of a type that implements `Repr` (§2)"), "no `Repr`");
        None
    }

    /// A read of a parameter or a local binding `decl`: a handle read, or the binding's own type, judged for a read before
    /// its assignment, a closure still to be typed, a feedback, a continuous `let` in a const context and a template.
    fn local_read(&mut self, expr: BodyExpressionId, decl: crate::pom::DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        // a handle read: the value of a discrete carrier, the node itself (§3.1.5, §3.1.6)
        let whole = self.modules().binding_type(decl);
        if let Some(read) = self.modules().handle_read(decl) {
            // a bundle handle is named as a receiver, the base of a field or a reference, never read (§7 rule 9)
            if self.modules().is_bundle_type(&read) && !self.state.design.is_method_receiver(expr) && !self.state.design.is_field_base(expr) {
                return self.modules().bundle_read(expr);
            }
            return Some(read);
        }
        let local = whole.map(|whole| self.modules().generated_local(expr, decl, whole));
        if self.read_before_assignment(file, span, decl) {
            return local;
        }
        if self.state.values.pending_functions.contains_key(&decl) {
            let message = "a generic function held by a `let` with no written type takes its arguments from its first call: call it before using it as a value (§1.4.4)".to_string();
            self.coded(file, "E0181", span, message, "generic arguments unknown");
            return None;
        }
        if self.state.values.pending_closures.contains_key(&decl) {
            let message = "a closure whose parameters have no written type is typed by its first call: call it before using it as a value (§1.4.4)".to_string();
            self.coded(file, "E0181", span, message, "parameter type unknown");
            return None;
        }
        if local.is_none() && self.state.modules.is_open_let(decl) {
            return self.modules().self_read(file, span, decl);
        }
        // a `let` of a placement names an instance (§8.2.14); one of a template holds a value of the module's
        // type, read and placed as a `const` or a param template is (§8.4.1, §8.4.4)
        if let Some(CheckedType::Module(module)) = &local
            && self.modules().binds_an_instance(decl)
        {
            return self.modules().instance_as_value(file, span, decl, module.declaration);
        }
        if local.is_none() && !self.state.values.poisoned.contains(&decl) {
            if self.state.values.fn_where {
                self.coded(file, "E0188", span, "the `where` of a `fn` is a const expression over its const generics and associated consts: a parameter has a value at the call only (§3 rule 8)".to_string(), "a parameter is not `const`");
            } else {
                self.broken_invariant(file, span, "the checker gave no type to a name that is read");
            }
        }
        local
    }

    /// The statements of a block, a function body or an analog block; the type of the block is
    /// that of its last expression without a `;`, else `()`. With an `expected` type the last
    /// expression is checked against it.
    pub(in crate::types) fn statements(&mut self, stmts: &[BodyStatementId], expected: Option<&CheckedType>) -> Option<CheckedType> {
        self.statements_as(stmts, expected, "E0180")
    }

    /// `statements`, where a mismatch of the block's value carries `code` (see `check_as`).
    fn statements_as(&mut self, stmts: &[BodyStatementId], expected: Option<&CheckedType>, code: &'static str) -> Option<CheckedType> {
        let mut value = Some(CheckedType::Unit);
        // Whether a statement never completes: a block with no final expression is then `!`.
        let mut diverged = false;
        for (i, stmt) in stmts.iter().enumerate() {
            let last = i + 1 == stmts.len();
            value = Some(CheckedType::Unit);
            let node = self.state.design.statement_node(*stmt).clone();
            let file = self.state.design.declaration_data(node.owner).file;
            match &node.kind {
                BodyStatementKind::Let { pattern: pat, value_type: ty, initial_value: init, else_ } => self.let_statement(file, *pat, *ty, *init, else_.as_ref()),
                BodyStatementKind::Expression { expression: expr, semi } => {
                    if last && !semi {
                        match expected {
                            Some(expected) => {
                                self.check_as(*expr, expected, code);
                                value = Some(expected.clone());
                            }
                            None => value = self.infer(*expr),
                        }
                    } else {
                        diverged |= self.infer(*expr) == Some(CheckedType::Never);
                    }
                }
                // an item of a block is a declaration, checked as one (§1.5): the statement itself has no value
                BodyStatementKind::Empty | BodyStatementKind::Item(_) => {}
                BodyStatementKind::Contribution { left: lhs, right: rhs } => self.analog().contribution(file, node.span, *lhs, *rhs),
                BodyStatementKind::Commit { place, value, after } => self.carriers().commit(file, node.span, *place, *value, *after),
                BodyStatementKind::Signal(_) | BodyStatementKind::Reaction(_) => {
                    // `E0404` and `E0121` of the parser, before any check
                    self.broken_invariant(file, node.span, "a `signal` or an `on` stands in a block");
                }
            }
            diverged |= !matches!(node.kind, BodyStatementKind::Expression { .. }) && BodyWalk::new(self.state.design).statement_always_leaves(*stmt);
        }
        if diverged && value == Some(CheckedType::Unit) { Some(CheckedType::Never) } else { value }
    }

    /// `let x = init;`, `let x: T = init;`, and `let x;` or `let x: T;` (§1.7.5):
    /// the binding takes the annotation, else the type of the initializer, else the type of its
    /// first assignment.
    fn let_statement(&mut self, file: crate::pom::FileId, pat: crate::pom::PatternId, ty: Option<crate::pom::BodyTypeId>, init: Option<BodyExpressionId>, else_: Option<&BlockNode>) {
        let pat_node = self.state.design.pattern_node(pat).clone();
        let BodyPatternKind::Identifier { sub: None, binding, resolution: PomResolution::Unresolved, .. } = &pat_node.kind else {
            self.patterns().let_pattern(file, pat, ty, init, else_);
            return;
        };
        if else_.is_some() {
            self.patterns().let_pattern(file, pat, ty, init, else_);
            return;
        }
        if let Some(t) = ty.filter(|t| self.has_placeholder(*t)) {
            // `_` is filled by the type of the initializer, which is then checked against the whole written type, so what the
            // written parts expect flows into it (§1.2.12, `placeholders.rs`); a diagnostic of the first reading is not repeated
            let found = init.and_then(|init| self.infer(init));
            let Some(found) = found else {
                if init.is_none() {
                    self.lower_type(t);
                }
                self.state.values.poisoned.insert(*binding);
                return;
            };
            if !self.fill_checked(file, t, &found) {
                self.state.values.poisoned.insert(*binding);
                return;
            }
        }
        let annotated = match ty {
            Some(t) => match self.lower_reference_type(t) {
                Some(t) => Some(t),
                None => {
                    if let Some(init) = init {
                        self.state.values.refused_positions.insert(init);
                        self.infer(init);
                    }
                    self.state.values.poisoned.insert(*binding);
                    return;
                }
            },
            None => None,
        };
        // nothing tells what `panic` gives a `let` that writes no type, and no `::<T>` does
        if annotated.is_none()
            && let Some(init) = init
            && self.is_panic_without_type(init)
        {
            self.infer(init);
            let span = self.state.design.expression_node(init).span;
            let message = "the type `panic` gives cannot be inferred: nothing here expects one, so write `panic::<T>` or the type of the `let` (§1 rule 11)".to_string();
            self.coded(file, "E0181", span, message, "generic arguments unknown");
            self.state.values.poisoned.insert(*binding);
            return;
        }
        if annotated.is_none()
            && let Some(init) = init
            && let Some(closure) = self.closure_expression(init)
            && self.has_open_parameter(closure)
            && closure == init
        {
            self.defer_closure(*binding, closure);
            return;
        }
        // `let g = idf;` of a generic function waits for its first call as a closure does (§1.4.4)
        if annotated.is_none()
            && let Some(init) = init
            && self.generic_function_named(init).is_some()
            && !self.writes_generic_arguments(init)
        {
            self.state.values.pending_functions.insert(*binding, vec![init]);
            return;
        }
        // a reference is bound where it is declared: it names what it stands for and is never assigned (§3.1.5)
        if init.is_none() && annotated.as_ref().is_some_and(|ty| ty.is_carrier_element() || self.modules().is_bundle_type(ty)) {
            let span = self.state.design.pattern_node(pat).span;
            self.coded(file, "E0133", span, "a `let` of a reference type binds its reference where it is declared".to_string(), "a reference with no initializer");
            self.state.values.poisoned.insert(*binding);
            return;
        }
        let bound = match (annotated, init) {
            (Some(t), Some(init)) => {
                self.check(init, &t);
                self.modules().note_reference_binding(*binding, &t);
                Some(t)
            }
            // the local is a place where every value assigned to it meets the first (§1.2.11)
            (None, Some(init)) => {
                self.wait_for_use(init);
                self.infer_let_value(init).map(|found| self.opened(&found))
            }
            (annotated, None) => {
                self.state.values.deferred.insert(*binding);
                if let Some(t) = annotated {
                    self.state.result.locals.insert(*binding, t);
                }
                return;
            }
        };
        if let Some(closure) = init.and_then(|i| self.closure_expression(i)) {
            self.state.values.closure_locals.insert(*binding, closure);
        }
        if let Some(init) = init {
            self.state.values.let_values.insert(*binding, init);
        }
        match bound {
            Some(t) => {
                // the local has its initializer's type: a float literal's width nothing fixed takes its default (§1.4.4)
                let t = self.state.literals.bound(&t);
                if let (None, Some(init)) = (ty, init) {
                    self.modules().wait_for_template_use(*binding, init);
                }
                self.modules().note_bundle_binding(*binding, &t);
                self.state.result.locals.insert(*binding, t);
            }
            None => {
                self.state.values.poisoned.insert(*binding);
            }
        }
    }
}
