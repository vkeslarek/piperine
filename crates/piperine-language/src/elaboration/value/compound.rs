//! Compound values lowered to nodes the IR already has (design "From a source form to IR nodes
//! the contract already has").
//!
//! - An enum is an IR enum of the type arena (`types.rs`): a unit variant is `VariantOf`, the
//!   constant evaluator names a unit variant by its position `k` in declaration order, and a
//!   `match` arm over it tests `IsVariant`.
//! - A `match` is an `if` chain over its scrutinee, read once: bound to a local unless it already
//!   is a local, a param or a literal. In code that has no local (a drive) the scrutinee is read
//!   again at each test: an expression of the IR has no effect, so the value is the same. Each
//!   arm's pattern is a comparison with the scrutinee, an or-pattern the disjunction of its
//!   alternatives (`||`); the last arm of the exhaustive `match` is the final `else`, and so is an
//!   arm that matches everything.
//! - `Option<T>` is the enum of `std/option.msl`, an IR enum of the arena as every enum is: its methods run their bodies. An
//!   intrinsic whose result is a `T?` (`checked_add`, `first`, `then`, …) builds it with `VariantOf`, and `unwrap` reads the
//!   payload of `Some` or faults.
//! - `let (a, b) = (x, y);` is one local per component.

use crate::elaboration::analog::AnalogLowering;
use super::ValueLowering;
use piperine_ir::{BinaryOp, BuildFunctionSpec, Expression, ExpressionId as LoweredExpr, FunctionId, Local, ValueMethod as IrMethod, IrOrigin, StatementId, UnaryOp, ValueType, Derives, ModelTypeKind, TypeData, TypeFieldsForm, TypeVariantData};

use super::patterns::PatternSubject;
use crate::elaboration::analog::selectors::{ArmCondition, ArmSelector};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::ValueForm;
use crate::pom::{BodyArm, DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, FileId, LanguageItem, LiteralKind, PatternId, BodyPatternKind, BodyWalk, PomResolution};
use crate::types::CalleeMethod;
use std::collections::BTreeSet;

/// What one `match` arm asks: its test, guard included, and the names it binds.
struct ArmTest {
    test: Option<LoweredExpr>,
    names: Vec<(u32, LoweredExpr)>,
}

/// The tag of an enum: its width and its variants in declaration order.
pub(in crate::elaboration) struct EnumLayout {
    variants: Vec<DeclarationId>,
}

impl EnumLayout {
    /// Collects the enum's variants in declaration order for assigning their IR tags.
    pub(in crate::elaboration) fn of(design: &Design, decl: DeclarationId) -> EnumLayout {
        let variants = design.declaration_data(decl).children.iter().copied().filter(|v| matches!(design.declaration_data(*v).kind, DeclarationKind::Variant(_))).collect();
        EnumLayout { variants }
    }

    /// The position of `variant` among the enum's variants: the name the constant evaluator and the
    /// IR's `VariantOf` give it (its discriminant is `Types::enum_tag`).
    pub(super) fn tag_of(&self, variant: DeclarationId) -> Option<i128> {
        self.variants.iter().position(|v| *v == variant).map(|k| k as i128)
    }

    /// The tag of the variant the language item `item` names (`Some` or `None` of `std::option`), through its enum.
    pub(in crate::elaboration) fn item_tag(design: &Design, item: LanguageItem) -> Option<u32> {
        EnumLayout::variant_tag(design, design.language_items().declaration(item)?).map(|tag| tag as u32)
    }

    /// The tag of a variant declaration, through its enum.
    pub(in crate::elaboration) fn variant_tag(design: &Design, variant: DeclarationId) -> Option<i128> {
        let parent = design.declaration_data(variant).parent?;
        EnumLayout::of(design, parent).tag_of(variant)
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The tests that select the arm `arm` of a `match` on `scrutinee` (`None` for
    /// the last arm, which has no test) after the arms `earlier` did not: one
    /// `bool` per test, read in `scope`, a scope with no local, so the scrutinee is read again at
    /// each test (`selectors.rs`, a guarded site's `enabled`). `None` after a diagnostic.
    pub(in crate::elaboration) fn standalone_arm_tests(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, earlier: &[ArmSelector], arm: Option<ArmSelector>) -> Option<Vec<LoweredExpr>> {
        let subject = PatternSubject::Reread(scrutinee);
        let mut tests = Vec::new();
        for before in earlier {
            if let Some(test) = self.arm_test(scope, &subject, *before)? {
                let ty = ValueType::Bool;
                tests.push(self.elaboration.emit(Expression::Unary { operator: UnaryOp::Not, expression: test }, ty, self.expression_origin(scrutinee)));
            }
        }
        if let Some(arm) = arm
            && let Some(test) = self.arm_test(scope, &subject, arm)?
        {
            tests.push(test);
        }
        Some(tests)
    }

    /// Whether `expr` reads a local, a param or a literal: reading it again costs nothing and
    /// gives the same value.
    pub(super) fn simple_read(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.simple_read(*inner),
            BodyExpressionKind::Literal(lit) => matches!(lit.kind, LiteralKind::Integer(_) | LiteralKind::Float { .. } | LiteralKind::Bool(_)),
            BodyExpressionKind::Path(path) => matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(d)) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Param(_) | DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) | DeclarationKind::Const(_) | DeclarationKind::Variant(_))),
            _ => false,
        }
    }

    /// `match scrutinee { arms }`, whose value has the base type `base`.
    pub(super) fn lower_match(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, arms: &[BodyArm], base: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let (subject, binding) = self.subject_of(scope, scrutinee)?;
        let chain = self.arms_chain(scope, scrutinee, &subject, arms, &base, &origin)?;
        if binding.is_empty() {
            return Some(chain);
        }
        let ty = self.type_of(chain);
        Some(self.emit(Expression::Block { statements: binding, value: Some(chain) }, ty, origin))
    }

    /// The test of an arm, guard included, and the names its pattern binds; `None` after a
    /// diagnostic. The guard reads the names, bound in a block of its own after the pattern's test held (`&&` decides left to
    /// right): a name bound from the payload of a variant is read only where the value is that variant.
    fn test_arm(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, arm: &BodyArm) -> Option<ArmTest> {
        let matched = self.test_pattern(scope, subject, arm.pattern)?;
        let names = self.bind_names(scope, &matched.bindings)?;
        let test = match arm.guard {
            None => matched.test,
            Some(guard) => {
                let origin = self.expression_origin(guard);
                let read = self.names_read_in(&matched.bindings, &names, guard);
                let lets = self.binding_lets(scope, &read, self.state.design.pattern_node(arm.pattern).span);
                let held = self.lower_expression(scope, guard)?;
                let held = if lets.is_empty() {
                    held
                } else {
                    let block = self.emit(Expression::Block { statements: lets.clone(), value: Some(held) }, ValueType::Bool, origin.clone());
                    self.note_block(block, &lets, Some(held));
                    block
                };
                Some(match matched.test {
                    Some(test) => self.both(test, held, origin),
                    None => held,
                })
            }
        };
        let names = self.names_read_in(&matched.bindings, &names, arm.body);
        Some(ArmTest { test, names })
    }

    /// Of `names`, the locals `bind_names` made for `bindings` in their order, those `expression` reads: a guard and an
    /// arm's body each bind what they read, so neither holds a `let` of a name it ignores.
    fn names_read_in(&self, bindings: &[(DeclarationId, LoweredExpr)], names: &[(u32, LoweredExpr)], expression: BodyExpressionId) -> Vec<(u32, LoweredExpr)> {
        let mut below = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut below);
        let design = self.state.design;
        let read: BTreeSet<DeclarationId> = below
            .into_iter()
            .filter_map(|at| match &design.expression_node(at).kind {
                BodyExpressionKind::Path(path) => Some(&design.path_node(*path).segments),
                _ => None,
            })
            .flatten()
            .filter_map(|segment| match segment.resolution {
                PomResolution::Declaration(declaration) => Some(declaration),
                _ => None,
            })
            .collect();
        bindings.iter().zip(names).filter(|((declaration, _), _)| read.contains(declaration)).map(|(_, name)| *name).collect()
    }

    /// The body of an arm under the `let`s of the names its pattern binds that it reads.
    fn arm_body(&mut self, scope: &mut ElaboratorScope, names: &[(u32, LoweredExpr)], body: BodyExpressionId) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(body).span;
        let lets = self.binding_lets(scope, names, span);
        let lowered = self.lower_expression(scope, body)?;
        if lets.is_empty() {
            return Some(lowered);
        }
        let (ty, origin) = (self.type_of(lowered), self.expression_origin(body));
        let block = self.emit(Expression::Block { statements: lets.clone(), value: Some(lowered) }, ty, origin);
        self.note_block(block, &lets, Some(lowered));
        Some(block)
    }

    /// The `if` chain of `arms` over `subject`, from the last arm back: the last arm, or the
    /// first that matches everything, is the final value. Every arm reads the scrutinee again in the
    /// environment where it was read (`read`), before an assignment in an arm changed a `let` it reads.
    fn arms_chain(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, subject: &PatternSubject, arms: &[BodyArm], base: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut tests = Vec::new();
        let mut bodies = Vec::new();
        let mut ok = true;
        // The body of arm `k` runs when no test before it held and its own does: the conditions
        // of the `if` chain this lowers to (§11, `Body::contributions`).
        let (enclosing, read) = (scope.analog.conditions.len(), std::rc::Rc::new(scope.current_environment()));
        for (k, arm) in arms.iter().enumerate() {
            let last = k + 1 == arms.len();
            let Some(tested) = self.test_arm(scope, subject, arm) else {
                ok = false;
                continue;
            };
            if last && arm.guard.is_some() {
                let span = self.state.design.expression_node(arm.body).span;
                self.refuse(scope.values.file, span, ValueForm::MatchWhoseLastArmHasGuard);
                ok = false;
                continue;
            }
            let test = if last { None } else { tested.test };
            let everything = !last && test.is_none();
            let own = AnalogLowering::enter_arm(scope, test, true);
            let condition = ArmCondition::MatchArm { scrutinee, earlier: arms[..k].iter().map(ArmSelector::of).collect(), arm: (!last).then(|| ArmSelector::of(arm)), environment: read.clone() };
            scope.analog.guards.push(condition);
            // the names an arm's pattern binds are bound at the head of its body (a guard binds them for itself, `test_arm`)
            let body = self.arm_body(scope, &tested.names, arm.body);
            match body {
                Some(body) => bodies.push(self.fit_to(body, base)),
                None => ok = false,
            }
            scope.analog.guards.pop();
            AnalogLowering::leave_arm(scope, own);
            AnalogLowering::enter_arm(scope, test, false);
            tests.push(test);
            if everything {
                break;
            }
        }
        scope.analog.conditions.truncate(enclosing);
        if !ok {
            return None;
        }
        let mut value = bodies.pop()?;
        tests.pop();
        while let (Some(body), Some(test)) = (bodies.pop(), tests.pop()) {
            let test = test?;
            let ty = base.clone();
            value = self.emit(Expression::If { condition: test, then: body, otherwise: value }, ty, origin.clone());
        }
        Some(value)
    }

    /// The test of the arm `arm` for `selectors.rs`, its guard included and reading the names its pattern binds: `Some(None)`
    /// for an arm every value takes, `None` after a diagnostic.
    fn arm_test(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, arm: ArmSelector) -> Option<Option<LoweredExpr>> {
        let matched = self.test_pattern(scope, subject, arm.pattern)?;
        let Some(guard) = arm.guard else { return Some(matched.test) };
        self.bind_names(scope, &matched.bindings)?;
        let origin = self.expression_origin(guard);
        let held = self.lower_expression(scope, guard)?;
        Some(Some(match matched.test {
            Some(test) => self.both(test, held, origin),
            None => held,
        }))
    }

    // ---- the zero, lifts and omitted arguments ---------------------------------------------

    /// The known zero of `ty`: the payload of `None`.
    pub(in crate::elaboration) fn zero(&mut self, ty: &ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let kind = match ty {
            ValueType::F64 => Expression::Real(piperine_ir::IrReal::new(0.0)),
            ValueType::Bool => Expression::Bool(false),
            ValueType::Unit => Expression::Unit,
            // `+0.0` of every other float format: its bits are all zero
            ValueType::F32 | ValueType::F16 | ValueType::F128 => Expression::FloatBits(0),
            ValueType::UnsignedInteger(_) | ValueType::Integer(_) => Expression::Integer(0),
            // the empty text is the first of the design's table
            ValueType::Text => Expression::Integer(0),
            // the zero of an aggregate is the aggregate of zeros; that of an enum is its first variant
            ValueType::Tuple(parts) => Expression::Tuple(parts.iter().map(|part| self.zero(part, origin.clone())).collect::<Option<_>>()?),
            ValueType::Array(element, count) => Expression::ArrayRepeat { element: self.zero(element, origin.clone())?, count: *count },
            ValueType::Struct(id) => {
                let parts = self.state.values.type_arena.field_types(*id).to_vec();
                Expression::StructOf { value_type: *id, fields: parts.iter().map(|part| self.zero(part, origin.clone())).collect::<Option<_>>()? }
            }
            ValueType::Enum(id) => {
                let parts = self.state.values.type_arena.variant_field_types(*id, 0).to_vec();
                Expression::VariantOf { value_type: *id, variant: 0, fields: parts.iter().map(|part| self.zero(part, origin.clone())).collect::<Option<_>>()? }
            }
            // a function pointer no path assigned is never called (`E0183`): it holds a function of its type that stops by name
            ValueType::Fn(params, result) => Expression::FunctionRef(self.unassigned_function(params, result, &origin)?),
            _ => return None,
        };
        Some(self.emit(kind, ty.clone(), origin))
    }

    /// The function a deferred `let` of a function type holds before its assignment. No program calls it, a call before
    /// assignment being `E0183`; one that did would stop the run by name, never a silent value.
    fn unassigned_function(&mut self, params: &[ValueType], result: &ValueType, origin: &IrOrigin) -> Option<FunctionId> {
        // the body is the `unwrap` of a variant that is not the one it asks: a fault of the run, of the result's type
        let spelling = format!("UnassignedResult{}", self.state.values.type_arena.entry_count());
        let variant = |name: &str, discriminant, form, fields| TypeVariantData { name: name.to_string(), discriminant, form, fields };
        let kind = ModelTypeKind::Enum {
            tag_levels: 1,
            variants: vec![variant("Held", 0, TypeFieldsForm::Tuple, vec![("0".to_string(), result.clone())]), variant("Unassigned", 1, TypeFieldsForm::Unit, Vec::new())],
        };
        let outcome = self.add_type_entry(TypeData { name: spelling.clone(), path: spelling, origin: origin.clone(), kind, derives: Derives::default(), instance: None, repr: Default::default() });
        let absent = self.emit(Expression::VariantOf { value_type: outcome, variant: 1, fields: Vec::new() }, ValueType::Enum(outcome), origin.clone());
        let message = "a function pointer was called before any assignment".to_string();
        let body = self.emit(Expression::Unwrap { expression: absent, variant: 0, field: 0, message }, result.clone(), origin.clone());
        let id = self.state.functions.variants.reserve_synthetic(result.clone());
        let locals: Vec<Local> = params.iter().enumerate().map(|(at, ty)| Local { name: format!("unused{at}"), value_type: ty.clone(), mutable: false }).collect();
        let name = format!("unassigned$fn{}", id.index());
        self.state.functions.variants.fill_synthetic(id, BuildFunctionSpec { name, origin: origin.clone(), params: locals.clone(), return_type: result.clone(), locals, body });
        Some(id)
    }

    /// The argument `expr`, lowered as `written`, passed through the `lift` function the checker chose for it (§3.2.3), for the
    /// arguments of that function's `impl`. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_lift(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, lift: &crate::types::Instantiation, written: LoweredExpr) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let origin = self.expression_origin(expr);
        let arguments = lift.arguments.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?;
        let (function, ret) = self.functions().request_instance(lift.item, arguments)?;
        Some(self.emit(Expression::Call { function, arguments: vec![written] }, ret, origin))
    }

    /// The value of the slot `slot` that the call `call` leaves out (§3.2.2): a call of the `omitted` function of the
    /// parameter type's `Omittable` impl, the checker recorded, for the arguments of that `impl`. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_omitted(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, slot: usize) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(call).span;
        let Some(omission) = self.state.types.omitted(call, slot).cloned() else {
            self.elaboration.refuse(scope.values.file, span, ValueForm::CallWhoseArgumentsTypeCheckerDidNot);
            return None;
        };
        let origin = self.expression_origin(call);
        let arguments = omission.arguments.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?;
        let (function, ret) = self.functions().request_instance(omission.item, arguments)?;
        Some(self.emit(Expression::Call { function, arguments: Vec::new() }, ret, origin))
    }

    // ---- intrinsics whose result is a `T?` ----------------------------------------------------

    /// The tag of the variant of `std::option` the language item `item` names (`Some` or `None`), its position in the enum
    /// as every variant's is. `None` when the prelude has no such variant.
    fn option_variant(&self, item: LanguageItem) -> Option<u32> {
        EnumLayout::item_tag(self.state.design, item)
    }

    /// The tag of `Some`, the variant of a `T?` that holds a value.
    pub(in crate::elaboration) fn present_variant(&self) -> Option<u32> {
        self.option_variant(LanguageItem::OptionSome)
    }

    /// `Some(value)` of the enum `ty`, a `T?`, or `None` of it when `value` is `None`. `None` after a diagnostic.
    pub(in crate::elaboration) fn option_value(&mut self, ty: &ValueType, value: Option<LoweredExpr>, origin: IrOrigin) -> Option<LoweredExpr> {
        let ValueType::Enum(id) = ty else {
            self.internal_error("an intrinsic whose result is a `T?` was given no enum type");
            return None;
        };
        let item = if value.is_some() { LanguageItem::OptionSome } else { LanguageItem::OptionNone };
        let variant = self.option_variant(item)?;
        Some(self.emit(Expression::VariantOf { value_type: *id, variant, fields: value.into_iter().collect() }, ty.clone(), origin))
    }

    /// `if present { Some(value) } else { None }` of the enum `ty`: `value` is read only when `present` holds.
    pub(in crate::elaboration) fn option_when(&mut self, ty: &ValueType, present: LoweredExpr, value: LoweredExpr, origin: IrOrigin) -> Option<LoweredExpr> {
        let some = self.option_value(ty, Some(value), origin.clone())?;
        let none = self.option_value(ty, None, origin.clone())?;
        Some(self.emit(Expression::If { condition: present, then: some, otherwise: none }, ty.clone(), origin))
    }

    /// The payload type of the enum `ty`, a `T?`: the one field of its `Some`.
    pub(in crate::elaboration) fn option_payload(&self, ty: &ValueType) -> Option<ValueType> {
        let ValueType::Enum(id) = ty else { return None };
        let some = self.option_variant(LanguageItem::OptionSome)?;
        self.state.values.type_arena.variant_field_types(*id, some).first().cloned()
    }

    /// A call of an intrinsic row whose result is the `T?` `ty` (H.1, H.3, H.5): `checked_*`, `then`, `then_some`, `first`,
    /// `last`, `get`. `None` after a diagnostic.
    pub(super) fn lower_option_row(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        match (method, args) {
            (CalleeMethod::CheckedAdd | CalleeMethod::CheckedSub | CalleeMethod::CheckedMul, [other]) => self.lower_checked_option(scope, method, recv, *other, ty, origin),
            // `c.then_some(v)`: `v` is evaluated as Rust evaluates an argument, before the test
            (CalleeMethod::ThenSome, [value]) => {
                let (present, value) = (self.lower_expression(scope, recv)?, self.lower_expression(scope, *value)?);
                self.option_when(&ty, present, value, origin)
            }
            // `c.then(f)`: `f` runs only when `c` holds
            (CalleeMethod::Then, [function]) => {
                let present = self.lower_expression(scope, recv)?;
                let value = self.lower_row_function_without_parameters(scope, *function, origin.clone())?;
                self.option_when(&ty, present, value, origin)
            }
            (CalleeMethod::ArrayFirst | CalleeMethod::ArrayLast | CalleeMethod::ArrayGet, _) => self.lower_array_option(scope, method, recv, args, ty, origin),
            _ => {
                let span = self.state.design.expression_node(expr).span;
                self.internal_error(&format!("the row {method:?} at {span:?} reached the lowering of a row whose result is a `T?`"));
                None
            }
        }
    }

    /// `a.checked_add(b)`: `None` when the wrapping operation overflowed (H.1), else `Some` of the wrapping result.
    fn lower_checked_option(&mut self, scope: &mut ElaboratorScope, method: CalleeMethod, recv: BodyExpressionId, other: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let (overflows, op) = match method {
            CalleeMethod::CheckedAdd => (IrMethod::AddOverflows, BinaryOp::Add),
            CalleeMethod::CheckedSub => (IrMethod::SubOverflows, BinaryOp::Sub),
            _ => (IrMethod::MulOverflows, BinaryOp::Mul),
        };
        let payload = self.option_payload(&ty)?;
        let (a, b) = (self.lower_expression(scope, recv)?, self.lower_expression(scope, other)?);
        let overflowed = self.emit(Expression::Method { method: overflows, receiver: a, arguments: vec![b] }, ValueType::Bool, origin.clone());
        let present = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: overflowed }, ValueType::Bool, origin.clone());
        let (a, b) = (self.lower_expression(scope, recv)?, self.lower_expression(scope, other)?);
        let value = self.emit(Expression::Binary { operator: op, left: a, right: b }, payload, origin.clone());
        self.option_when(&ty, present, value, origin)
    }

    /// `o.unwrap()` and `o.expect(msg)` (H.4 rule 2): the payload of `Some`, a run fault naming the message on `None`.
    pub(super) fn lower_unwrap(&mut self, scope: &mut ElaboratorScope, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let message = match (method, args) {
            (CalleeMethod::Expect, [message]) => match self.digital().text_of(scope, *message) {
                Some(text) => text,
                // a `str` the run chooses is a value like any other: the fault reads the one the run holds
                None => return self.lower_expect_of_a_run_time_text(scope, recv, *message, ty, origin),
            },
            _ => "called `Option::unwrap()` on a `None` value".to_string(),
        };
        let variant = self.option_variant(LanguageItem::OptionSome)?;
        let option = self.lower_expression(scope, recv)?;
        Some(self.emit(Expression::Unwrap { expression: option, variant, field: 0, message }, ty, origin))
    }

    /// `o.expect(msg)` with a `msg` chosen at run time: the receiver and the message are each evaluated once, as arguments
    /// of the method are, then the payload of `Some` or the panic of `msg`.
    fn lower_expect_of_a_run_time_text(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, message: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let variant = self.option_variant(LanguageItem::OptionSome)?;
        let option = self.lower_expression(scope, recv)?;
        let text = self.lower_expression(scope, message)?;
        let mut statements = Vec::new();
        let held = self.digital().store_local(scope, &mut statements, "expect.self".to_string(), option);
        let why = self.digital().store_local(scope, &mut statements, "expect.msg".to_string(), text);
        let option_type = self.type_of(option);
        let tested = self.emit(Expression::Local(held), option_type.clone(), origin.clone());
        let is_some = self.emit(Expression::IsVariant { expression: tested, variant }, ValueType::Bool, origin.clone());
        let read = self.emit(Expression::Local(held), option_type, origin.clone());
        let payload = self.emit(Expression::Unwrap { expression: read, variant, field: 0, message: String::new() }, ty.clone(), origin.clone());
        let why = self.emit(Expression::Local(why), ValueType::Text, origin.clone());
        let fault = self.emit_panic(why, &ty, origin.clone());
        let chosen = self.emit(Expression::If { condition: is_some, then: payload, otherwise: fault }, ty.clone(), origin.clone());
        Some(self.emit(Expression::Block { statements, value: Some(chosen) }, ty, origin))
    }

    /// Whether `expr` is a call of `Some`, the variant of `std/option.msl`.
    pub(in crate::elaboration) fn is_some_call(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Call { callee, .. } => matches!(&self.state.design.expression_node(*callee).kind, BodyExpressionKind::Path(path) if self.state.design.path_node(*path).segments.last().is_some_and(|segment| self.state.design.language_items().names(segment.resolution, LanguageItem::OptionSome))),
            _ => false,
        }
    }

    /// What the argument `function` of `then` or `unwrap_or_else` gives: the body of a closure literal, or the call of a
    /// function value, with no argument. Lowered one level inside the analog nesting, as a row's closure is.
    fn lower_row_function_without_parameters(&mut self, scope: &mut ElaboratorScope, function: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        // `then` takes an `FnOnce() -> T` (H.4): a closure literal has no parameter, and its body is the value
        let body = match self.state.design.expression_node(function).kind {
            BodyExpressionKind::Closure { body, .. } => Some(body),
            _ => None,
        };
        scope.analog.nesting += 1;
        let lowered = match body {
            Some(body) => self.lower_expression(scope, body),
            None => self.call_function_value(scope, function, &[], origin),
        };
        scope.analog.nesting -= 1;
        lowered
    }

    /// Whether `let (p, q) = init;` binds a name to each component of a tuple expression.
    pub(super) fn is_component_let(&self, pats: &[PatternId], init: BodyExpressionId) -> bool {
        matches!(&self.state.design.expression_node(self.peel_parentheses(init)).kind, BodyExpressionKind::Tuple(items) if items.len() == pats.len())
            && pats.iter().all(|p| matches!(self.state.design.pattern_node(*p).kind, BodyPatternKind::Identifier { sub: None, .. }))
    }

    /// `let (a, b) = (x, y);` in the argument of an event: each name stands for the source expression of its component, as
    /// the name of a plain `let` does there, and no local is bound.
    pub(super) fn inline_tuple_let(&mut self, scope: &mut ElaboratorScope, pats: &[PatternId], init: BodyExpressionId) -> bool {
        let BodyExpressionKind::Tuple(items) = self.state.design.expression_node(self.peel_parentheses(init)).kind.clone() else { return false };
        for (pat, item) in pats.iter().zip(items) {
            if let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(*pat).kind {
                self.bind_source(scope, binding, item);
            }
        }
        true
    }

    /// `let (a, b) = (x, y);`: one local per component, in order.
    pub(super) fn lower_tuple_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<StatementId>, pats: &[PatternId], init: BodyExpressionId, file: FileId, span: crate::msl::Span) -> bool {
        let BodyExpressionKind::Tuple(items) = self.state.design.expression_node(self.peel_parentheses(init)).kind.clone() else {
            self.refuse(file, span, ValueForm::TupleLetWhoseValueIsNotTuple);
            return false;
        };
        if items.len() != pats.len() {
            self.refuse(file, span, ValueForm::TupleLetOfAnotherNumberOfComponents);
            return false;
        }
        let mut ok = true;
        for (pat, item) in pats.iter().zip(items) {
            match self.state.design.pattern_node(*pat).kind.clone() {
                BodyPatternKind::Identifier { binding, sub: None, .. } => {
                    let local = self.bind_local(scope, binding);
                    self.bind_source(scope, binding, item);
                    let init = self.lower_expression(scope, item);
                    match (local, init) {
                        (Some(local), Some(init)) => {
                            scope.values.locals[local as usize].value_type = self.type_of(init);
                            self.bind_let(scope, out, local, init, span);
                        }
                        _ => ok = false,
                    }
                }
                _ => {
                    let at = self.state.design.pattern_node(*pat).span;
                    self.refuse(file, at, ValueForm::TupleLetComponentThatIsNotName);
                    ok = false;
                }
            }
        }
        ok
    }

}
