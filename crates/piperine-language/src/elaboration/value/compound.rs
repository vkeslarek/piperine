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
//! - An `Option<T>` is never an IR type: its value is a pair, a `bool` flag `is` and a payload
//!   `val` of `T` (`None` is `(false, zero)`, `Some(e)` is `(true, e)`). A `let` binds the pair to two locals, `o.is` and
//!   `o.val`; any other position writes the two expressions where they are read.
//!   `is_some`, `is_none`, `unwrap_or`, `if let` and `match` read the pair; `unwrap_or` of a
//!   literal `None` or `Some` is its value.
//! - `let (a, b) = (x, y);` is one local per component.

use crate::elaboration::analog::AnalogLowering;
use super::ValueLowering;
use piperine_ir::{BinaryOp, BuildFunctionSpec, Expression, ExpressionId as LoweredExpr, FunctionId, LevelPart, Local, ValueMethod as IrMethod, IrOrigin, Statement, StatementId, UnaryOp, ValueType};

use crate::elaboration::digital::elements::ElementLookup;
use super::patterns::PatternSubject;
use crate::elaboration::analog::selectors::ArmCondition;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::{PatternForm, ValueForm};
use crate::pom::{BodyArm, DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, FileId, LanguageItem, LiteralKind, PatternId, BodyPatternKind, PomResolution};
use crate::types::{CalleeMethod, CheckedType};

/// What one `match` arm asks: its test, guard included, and the names it binds.
struct ArmTest {
    test: Option<LoweredExpr>,
    names: Vec<(u32, LoweredExpr)>,
}

/// An `Option` value as the IR holds it: its flag and its payload. `literal` is the flag when
/// the source wrote `None` or `Some(..)`.
pub(in crate::elaboration) struct Pair {
    pub(in crate::elaboration) is: LoweredExpr,
    pub(in crate::elaboration) value: LoweredExpr,
    pub(in crate::elaboration) literal: Option<bool>,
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

    /// The tag of a variant declaration, through its enum.
    pub(in crate::elaboration) fn variant_tag(design: &Design, variant: DeclarationId) -> Option<i128> {
        let parent = design.declaration_data(variant).parent?;
        EnumLayout::of(design, parent).tag_of(variant)
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The tests that select the arm of a `match` on `scrutinee` whose pattern is `pat` (`None` for
    /// the last arm, which has no test) after the arms with the patterns `earlier` did not: one
    /// `bool` per test, read in `scope`, a scope with no local, so the scrutinee is read again at
    /// each test (`selectors.rs`, a guarded site's `enabled`). `None` after a diagnostic.
    pub(in crate::elaboration) fn standalone_arm_tests(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, earlier: &[PatternId], pat: Option<PatternId>) -> Option<Vec<LoweredExpr>> {
        let subject = if self.typed(scrutinee).is_some_and(|ty| ty.is_optional(self.state.design)) { PatternSubject::RereadPair(scrutinee) } else { PatternSubject::Reread(scrutinee) };
        let mut tests = Vec::new();
        for before in earlier {
            if let Some(test) = self.pattern_test(scope, &subject, *before) {
                let ty = ValueType::Bool;
                tests.push(self.elaboration.emit(Expression::Unary { operator: UnaryOp::Not, expression: test }, ty, self.expression_origin(scrutinee)));
            }
        }
        if let Some(pat) = pat
            && let Some(test) = self.pattern_test(scope, &subject, pat)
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

    /// `match scrutinee { arms }`, whose value has the base type `base`. `half` is `Some` for a
    /// `match` of `Option` values: the chain of that half of each arm's pair (`lower_option_match`).
    pub(super) fn lower_match(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, arms: &[BodyArm], base: ValueType, half: Option<LevelPart>, origin: IrOrigin) -> Option<LoweredExpr> {
        let (subject, binding) = self.subject_of(scope, scrutinee, false)?;
        let mut binding = binding;
        let chain = self.arms_chain(scope, scrutinee, &subject, arms, &base, half, &origin, &mut binding)?;
        if binding.is_empty() {
            return Some(chain);
        }
        let ty = self.type_of(chain);
        Some(self.emit(Expression::Block { statements: binding, value: Some(chain) }, ty, origin))
    }

    /// The test of an arm, guard included, and the names its pattern binds; `None` after a
    /// diagnostic. The guard reads the names, which the `match` binds before its first test.
    fn test_arm(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, arm: &BodyArm) -> Option<ArmTest> {
        let matched = self.test_pattern(scope, subject, arm.pattern)?;
        let names = self.bind_names(scope, &matched.bindings)?;
        let test = match arm.guard {
            None => matched.test,
            Some(guard) => {
                let origin = self.expression_origin(guard);
                let held = self.lower_expression(scope, guard)?;
                Some(match matched.test {
                    Some(test) => self.both(test, held, origin),
                    None => held,
                })
            }
        };
        Some(ArmTest { test, names })
    }

    /// The value of an arm body: the body itself, or, for a `match` of `Option` values, the
    /// `half` of its pair.
    pub(super) fn lower_arm_value(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId, half: Option<LevelPart>) -> Option<LoweredExpr> {
        let Some(half) = half else { return self.lower_expression(scope, body) };
        let pair = self.lower_option(scope, body)?;
        Some(match half {
            LevelPart::Is => pair.is,
            LevelPart::Value => pair.value,
        })
    }

    /// The body of an arm under the `let`s of the names its pattern binds.
    fn arm_body(&mut self, scope: &mut ElaboratorScope, names: &[(u32, LoweredExpr)], body: BodyExpressionId, half: Option<LevelPart>) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(body).span;
        let lets = self.binding_lets(scope, names, span);
        let lowered = self.lower_arm_value(scope, body, half)?;
        if lets.is_empty() {
            return Some(lowered);
        }
        let (ty, origin) = (self.type_of(lowered), self.expression_origin(body));
        let block = self.emit(Expression::Block { statements: lets.clone(), value: Some(lowered) }, ty, origin);
        self.note_block(block, &lets, Some(lowered));
        Some(block)
    }

    /// The `if` chain of `arms` over `subject`, from the last arm back: the last arm, or the
    /// first that matches everything, is the final value. The names a guarded arm's pattern binds
    /// are `let`s pushed to `prelude`, before any test: each is a read of the subject. Every arm reads the scrutinee again in the
    /// environment where it was read (`read`), before an assignment in an arm changed a `let` it reads.
    fn arms_chain(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, subject: &PatternSubject, arms: &[BodyArm], base: &ValueType, half: Option<LevelPart>, origin: &IrOrigin, prelude: &mut Vec<StatementId>) -> Option<LoweredExpr> {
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
            let condition = match arm.guard {
                Some(_) => ArmCondition::Guarded,
                None => ArmCondition::MatchArm { scrutinee, earlier: arms[..k].iter().map(|a| a.pattern).collect(), pattern: (!last).then_some(arm.pattern), environment: read.clone() },
            };
            scope.analog.guards.push(condition);
            // The names of a guarded arm are bound before the first test, so its guard reads them;
            // those of any other arm are bound at the head of its body.
            let body = if arm.guard.is_some() {
                prelude.extend(self.binding_lets(scope, &tested.names, self.state.design.pattern_node(arm.pattern).span));
                self.lower_arm_value(scope, arm.body, half)
            } else {
                self.arm_body(scope, &tested.names, arm.body, half)
            };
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

    /// The test patterns make of a `match` scrutinee, for `selectors.rs`: `None` for a pattern that
    /// matches everything or after a diagnostic.
    fn pattern_test(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, pat: PatternId) -> Option<LoweredExpr> {
        self.test_pattern(scope, subject, pat).and_then(|matched| matched.test)
    }

    // ---- Option and tuples ----------------------------------------------------------------

    /// The type of the payload of the `Option` expression `expr`.
    fn payload_type(&self, expr: BodyExpressionId) -> Option<ValueType> {
        match self.typed(expr) {
            // a payload that is itself an `Option` is held packed, as one value (`Option<Option<u7>>` of a `cast`)
            Some(ty) if ty.is_optional(self.state.design) => self.stored_type(ty.optional_payload(self.state.design)?),
            // An argument read as `Some` of itself (§3.2.3) keeps its own type.
            Some(other) if self.state.types.implicit_some(expr) => self.value_type(&other),
            _ => None,
        }
    }

    /// The known zero of `ty`: the payload of `None`.
    pub(in crate::elaboration) fn zero(&mut self, ty: &ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let kind = match ty {
            ValueType::F64 => Expression::Real(piperine_ir::IrReal::new(0.0)),
            ValueType::Bool => Expression::Bool(false),
            ValueType::Unit => Expression::Unit,
            // `+0.0` of every other float format: its bits are all zero
            ValueType::F32 | ValueType::F16 | ValueType::F128 => Expression::FloatBits(0),
            ValueType::UnsignedInteger(_) | ValueType::Integer(_) => Expression::Integer(0),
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
            ValueType::Option(inner) => {
                let is = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
                Expression::OptionPack { is, value: self.zero(inner, origin.clone())? }
            }
            // a function pointer no path assigned is never called (`E0183`): it holds a function of its type that stops by name
            ValueType::Fn(params, result) => Expression::FunctionRef(self.unassigned_function(params, result, &origin)?),
            _ => return None,
        };
        Some(self.emit(kind, ty.clone(), origin))
    }

    /// The function a deferred `let` of a function type holds before its assignment. No program calls it, a call before
    /// assignment being `E0183`; one that did would stop the run by name, never a silent value. `None` when the result
    /// has no zero.
    fn unassigned_function(&mut self, params: &[ValueType], result: &ValueType, origin: &IrOrigin) -> Option<FunctionId> {
        let zero = self.zero(result, origin.clone())?;
        let never = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        let message = Some("a function pointer was called before any assignment".to_string());
        let body = self.emit(Expression::Unwrap { is: never, value: zero, message }, result.clone(), origin.clone());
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
        let (function, ret) = self.functions().request_instance(lift.item, arguments, crate::elaboration::functions::variants::Half::Whole)?;
        Some(self.emit(Expression::Call { function, arguments: vec![written] }, ret, origin))
    }

    /// The value of the slot `slot` that the call `call` leaves out (§3.2.2): a call of the `omitted` function of the
    /// parameter type's `Omittable` impl, the checker recorded, for the arguments of that `impl`. An `Option` parameter takes
    /// its two halves instead ([`Self::lower_option_slot`]), `None` being `(false, zero)`. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_omitted(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, slot: usize) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(call).span;
        let Some(omission) = self.state.types.omitted(call, slot).cloned() else {
            self.elaboration.broken_invariant(scope.values.file, span, "a parameter left out whose default the checker did not name");
            return None;
        };
        let origin = self.expression_origin(call);
        let arguments = omission.arguments.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?;
        let (function, ret) = self.functions().request_instance(omission.item, arguments, crate::elaboration::functions::variants::Half::Whole)?;
        Some(self.emit(Expression::Call { function, arguments: Vec::new() }, ret, origin))
    }

    /// The two arguments an `Option<T>` parameter takes in the IR, `is` then `val`: the pair of the
    /// bound argument, or `(false, zero)` for one left out (§3.2.4). `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_option_slot(&mut self, scope: &mut ElaboratorScope, slot: Option<BodyExpressionId>, payload: &CheckedType, at: BodyExpressionId) -> Option<[LoweredExpr; 2]> {
        if let Some(arg) = slot {
            let pair = self.lower_option(scope, arg)?;
            return Some([pair.is, pair.value]);
        }
        let origin = self.expression_origin(at);
        let Some(payload) = self.value_type(payload) else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(at).span, ValueForm::OptionParameterWhosePayloadHasNoValue);
            return None;
        };
        let is = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        let Some(val) = self.zero(&payload, origin) else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(at).span, ValueForm::OptionParameterWhosePayloadHasNoZero);
            return None;
        };
        Some([is, val])
    }

    /// The packed value of the `Option` param `decl` read in `scope`: the param itself in the
    /// body's own frame, the constant its placement bound in a hoisted module's (`hoist.rs`). `None`
    /// when `decl` is no param of the scope.
    fn option_param_read(&mut self, scope: &ElaboratorScope, decl: DeclarationId, payload: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        // a value input of an instance that keeps its own body is a param of it too (`hoist.rs`)
        if !matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_) | DeclarationKind::Port(_)) {
            return None;
        }
        let packed = ValueType::Option(Box::new(payload.clone()));
        match (scope.values.params.get(&decl), self.state.structure.frames.get(scope.values.frame).and_then(|frame| frame.params.get(&decl)).copied()) {
            (Some(index), _) if scope.values.frame == 0 => Some(self.emit(Expression::Param(*index), packed, origin.clone())),
            (_, Some(value)) => Some(self.constant_expression(value, packed, origin.clone())),
            _ => None,
        }
    }

    /// The pair of an `Option` `let` of the `analog` block read where code stands alone (a `ddx` value): its source, since
    /// it holds no local there and cannot be assigned (`lower_option_let`). `None` after a diagnostic.
    fn lower_option_source(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId) -> Option<Pair> {
        let source = scope.values.let_sources[&decl];
        let entered = scope.enter_environment_of(decl);
        let lowered = self.lower_option(scope, source);
        scope.restore_environment(entered);
        lowered
    }

    /// The pair an `Option` expression lowers to. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_option(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<Pair> {
        let node = self.state.design.expression_node(expr).clone();
        let origin = self.expression_origin(expr);
        let (file, span) = (scope.values.file, node.span);
        let refused = |this: &mut Self| {
            this.refuse(file, span, ValueForm::FormOfOptionValue);
            None
        };
        if self.state.types.implicit_some(expr) {
            let val = self.lower_expression(scope, expr)?;
            let is = self.emit(Expression::Bool(true), ValueType::Bool, origin);
            return Some(Pair { is, value: val, literal: Some(true) });
        }
        let Some(payload) = self.payload_type(expr) else {
            self.refuse(scope.values.file, node.span, ValueForm::OptionWhosePayloadHasNoValueIn);
            return None;
        };
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.lower_option(scope, *inner),
            // an `Option` to its own type is the value (§1.4.5): `As` has no other impl for an `Option`
            BodyExpressionKind::Cast { expression: operand, .. } if self.is_cast_to_its_own_type(expr, *operand) => self.lower_option(scope, *operand),
            // one element of an array of carriers that hold `Option`s: its two halves, each unpacked from the element read
            BodyExpressionKind::Index { .. } if let ElementLookup::Found(element) = self.digital().element_lookup(scope, expr) => {
                self.option_halves(&payload, &origin, |this| Some(this.digital().carrier_element_read(scope, element, origin.clone())))
            }
            // one element of an array of `Option`s: the two halves of the packed element, each unpacked from the read
            BodyExpressionKind::Index { expression: base, index } if matches!(self.typed(*base), Some(CheckedType::Array(..))) => {
                self.option_halves(&payload, &origin, |this| {
                    let whole = this.lower_expression(scope, *base)?;
                    let at = this.lower_expression(scope, *index)?;
                    Some(this.emit(Expression::Index { expression: whole, index: at }, ValueType::Option(Box::new(payload.clone())), origin.clone()))
                })
            }
            BodyExpressionKind::Path(path) => self.lower_option_path(scope, expr, *path, &payload, origin),
            // a placement of a module with an `Option` result: the pair of its result expression, read in the callee's frame (`hoist.rs`)
            BodyExpressionKind::Call { .. } if self.structure().result_callee(expr).is_some() => self.structure().lower_result_pair(scope, expr),
            // `simparam(name)`: the two halves of the session parameter's packed read (`session.rs`)
            BodyExpressionKind::Call { .. } if self.state.types.core_item(expr) == Some(crate::pom::LanguageItem::Simparam) => self.analog().lower_session_pair(scope, expr, origin),
            // a placement of `last_accepted`: whether a time point precedes and the value at the last accepted one (`last_accepted.rs`)
            BodyExpressionKind::Call { .. } if self.state.types.core_item(expr) == Some(crate::pom::LanguageItem::LastAccepted) => self.analog().lower_last_accepted_pair(scope, expr, origin),
            // `temperature()`: whether the run set it and the run's kelvin, the two environment reads (`session.rs`)
            BodyExpressionKind::Call { .. } if self.state.types.core_item(expr) == Some(crate::pom::LanguageItem::Temperature) => Some(self.analog().lower_temperature_pair(origin)),
            BodyExpressionKind::Call { arguments: args, .. } if self.typed(expr).is_some_and(|ty| ty.is_optional(self.state.design)) && self.is_some_call(expr) => {
                let [arg] = args.as_slice() else { return refused(self) };
                let val = self.lower_expression(scope, arg.value)?;
                let is = self.emit(Expression::Bool(true), ValueType::Bool, origin);
                Some(Pair { is, value: val, literal: Some(true) })
            }
            // `Option::<T>::default()`, or a default whose type is an `Option` in this instance: std's `impl Default for Option<T>`,
            // dispatched as every default is (H.8 rule 4), both halves for its instance (`returns.rs`)
            BodyExpressionKind::Call { .. } if let Some(own) = self.state.constants.default_read(expr).filter(|own| own.is_optional(self.state.design)) => {
                let Some((function, instance)) = self.written_default_instance(scope, expr, &own) else {
                    let name = own.name(self.state.design);
                    self.internal_error(&format!("the default of `{name}` has no `impl Default` to run (H.8 rule 4)"));
                    return None;
                };
                self.lower_option_halves(scope, expr, function, instance)
            }
            // `T::decode(levels)` of a `T: Repr` parameter: the value the levels give, per instance (`levels.rs`).
            BodyExpressionKind::Call { callee, arguments: args, .. } if self.state.types.callee(expr).is_none() && let Some(decoded) = self.lower_parameter_decode(scope, expr, *callee, args, &origin) => decoded,
            // `Type::decode(levels)` of a built-in or a derived type: the value the levels give (`levels.rs`).
            BodyExpressionKind::Call { arguments: args, .. } if let Some(decoded) = self.lower_engine_decode(scope, expr, args, &origin) => decoded,
            // A call of a function that returns an `Option`: the pair of its two halves (`returns.rs`).
            BodyExpressionKind::Call { .. } if let Some(function) = self.calls_option_function(expr) => self.lower_option_call(scope, expr, function),
            // A call of a function value that returns an `Option`: the two halves of the packed result it returns (`closures.rs`).
            BodyExpressionKind::Call { callee, arguments: args, .. } if self.is_function_valued(*callee) => {
                let args: Vec<BodyExpressionId> = args.iter().map(|a| a.value).collect();
                self.option_halves(&payload, &origin, |this| this.lower_expression_call(scope, *callee, &args, origin.clone()))
            }
            // A method call whose function returns an `Option` (`x.to_bits()`): the pair of its two halves for the instance of its `impl`.
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } if let Some(function) = self.calls_option_method(expr) => {
                let args: Vec<BodyExpressionId> = args.iter().map(|a| a.value).collect();
                self.lower_option_instance_method(scope, expr, function, *recv, &args)
            }
            // A field of `Option` type: the two halves of the packed value, each unpacked from the
            // field read where it stands.
            BodyExpressionKind::Field { expression: recv, name, .. } if matches!(self.typed(*recv), Some(CheckedType::Struct(_) | CheckedType::Tuple(_))) => {
                let index = self.field_index(&self.typed(*recv)?, &name.text)?;
                self.option_halves(&payload, &origin, |this| {
                    let base = this.lower_expression(scope, *recv)?;
                    Some(this.emit(Expression::Field { expression: base, index }, ValueType::Option(Box::new(payload.clone())), origin.clone()))
                })
            }
            // `a.first()`, `a.last()`, `a.get(i)` of an array (H.5).
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } if matches!(self.state.types.method(expr), Some(CalleeMethod::ArrayFirst | CalleeMethod::ArrayLast | CalleeMethod::ArrayGet)) => {
                let method = self.state.types.method(expr)?;
                let args: Vec<BodyExpressionId> = args.iter().map(|a| a.value).collect();
                self.lower_array_option(scope, method, *recv, &args, payload, origin)
            }
            // `a.checked_add(b)`: `None` when the wrapping operation overflowed (H.1)
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } if matches!(self.state.types.method(expr), Some(CalleeMethod::CheckedAdd | CalleeMethod::CheckedSub | CalleeMethod::CheckedMul)) => self.lower_checked_option(scope, expr, *recv, args, payload, origin),
            // `o.map(|x| e)`, `o.and_then(|x| p)`, `a.or(b)`, `c.then(|| v)`, `c.then_some(v)` (H.3, H.4).
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } if matches!(self.state.types.method(expr), Some(CalleeMethod::Map | CalleeMethod::AndThen | CalleeMethod::Or | CalleeMethod::Then | CalleeMethod::ThenSome)) => {
                let method = self.state.types.method(expr)?;
                // `o.or()` leaves its parameter out: it is `None` (§3.2.2), so the call is `o` itself
                if method == CalleeMethod::Or && args.is_empty() {
                    return self.lower_option(scope, *recv);
                }
                let [arg] = args.as_slice() else { return refused(self) };
                self.lower_option_row(scope, method, *recv, arg.value, payload, origin)
            }
            // `if c { a } else { b }` of `Option`s: the flag and the payload each an `if` on `c`.
            BodyExpressionKind::If { condition: cond, then, else_: Some(else_) } if !matches!(self.state.design.expression_node(*cond).kind, BodyExpressionKind::Let { .. }) => self.lower_option_if(scope, expr, *cond, then, *else_, payload, origin),
            // `match s { p => a, .. }` of `Option`s: the flag and the payload each a `match` chain
            // over `s`, an arm's body read as its pair.
            BodyExpressionKind::Match { scrutinee, arms } => {
                if let Some(selected) = self.analog().folded_selection(scope, *scrutinee, arms) {
                    return self.lower_option(scope, arms[selected].body);
                }
                scope.values.decisions += 1;
                let is = self.lower_match(scope, *scrutinee, arms, ValueType::Bool, Some(LevelPart::Is), origin.clone());
                let val = self.lower_match(scope, *scrutinee, arms, payload, Some(LevelPart::Value), origin);
                scope.values.decisions -= 1;
                Some(Pair { is: is?, value: val?, literal: None })
            }
            // `if let p = s { a } else { b }` of `Option`s: the same, a `match` of two arms.
            BodyExpressionKind::If { condition: cond, then, else_: Some(else_) } => {
                let (is, val) = (
                    self.lower_if_let(scope, *cond, then, Some(*else_), ValueType::Bool, Some(LevelPart::Is), origin.clone()),
                    self.lower_if_let(scope, *cond, then, Some(*else_), payload, Some(LevelPart::Value), origin),
                );
                Some(Pair { is: is?, value: val?, literal: None })
            }
            BodyExpressionKind::Block(block) => match block.statements.as_slice() {
                [stmt] => match self.state.design.statement_node(*stmt).kind.clone() {
                    crate::pom::BodyStatementKind::Expression { expression: value, semi: false } => self.lower_option(scope, value),
                    _ => refused(self),
                },
                _ => refused(self),
            },
            _ => refused(self),
        }
    }

    /// The pair of an `Option` read where it stands: its two halves, each unpacked from a fresh read of the packed value that
    /// `read_packed` lowers (the flag first, then the payload of type `payload`). `None` after a diagnostic.
    fn option_halves(&mut self, payload: &ValueType, origin: &IrOrigin, mut read_packed: impl FnMut(&mut Self) -> Option<LoweredExpr>) -> Option<Pair> {
        let mut half = |this: &mut Self, part: LevelPart, ty: ValueType| {
            let packed = read_packed(this)?;
            Some(this.emit(Expression::OptionPart { option: packed, part }, ty, origin.clone()))
        };
        let is = half(self, LevelPart::Is, ValueType::Bool)?;
        let val = half(self, LevelPart::Value, payload.clone())?;
        Some(Pair { is, value: val, literal: None })
    }

    /// The pair a name of `Option` type lowers to: `None`, an `Option` local or input, a param, a carrier, or the initializer
    /// of a `let` or a `const`.
    fn lower_option_path(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, path: crate::pom::PathId, payload: &ValueType, origin: IrOrigin) -> Option<Pair> {
        let span = self.state.design.expression_node(expr).span;
        let payload = payload.clone();
        match self.state.design.path_node(path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution) {
            resolution if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) => {
                let is = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
                let Some(val) = self.zero(&payload, origin) else { return self.refuse_option_form(scope.values.file, span) };
                Some(Pair { is, value: val, literal: Some(false) })
            }
            // an `Option` parameter or `let` of a `fn` expanded in a differentiated value: the pair it holds
            PomResolution::Declaration(decl) if let Some((is, val)) = scope.analog.option_values.get(&decl).copied() => Some(Pair { is, value: val, literal: None }),
            PomResolution::Declaration(decl) if (scope.digital.no_locals || self.holds_function_in_a_module_body(decl)) && !scope.values.options.contains_key(&decl) && scope.values.let_sources.contains_key(&decl) => self.lower_option_source(scope, decl),
            PomResolution::Declaration(decl) => match (scope.values.options.get(&decl).copied(), self.structure().input_of(scope, decl)) {
                (Some((is, val)), _) => {
                    let (is_ty, val_ty) = (scope.values.locals[is as usize].value_type.clone(), scope.values.locals[val as usize].value_type.clone());
                    let is = self.emit(Expression::Local(is), is_ty, origin.clone());
                    let val = self.emit(Expression::Local(val), val_ty, origin);
                    Some(Pair { is, value: val, literal: None })
                }
                // An `Option` value input of a hoisted module: the caller's argument, in the
                // caller's frame (an `f64` given there is `Some` of it, §3.2.3).
                (None, Some(Some(given))) => self.structure().in_caller(scope, |this, scope| this.values().lower_option(scope, given)),
                // A trailing `Option` input left out reads as `None` (DIG-10 AC 3).
                (None, Some(None)) => {
                    let is = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
                    let Some(val) = self.zero(&payload, origin) else { return self.refuse_option_form(scope.values.file, span) };
                    Some(Pair { is, value: val, literal: Some(false) })
                }
                // A body `let` or a `const` of `Option` type reads its initializer where it is
                // read: it holds only literals and consts, so every read has the same levels
                // (§3.3.9)
                // A carrier holding an `Option`: the two halves of its value, each unpacked from
                // the read where it stands.
                // A param of `Option` type (PI-03): its two halves, each unpacked from the param read
                // where it stands.
                (None, None) if let Some(packed) = self.option_param_read(scope, decl, &payload, &origin) => {
                    let is = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Is }, ValueType::Bool, origin.clone());
                    let packed = self.option_param_read(scope, decl, &payload, &origin)?;
                    let val = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Value }, payload.clone(), origin);
                    Some(Pair { is, value: val, literal: None })
                }
                (None, None) if let Some(carrier) = self.structure().frame_carrier(scope.values.frame, decl) => {
                    let half = |this: &mut Self, part: LevelPart, ty: ValueType| {
                        let packed = this.digital().carrier_read(carrier, origin.clone());
                        Some(this.emit(Expression::OptionPart { option: packed, part }, ty, origin.clone()))
                    };
                    let is = half(self, LevelPart::Is, ValueType::Bool)?;
                    let val = half(self, LevelPart::Value, payload.clone())?;
                    Some(Pair { is, value: val, literal: None })
                }
                (None, None) => match self.body_let_value(decl).or_else(|| self.const_value(decl)) {
                    Some(value) => self.lower_option(scope, value),
                    None => self.refuse_option_form(scope.values.file, span),
                },
            },
            _ => self.refuse_option_form(scope.values.file, span),
        }
    }

    /// `a.checked_add(b)`: `None` when the wrapping operation overflowed (H.1), so the flag is `!overflows(a, b)` and the
    /// payload is the wrapping result, each reading `a` and `b` where they stand.
    fn lower_checked_option(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, recv: BodyExpressionId, args: &[crate::pom::BodyArgument], payload: ValueType, origin: IrOrigin) -> Option<Pair> {
        let (overflows, op) = match self.state.types.method(expr)? {
            CalleeMethod::CheckedAdd => (IrMethod::AddOverflows, BinaryOp::Add),
            CalleeMethod::CheckedSub => (IrMethod::SubOverflows, BinaryOp::Sub),
            _ => (IrMethod::MulOverflows, BinaryOp::Mul),
        };
        let [arg] = args else { return self.refuse_option_form(scope.values.file, self.state.design.expression_node(expr).span) };
        let (a, b) = (self.lower_expression(scope, recv)?, self.lower_expression(scope, arg.value)?);
        let overflowed = self.emit(Expression::Method { method: overflows, receiver: a, arguments: vec![b] }, ValueType::Bool, origin.clone());
        let is = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: overflowed }, ValueType::Bool, origin.clone());
        let (a, b) = (self.lower_expression(scope, recv)?, self.lower_expression(scope, arg.value)?);
        let val = self.emit(Expression::Binary { operator: op, left: a, right: b }, payload, origin);
        Some(Pair { is, value: val, literal: None })
    }

    /// `if c { a } else { b }` of `Option`s: the flag and the payload each an `if` on `c`.
    fn lower_option_if(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, cond: BodyExpressionId, then: &crate::pom::BlockNode, else_: BodyExpressionId, payload: ValueType, origin: IrOrigin) -> Option<Pair> {
        let [stmt] = then.statements.as_slice() else { return self.refuse_option_form(scope.values.file, self.state.design.expression_node(expr).span) };
        let crate::pom::BodyStatementKind::Expression { expression: then_value, semi: false } = self.state.design.statement_node(*stmt).kind.clone() else { return self.refuse_option_form(scope.values.file, self.state.design.expression_node(expr).span) };
        let first = self.lower_expression(scope, cond)?;
        scope.analog.nesting += 1;
        let (then, otherwise) = (self.lower_option(scope, then_value), self.lower_option(scope, else_));
        scope.analog.nesting -= 1;
        let (then, otherwise) = (then?, otherwise?);
        let second = self.lower_expression(scope, cond)?;
        let is_ty = ValueType::Bool;
        let val_ty = payload;
        let is = self.emit(Expression::If { condition: first, then: then.is, otherwise: otherwise.is }, is_ty, origin.clone());
        let val = self.emit(Expression::If { condition: second, then: then.value, otherwise: otherwise.value }, val_ty, origin);
        Some(Pair { is, value: val, literal: None })
    }

    /// `P0001` for a form of `Option` value the elaborator does not lower; always `None`.
    fn refuse_option_form(&mut self, file: crate::pom::FileId, span: crate::msl::Span) -> Option<Pair> {
        self.refuse(file, span, ValueForm::FormOfOptionValue);
        None
    }

    /// The initializer of the `const` item `decl`; `None` for any other declaration or a `const`
    /// without a value.
    fn const_value(&self, decl: DeclarationId) -> Option<BodyExpressionId> {
        match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Const(data) => data.value,
            _ => None,
        }
    }

    /// Whether `expr` is a call of `Some`, the variant of `std/option.msl`.
    pub(in crate::elaboration) fn is_some_call(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Call { callee, .. } => matches!(&self.state.design.expression_node(*callee).kind, BodyExpressionKind::Path(path) if self.state.design.path_node(*path).segments.last().is_some_and(|segment| self.state.design.language_items().names(segment.resolution, LanguageItem::OptionSome))),
            _ => false,
        }
    }

    /// `o.is_some()`, `o.is_none()`, `o.unwrap_or(d)` over the pair of `o`.
    pub(super) fn lower_option_method(&mut self, scope: &mut ElaboratorScope, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], base: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let pair = self.lower_option(scope, recv)?;
        match method {
            CalleeMethod::IsSome => Some(pair.is),
            CalleeMethod::IsNone => {
                let ty = ValueType::Bool;
                Some(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: pair.is }, ty, origin))
            }
            CalleeMethod::UnwrapOr => {
                let [default] = args else { return None };
                match pair.literal {
                    // A literal `Some(v)` is `v`, a literal `None` the default.
                    Some(true) => Some(pair.value),
                    Some(false) => self.lower_expression(scope, *default),
                    None => {
                        scope.analog.nesting += 1;
                        let default = self.lower_expression(scope, *default);
                        scope.analog.nesting -= 1;
                        let default = default?;
                        let ty = base;
                        Some(self.emit(Expression::If { condition: pair.is, then: pair.value, otherwise: default }, ty, origin))
                    }
                }
            }
            CalleeMethod::Unwrap | CalleeMethod::Expect => {
                let message = match (method, args) {
                    (CalleeMethod::Expect, [message]) => self.digital().text_of(scope, *message),
                    _ => None,
                };
                if method == CalleeMethod::Expect && message.is_none() {
                    // `msg: str` is any text; the fault names it, so it must be one elaboration knows (a literal, a `const`)
                    let at = self.state.design.expression_node(args.first().copied().unwrap_or(recv)).span;
                    self.refuse(scope.values.file, at, ValueForm::ExpectWithMessageThatIsNotString);
                    return None;
                }
                match pair.literal {
                    // A literal `Some(v)` is `v`; a literal `None` always faults, so it stays an `Unwrap`.
                    Some(true) => Some(pair.value),
                    _ => {
                        let ty = self.type_of(pair.value);
                        Some(self.emit(Expression::Unwrap { is: pair.is, value: pair.value, message }, ty, origin))
                    }
                }
            }
            CalleeMethod::UnwrapOrElse => {
                let [closure] = args else { return None };
                match pair.literal {
                    Some(true) => Some(pair.value),
                    _ => {
                        let default = self.lower_row_function_without_parameters(scope, *closure, origin.clone())?;
                        let ty = base;
                        Some(self.emit(Expression::If { condition: pair.is, then: pair.value, otherwise: default }, ty, origin))
                    }
                }
            }
            _ => None,
        }
    }

    /// Whether `expr` is a closure literal, which a row inlines; any other argument of a row is a function value it calls.
    fn is_closure_literal(&self, expr: BodyExpressionId) -> bool {
        matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Closure { .. })
    }

    /// What the argument `function` of `then` or `unwrap_or_else` gives: the body of a closure literal, or the call of a
    /// function value, with no argument. Lowered one level inside the analog nesting, as a row's closure is.
    fn lower_row_function_without_parameters(&mut self, scope: &mut ElaboratorScope, function: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let body = match self.is_closure_literal(function) {
            true => Some(self.closure_parts(scope, function)?.1),
            false => None,
        };
        scope.analog.nesting += 1;
        let lowered = match body {
            Some(body) => self.lower_expression(scope, body),
            None => self.call_function_value(scope, function, &[], origin),
        };
        scope.analog.nesting -= 1;
        lowered
    }

    /// The parameter binding and the body of the closure literal `closure` (`|x| body` gives
    /// `Some(x)`, `|| body` gives `None`).
    fn closure_parts(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId) -> Option<(Option<DeclarationId>, BodyExpressionId)> {
        let node = self.state.design.expression_node(closure).clone();
        let BodyExpressionKind::Closure { params, body, .. } = node.kind else {
            self.refuse(scope.values.file, node.span, ValueForm::ClosureArgumentThatIsNotClosureLiteral);
            return None;
        };
        match params.as_slice() {
            [] => Some((None, body)),
            [param] => match self.state.design.pattern_node(param.pattern).kind.clone() {
                BodyPatternKind::Identifier { binding, sub: None, .. } => Some((Some(binding), body)),
                BodyPatternKind::Wild => Some((None, body)),
                _ => {
                    self.refuse(scope.values.file, node.span, ValueForm::ClosureParameterThatIsNotName);
                    None
                }
            },
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::ClosureOfMoreThanOneParameter);
                None
            }
        }
    }

    /// `let binding = value;` followed by `lower(scope)`, as one block: the closure body of a
    /// row, its parameter bound to the payload.
    fn closure_block(&mut self, scope: &mut ElaboratorScope, binding: Option<DeclarationId>, local: Option<u32>, value: LoweredExpr, span: crate::msl::Span, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut stmts = Vec::new();
        if binding.is_some() {
            let local = local?;
            stmts.push(self.statement(Statement::Let { local, initial_value: value }));
        }
        scope.analog.nesting += 1;
        let body = lower(self, scope);
        scope.analog.nesting -= 1;
        let body = body?;
        let ty = self.type_of(body);
        Some(self.emit(Expression::Block { statements: stmts, value: Some(body) }, ty, origin))
    }

    /// The pair an `Option`-valued row lowers to. The closure of a row runs only when its
    /// condition holds (Rust runs it for `Some` only): its body sits under an `if` on the
    /// flag, `None`'s payload being the zero.
    fn lower_option_row(&mut self, scope: &mut ElaboratorScope, method: CalleeMethod, recv: BodyExpressionId, arg: BodyExpressionId, payload: ValueType, origin: IrOrigin) -> Option<Pair> {
        let span = self.state.design.expression_node(arg).span;
        match method {
            CalleeMethod::Or => {
                let (a, b) = (self.lower_option(scope, recv)?, self.lower_option(scope, arg)?);
                let yes = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
                let is_ty = ValueType::Bool;
                let is = self.emit(Expression::If { condition: a.is, then: yes, otherwise: b.is }, is_ty, origin.clone());
                let val_ty = payload;
                let val = self.emit(Expression::If { condition: a.is, then: a.value, otherwise: b.value }, val_ty, origin);
                Some(Pair { is, value: val, literal: None })
            }
            CalleeMethod::ThenSome => {
                // `(c, v)`: `v` is evaluated as Rust evaluates an argument.
                let is = self.lower_expression(scope, recv)?;
                let val = self.lower_expression(scope, arg)?;
                Some(Pair { is, value: val, literal: None })
            }
            CalleeMethod::Then => {
                let is = self.lower_expression(scope, recv)?;
                let value = self.lower_row_function_without_parameters(scope, arg, origin.clone())?;
                let Some(zero) = self.zero(&payload, origin.clone()) else {
                    self.refuse(scope.values.file, span, ValueForm::OptionWhosePayloadHasNoZeroIn);
                    return None;
                };
                let val_ty = payload;
                let val = self.emit(Expression::If { condition: is, then: value, otherwise: zero }, val_ty, origin);
                Some(Pair { is, value: val, literal: None })
            }
            _ => {
                // `map` and `and_then`: the closure's parameter is a local bound to the payload.
                let pair = self.lower_option(scope, recv)?;
                if method == CalleeMethod::Map && !self.is_closure_literal(arg) {
                    // a function's name or a closure variable, called with the payload where the receiver is `Some`
                    scope.analog.nesting += 1;
                    let value = self.call_function_value(scope, arg, &[pair.value], origin.clone());
                    scope.analog.nesting -= 1;
                    let value = value?;
                    let guarded = match pair.literal {
                        Some(true) => value,
                        _ => {
                            let Some(zero) = self.zero(&payload, origin.clone()) else {
                                self.refuse(scope.values.file, span, ValueForm::OptionWhosePayloadHasNoZeroIn);
                                return None;
                            };
                            self.emit(Expression::If { condition: pair.is, then: value, otherwise: zero }, payload, origin)
                        }
                    };
                    return Some(Pair { is: pair.is, value: guarded, literal: pair.literal });
                }
                let (binding, body) = self.closure_parts(scope, arg)?;
                let local = match binding {
                    Some(binding) => {
                        let local = self.bind_local(scope, binding)?;
                        scope.values.locals[local as usize].value_type = self.type_of(pair.value);
                        Some(local)
                    }
                    None => None,
                };
                let zero_of = |this: &mut Self, ty: &ValueType| this.zero(ty, origin.clone());
                if method == CalleeMethod::Map {
                    let value = self.closure_block(scope, binding, local, pair.value, span, |this, scope| this.lower_expression(scope, body))?;
                    let guarded = match pair.literal {
                        Some(true) => value,
                        _ => {
                            let Some(zero) = zero_of(self, &payload) else {
                                self.refuse(scope.values.file, span, ValueForm::OptionWhosePayloadHasNoZeroIn);
                                return None;
                            };
                            let ty = payload;
                            self.emit(Expression::If { condition: pair.is, then: value, otherwise: zero }, ty, origin)
                        }
                    };
                    return Some(Pair { is: pair.is, value: guarded, literal: pair.literal });
                }
                // `and_then`: the pair of the closure's `Option`, each half under the binding, and
                // both only when the receiver is `Some`.
                let is_inner = self.closure_block(scope, binding, local, pair.value, span, |this, scope| this.lower_option(scope, body).map(|p| p.is))?;
                let val_inner = self.closure_block(scope, binding, local, pair.value, span, |this, scope| this.lower_option(scope, body).map(|p| p.value))?;
                let (Some(no), Some(zero)) = (Some(self.emit(Expression::Bool(false), ValueType::Bool, origin.clone())), zero_of(self, &payload)) else {
                    self.refuse(scope.values.file, span, ValueForm::OptionWhosePayloadHasNoZeroIn);
                    return None;
                };
                let is_ty = ValueType::Bool;
                let is = self.emit(Expression::If { condition: pair.is, then: is_inner, otherwise: no }, is_ty, origin.clone());
                let val_ty = payload;
                let val = self.emit(Expression::If { condition: pair.is, then: val_inner, otherwise: zero }, val_ty, origin);
                Some(Pair { is, value: val, literal: None })
            }
        }
    }

    /// `let o = e;` of type `Option<T>`: the flag to the local `o.is`, the payload to `o.val`.
    pub(super) fn lower_option_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<StatementId>, binding: DeclarationId, init: BodyExpressionId) -> bool {
        if self.state.types.is_assigned(binding) {
            let span = self.state.design.declaration_data(binding).span;
            self.refuse(scope.values.file, span, PatternForm::AssignmentToLocalOfTypeOption);
            return false;
        }
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let Some(pair) = self.lower_option(scope, init) else { return false };
        let is = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("{name}.is"), value_type: self.type_of(pair.is), mutable: false });
        scope.values.locals.push(Local { name: format!("{name}.val"), value_type: self.type_of(pair.value), mutable: false });
        let at = self.state.design.declaration_data(binding).span;
        self.bind_let(scope, out, is, pair.is, at);
        self.bind_let(scope, out, is + 1, pair.value, at);
        scope.values.options.insert(binding, (is, is + 1));
        self.bind_source(scope, binding, init);
        self.analog().note_option_observable(scope, binding, is, init);
        true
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
