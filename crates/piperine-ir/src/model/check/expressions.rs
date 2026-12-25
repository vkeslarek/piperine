//! The expressions of the code walk, one method per expression form: each checks, on the first visit
//! of its expression, the type its form gives and that it stands where its form may, then queues the
//! steps of its operands. An expression met again while it is being walked is a cycle.

use std::collections::BTreeSet;

use super::TypeCheck;
use super::walk::{CodeWalk, ExpressionVisit, WalkPosition, WalkStep};
use crate::ids::{ExpressionId, FunctionId};
use crate::model::{BinaryOp, DispatchArm, ValueEnvironment, Expression, IrOrigin, ModelTypeKind, PresencePart, Terminal, TypeVariantData, UnaryOp, ValueType};
use crate::real::IrReal;
use crate::typing::Typing;

impl<'a> TypeCheck<'a> {
    /// The visit of expression `id` at `position`: a cycle when it is being walked, nothing when
    /// it was visited at this position in this scope, its form's checks and steps otherwise.
    pub(super) fn expression(&mut self, walk: &mut CodeWalk, id: ExpressionId, position: WalkPosition) {
        let ir = self.reader.ir;
        let Some(data) = ir.expressions.get(id.index()) else { return };
        if walk.on_stack.contains(&id) {
            if self.cycles.insert(id) {
                self.wrong(walk, data.origin.clone(), format!("expr {} reaches itself through its operands: a cycle", id.0));
            }
            return;
        }
        if !walk.done.insert((id, position, walk.bound.current())) {
            return;
        }
        walk.on_stack.insert(id);
        // The checks of the expression itself run once; its placement (sites) once per context.
        let first = walk.seen.insert(id);
        let visit = ExpressionVisit { id, origin: data.origin.clone(), recorded_type: &data.value_type, position, first };
        self.expression_form(walk, &visit, &data.kind);
        walk.pending.push(WalkStep::Exit(id));
    }

    /// The checks and steps of the form `kind` of the visited expression.
    fn expression_form(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit<'a>, kind: &'a Expression) {
        match kind {
            Expression::Real(_) => self.literal(walk, visit, &ValueType::F64),
            Expression::Bool(_) => self.literal(walk, visit, &ValueType::Bool),
            Expression::Unit => self.literal(walk, visit, &ValueType::Unit),
            Expression::Local(i) => self.local_read(walk, visit, *i),
            Expression::Param(i) => self.param_read(walk, visit, *i),
            Expression::Unary { operator: op, expression } => self.unary(walk, visit, *op, *expression),
            Expression::Binary { .. } => self.binary(walk, visit, kind),
            Expression::If { condition: cond, then, otherwise } => self.if_form(walk, visit, *cond, [*then, *otherwise]),
            Expression::Block { statements, value } => self.block(walk, visit, statements, *value),
            Expression::Call { function, arguments: args } => self.call(walk, visit, *function, args),
            Expression::Math { arguments: args, .. } => self.math(walk, visit, args),
            Expression::Table { abscissa: x, table, .. } | Expression::TableSlope { abscissa: x, table, .. } | Expression::TableDerivative { abscissa: x, table, .. } => self.table_model(walk, visit, *x, table),
            Expression::Closure { params, body } => self.closure(walk, visit, params, *body),
            Expression::Dispatch { value, arms } => self.dispatch(walk, visit, *value, arms),
            Expression::Probe { plus, minus } => self.probe(walk, visit, [*plus, *minus]),
            Expression::Flow { branch } => self.flow_read(walk, visit, *branch),
            Expression::Environment(environment) => self.environment_read(walk, visit, *environment),
            Expression::Limit { site, unlimited: x, limiter: f, seed } => self.limit(walk, visit, *site, [*x, *f], *seed),
            Expression::Stimulus { site, magnitude: mag, phase } => self.stimulus(walk, visit, *site, *mag, *phase),
            Expression::FloatBits(bits) => self.float_literal(walk, visit, *bits),
            Expression::Wide(id) => self.wide_literal(walk, visit, *id),
            Expression::Integer(value) => self.integer_literal(walk, visit, *value),
            Expression::Cast { expression, to } => self.cast(walk, visit, *expression, to),
            Expression::Method { method, receiver, arguments: args } => self.method_call(walk, visit, *method, *receiver, args),
            Expression::Same { first: a, second: b } => self.same(walk, visit, *a, *b),
            Expression::LevelCast { expression, to, part, .. } => self.level_cast(walk, visit, *expression, to, *part),
            Expression::ParamPrevious(p) => self.param_previous(walk, visit, *p),
            Expression::Derivative(k) => self.derivative_read(walk, visit, *k),
            Expression::Delay(k) => self.delay_read(walk, visit, *k),
            Expression::Convolution(k) => self.convolution_read(walk, visit, *k),
            Expression::LastAccepted(k) => self.last_accepted_read(walk, visit, *k),
            Expression::Noise(k) => self.noise_read(walk, visit, *k),
            Expression::SessionParameter { parameter, part } => self.session_parameter_read(walk, visit, *parameter, *part),
            Expression::Fired(e) => self.fired(walk, visit, *e),
            Expression::Carrier(i) => self.carrier_read(walk, visit, *i),
            Expression::Others(i) => self.others_read(walk, visit, *i),
            Expression::Resolve { by_count, drives, except } => self.resolve(walk, visit, by_count, drives, *except),
            Expression::Previous(i) => self.previous_read(walk, visit, *i),
            Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } => self.element(walk, visit, kind),
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => self.looping(walk, visit, kind),
            Expression::Break(value) => self.break_form(walk, visit, *value),
            Expression::Continue => self.leave_loop(walk, &visit.origin, visit.position, None, false),
            Expression::Return(value) => self.return_form(walk, visit, *value),
            Expression::Panic { message, shown } => self.panic_form(walk, visit, *message, *shown),
            Expression::Ddx { value, .. } => self.derivative_left(walk, visit, *value),
            Expression::FunctionRef(function) => self.function_reference(walk, visit, *function),
            Expression::CallValue { callee, arguments: args } => self.call_value(walk, visit, *callee, args),
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } => self.aggregate_form(walk, visit),
            Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } => self.aggregate_form(walk, visit),
        }
    }

    /// A literal `true`, `1.0` or `()`: typed `form_type`.
    fn literal(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, form_type: &ValueType) {
        if visit.first {
            self.own(walk, &visit.origin, visit.recorded_type, form_type);
        }
    }

    /// `ddx(value, ..)`: a finished IR holds none, the tangent pass of the body put an expression in its place.
    fn derivative_left(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, value: ExpressionId) {
        if visit.first {
            self.wrong(walk, visit.origin.clone(), "a `ddx` the tangent pass did not resolve".to_string());
        }
        walk.pending.push(WalkStep::Expression(value, visit.position));
    }

    /// A read of local `i`: a local of the owner, of its type, bound in this scope (reported once).
    fn local_read(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, i: u32) {
        let origin = &visit.origin;
        match walk.owner.locals.types.get(i as usize) {
            Some(local) => {
                if visit.first {
                    self.own(walk, origin, visit.recorded_type, &local.clone());
                }
                // Checked in every scope the read is visited in; reported once.
                if !walk.bound.holds(i) && walk.unbound.insert(visit.id) {
                    self.wrong(walk, origin.clone(), format!("local {i} read before its `let`"));
                }
            }
            None if visit.first => self.wrong(walk, origin.clone(), format!("local {i} out of range ({} locals)", walk.owner.locals.types.len())),
            None => {}
        }
    }

    /// A read of param `i`: in a body, of the param's type.
    fn param_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, i: u32) {
        if !visit.first {
            return;
        }
        let origin = visit.origin.clone();
        if !walk.owner.in_body {
            self.wrong(walk, origin, "param read outside a body".to_string());
        } else {
            match walk.owner.bounds.params.get(i as usize) {
                Some(p) => self.own(walk, &origin, visit.recorded_type, &p.clone()),
                None => self.wrong(walk, origin, format!("param {i} out of range ({} params)", walk.owner.bounds.params.len())),
            }
        }
    }

    /// A unary operator: of a digital operand, the type `Typing` gives; a negation of an `f64` or a
    /// `!` of a `bool` otherwise.
    fn unary(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, op: UnaryOp, expression: ExpressionId) {
        if visit.first {
            match self.reader.type_of(expression) {
                Some(operand) if Typing::digital(operand) => self.typed(walk, &visit.origin, visit.recorded_type, Typing::unary(op, operand), "a unary operator"),
                _ => {
                    let operand = if op == UnaryOp::Neg { ValueType::F64 } else { ValueType::Bool };
                    self.own(walk, &visit.origin, visit.recorded_type, &operand);
                    self.want(walk, expression, &operand, "operand of a unary operator");
                }
            }
        }
        walk.pending.push(WalkStep::Expression(expression, visit.position));
    }

    /// A binary operator: a comparison of aggregates, a digital operator, or an operator of `f64`s
    /// and `bool`s. `&&` and `||` evaluate their right side conditionally.
    fn binary(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, kind: &Expression) {
        if self.operates_on_aggregates(kind) {
            self.aggregate_comparison(walk, visit);
            return;
        }
        let Expression::Binary { operator: op, left: lhs, right: rhs } = *kind else { return };
        if visit.first {
            let compares = matches!(op, BinaryOp::Eq | BinaryOp::Ne | BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual);
            if compares && [lhs, rhs].iter().any(|e| matches!(self.reader.type_of(*e), Some(ValueType::Fn(..)))) {
                self.wrong(walk, visit.origin.clone(), format!("`{}` does not apply to function pointers", op.diagnostic_name()));
            }
            if Typing::digital_op(op) || [lhs, rhs].iter().any(|e| self.reader.type_of(*e).is_some_and(Typing::digital)) {
                let want = match (self.reader.type_of(lhs), self.reader.type_of(rhs)) {
                    (Some(l), Some(r)) => Typing::binary(op, l, r),
                    _ => None,
                };
                self.typed(walk, &visit.origin, visit.recorded_type, want, "a binary operator");
            } else {
                self.analog_binary(walk, visit, op, lhs, rhs);
            }
        }
        walk.pending.push(WalkStep::Expression(lhs, visit.position));
        let short = matches!(op, BinaryOp::And | BinaryOp::Or);
        walk.pending.push(WalkStep::Expression(rhs, WalkPosition { conditional: visit.position.conditional || short, ..visit.position }));
    }

    /// An operator of `f64`s or `bool`s: its operands have the type it takes, and it gives its own.
    fn analog_binary(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId) {
        let (operands, result) = match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => (Some(ValueType::F64), ValueType::F64),
            // two `str`s are ordered by their characters (§1.2.9), two `f64`s by their values
            BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual => {
                let text = matches!(self.reader.type_of(lhs), Some(ValueType::Text));
                (Some(if text { ValueType::Text } else { ValueType::F64 }), ValueType::Bool)
            }
            BinaryOp::And | BinaryOp::Or => (Some(ValueType::Bool), ValueType::Bool),
            BinaryOp::Eq | BinaryOp::Ne => (None, ValueType::Bool),
            // Taken by the digital operators.
            BinaryOp::Rem | BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr => (None, ValueType::Bool),
        };
        self.own(walk, &visit.origin, visit.recorded_type, &result);
        match operands {
            Some(t) => {
                self.want(walk, lhs, &t, "operand of an operator");
                self.want(walk, rhs, &t, "operand of an operator");
            }
            None => {
                if let (Some(l), Some(r)) = (self.reader.type_of(lhs), self.reader.type_of(rhs)) {
                    if l != r {
                        self.wrong(walk, visit.origin.clone(), format!("compares {l} with {r}"));
                    }
                }
            }
        }
    }

    /// An `if`: a `bool` condition, two arms of the expression's type, each evaluated conditionally.
    fn if_form(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, cond: ExpressionId, arms: [ExpressionId; 2]) {
        if visit.first {
            self.want(walk, cond, &ValueType::Bool, "condition of an `if`");
            for arm in arms {
                self.want(walk, arm, visit.recorded_type, "arm of an `if`");
            }
        }
        walk.pending.push(WalkStep::Expression(cond, visit.position));
        let arm = WalkPosition { conditional: true, ..visit.position };
        walk.pending.extend(arms.map(|id| WalkStep::Expression(id, arm)));
    }

    /// A block: its value has its type (`()` without one), and the `let`s of its statements end with it.
    fn block(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, statements: &[crate::ids::StatementId], value: Option<ExpressionId>) {
        if visit.first {
            match value {
                Some(v) => self.want(walk, v, visit.recorded_type, "value of a block"),
                None => self.own(walk, &visit.origin, visit.recorded_type, &ValueType::Unit),
            }
        }
        for &s in statements {
            walk.pending.push(WalkStep::Statement(s, visit.position, false));
        }
        if let Some(v) = value {
            walk.pending.push(WalkStep::Expression(v, visit.position));
        }
        // The block's `let`s end with it.
        let bound = walk.bound.current();
        walk.pending.push(WalkStep::Restore(bound));
    }

    /// A call of a function of the arena: its result type, one argument of each parameter's type.
    fn call(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, function: FunctionId, args: &[ExpressionId]) {
        if let Some(f) = self.reader.ir.functions.get(function.index()) {
            if visit.first {
                self.own(walk, &visit.origin, visit.recorded_type, &f.return_type);
                if args.len() != f.params.len() {
                    self.wrong(walk, visit.origin.clone(), format!("calls {} with {} args, it takes {}", f.name, args.len(), f.params.len()));
                }
                for (a, p) in args.iter().zip(&f.params) {
                    self.want(walk, *a, &p.value_type, "argument of a call");
                }
            }
        }
        walk.pending.extend(args.iter().map(|a| WalkStep::Expression(*a, visit.position)));
    }

    /// A math function: typed by its operand (H.2), a float of any width giving a float of that
    /// width, `f64` otherwise; it takes one argument.
    fn math(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, args: &[ExpressionId]) {
        if visit.first {
            let operand = args.first().and_then(|a| self.reader.type_of(*a)).filter(|t| t.is_other_float()).cloned().unwrap_or(ValueType::F64);
            self.own(walk, &visit.origin, visit.recorded_type, &operand);
            if args.len() != 1 {
                self.wrong(walk, visit.origin.clone(), format!("a math function takes 1 argument, found {}", args.len()));
            }
            for a in args {
                self.want(walk, *a, &operand, "argument of a math function");
            }
        }
        walk.pending.extend(args.iter().map(|a| WalkStep::Expression(*a, visit.position)));
    }

    /// `table_model` (§22.2.15): an `f64` read at an `f64`, of a table of at least two samples whose
    /// abscissae strictly increase (elaboration reports `E0704`; the IR is held to the same rule).
    fn table_model(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, x: ExpressionId, table: &[(IrReal, IrReal)]) {
        if visit.first {
            self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
            self.want(walk, x, &ValueType::F64, "argument of a table model");
            if table.len() < 2 || table.windows(2).any(|pair| pair[0].0.get() >= pair[1].0.get()) {
                self.wrong(walk, visit.origin.clone(), "a table model needs two or more samples with strictly increasing abscissae".to_string());
            }
        }
        walk.pending.push(WalkStep::Expression(x, visit.position));
    }

    /// A closure: a function type of as many parameters, a body of its result type, its parameters
    /// bound in its body only.
    fn closure(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, params: &[u32], body: ExpressionId) {
        let outside = walk.bound.current();
        for p in params {
            if !walk.bound.bind(*p) && visit.first {
                self.wrong(walk, visit.origin.clone(), format!("closure parameter local {p} out of range"));
            }
        }
        if visit.first {
            match visit.recorded_type {
                ValueType::Fn(ps, return_type) => {
                    if ps.len() != params.len() {
                        self.wrong(walk, visit.origin.clone(), format!("closure takes {} parameters, its type {}", params.len(), ps.len()));
                    }
                    self.want(walk, body, return_type, "body of a closure");
                }
                other => self.wrong(walk, visit.origin.clone(), format!("a closure must have a function type, found {other}")),
            }
        }
        walk.pending.push(WalkStep::Expression(body, WalkPosition { closure: Some(visit.id), enclosing_loop: None, ..visit.position }));
        // The parameters end with the closure.
        walk.pending.push(WalkStep::Restore(outside));
    }

    /// A dispatch (P2.3): the value an enum of the arena, one arm per variant, each arm's locals as many as the variant's fields and
    /// of their types, bound in the arm only, and each arm's body of the dispatch's type. An arm is the body of its leaf: a `return`
    /// in it leaves the arm.
    fn dispatch(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, value: ExpressionId, arms: &[DispatchArm]) {
        if visit.first {
            self.dispatch_shape(walk, visit, value, arms);
        }
        walk.pending.push(WalkStep::Expression(value, visit.position));
        let outside = walk.bound.current();
        let inside = WalkPosition { closure: Some(visit.id), enclosing_loop: None, ..visit.position };
        for arm in arms {
            walk.pending.extend(arm.environment.iter().map(|local| WalkStep::Bind(*local)));
            walk.pending.extend([WalkStep::Expression(arm.body, inside), WalkStep::Restore(outside)]);
        }
    }

    /// The shape of a dispatch: its value an enum of as many variants as it has arms, each arm's locals typed as its variant's fields,
    /// each body of the dispatch's type.
    fn dispatch_shape(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, value: ExpressionId, arms: &[DispatchArm]) {
        let variants = match self.reader.type_of(value) {
            Some(ValueType::Enum(id)) => match self.reader.ir.types.get(id.index()).map(|t| &t.kind) {
                Some(ModelTypeKind::Enum { variants, .. }) => variants,
                _ => return self.wrong(walk, visit.origin.clone(), "the value of a dispatch is no enum of the arena".to_string()),
            },
            Some(other) => return self.wrong(walk, visit.origin.clone(), format!("the value of a dispatch must be an enum, found {other}")),
            None => return,
        };
        if variants.len() != arms.len() {
            return self.wrong(walk, visit.origin.clone(), format!("a dispatch has {} arms for {} variants", arms.len(), variants.len()));
        }
        for (arm, variant) in arms.iter().zip(variants) {
            self.dispatch_arm(walk, visit, arm, variant);
        }
    }

    /// One arm against its variant: a local per field, of the field's type, and a body of the dispatch's type.
    fn dispatch_arm(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, arm: &DispatchArm, variant: &TypeVariantData) {
        if arm.environment.len() != variant.fields.len() {
            self.wrong(walk, visit.origin.clone(), format!("the arm of `{}` binds {} locals for {} fields", variant.name, arm.environment.len(), variant.fields.len()));
        }
        for (local, (_, field)) in arm.environment.iter().zip(&variant.fields) {
            match walk.owner.locals.types.get(*local as usize) {
                Some(held) if held != field => self.wrong(walk, visit.origin.clone(), format!("the arm of `{}` binds local {local} of type {held} to a field of type {field}", variant.name)),
                Some(_) => {}
                None => self.wrong(walk, visit.origin.clone(), format!("dispatch environment local {local} out of range")),
            }
        }
        self.want(walk, arm.body, visit.recorded_type, "body of a dispatch arm");
    }

    /// A probe: an `f64` of a body, between nodes of the body or the ground.
    fn probe(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, terminals: [Terminal; 2]) {
        if !visit.first {
            return;
        }
        let origin = &visit.origin;
        self.own(walk, origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, origin.clone(), "probe outside a body".to_string());
        }
        for t in terminals {
            match t {
                Terminal::Node(i) if walk.owner.in_body && i as usize >= walk.owner.bounds.nodes => {
                    self.wrong(walk, origin.clone(), format!("probe terminal node {i} out of range ({} nodes)", walk.owner.bounds.nodes));
                }
                Terminal::Own(i) => self.wrong(walk, origin.clone(), format!("probe terminal own{i}: an own terminal belongs in a child's node slot only")),
                Terminal::Node(_) | Terminal::Ground => {}
            }
        }
    }

    /// A flow read: an `f64` of a branch of the body that the body drives with a potential.
    fn flow_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, branch: u32) {
        if !visit.first {
            return;
        }
        let origin = &visit.origin;
        self.own(walk, origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, origin.clone(), "a flow read outside a body".to_string());
        } else if branch as usize >= walk.owner.bounds.branches.len() {
            self.wrong(walk, origin.clone(), format!("flow of branch {branch}, out of range ({} branches)", walk.owner.bounds.branches.len()));
        } else if !walk.owner.bounds.driven.contains(&branch) {
            self.wrong(walk, origin.clone(), format!("flow of branch {branch}, which the body does not drive with a potential contribution"));
        }
    }

    /// An environment read: a `bool` for `static()`, an analysis test and `temperature_given`, an
    /// `f64` otherwise.
    fn environment_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, environment: ValueEnvironment) {
        if visit.first {
            let want = if matches!(environment, ValueEnvironment::Static | ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven) { ValueType::Bool } else { ValueType::F64 };
            self.own(walk, &visit.origin, visit.recorded_type, &want);
        }
    }

    /// A `limit` of site `site`: an `f64` of an `f64` input through a function value, with an `f64`
    /// seed; the site is placed as a `limit` may be.
    fn limit(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, site: u32, [x, f]: [ExpressionId; 2], seed: Option<ExpressionId>) {
        if visit.first {
            self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
            self.want(walk, x, &ValueType::F64, "input of a `limit`");
            if let Some(got) = self.reader.type_of(f) {
                if !matches!(got, ValueType::Fn(..)) {
                    let o = self.reader.expression_origin(f);
                    self.wrong(walk, o, format!("the function of a `limit` must have a function type, found {got}"));
                }
            }
            if let Some(s) = seed {
                self.want(walk, s, &ValueType::F64, "seed of a `limit`");
            }
        }
        self.site(walk, visit.id, &visit.origin, "limit", site, visit.position);
        walk.pending.push(WalkStep::Expression(x, visit.position));
        walk.pending.push(WalkStep::Expression(f, visit.position));
        walk.pending.extend(seed.iter().map(|s| WalkStep::Expression(*s, visit.position)));
    }

    /// An `ac_stim` of site `site`: an `f64` of an `f64` magnitude and phase; the site is placed as an
    /// `ac_stim` may be.
    fn stimulus(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, site: u32, mag: ExpressionId, phase: Option<ExpressionId>) {
        if visit.first {
            self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
            self.want(walk, mag, &ValueType::F64, "magnitude of an `ac_stim`");
            if let Some(p) = phase {
                self.want(walk, p, &ValueType::F64, "phase of an `ac_stim`");
            }
        }
        self.site(walk, visit.id, &visit.origin, "ac_stim", site, visit.position);
        walk.pending.push(WalkStep::Expression(mag, visit.position));
        walk.pending.extend(phase.iter().map(|p| WalkStep::Expression(*p, visit.position)));
    }

    /// An integer literal: of an integer type, within its range.
    fn integer_literal(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, value: i128) {
        if !visit.first {
            return;
        }
        let value_type = visit.recorded_type;
        // a constant `str` is the index of its text in the design's table
        if *value_type == ValueType::Text {
            if u32::try_from(value).ok().and_then(|index| self.reader.ir.text(index)).is_none() {
                self.wrong(walk, visit.origin.clone(), format!("text {value} is outside the text table ({} entries)", self.reader.ir.texts.len()));
            }
            return;
        }
        match value_type.integer_range() {
            Some((lo, hi)) if !(lo..=hi).contains(&value) => {
                self.wrong(walk, visit.origin.clone(), format!("integer literal {value} is outside the range of {value_type}"));
            }
            Some(_) => {}
            None if value_type.is_integer() => {}
            None => self.wrong(walk, visit.origin.clone(), format!("an integer literal must have an integer type, found {value_type}")),
        }
    }

    /// A cast `expression as to`: the type `Typing` gives the cast.
    fn cast(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, expression: ExpressionId, to: &ValueType) {
        if visit.first {
            self.typed(walk, &visit.origin, visit.recorded_type, self.reader.type_of(expression).and_then(|t| Typing::cast(t, to)), "a cast");
        }
        walk.pending.push(WalkStep::Expression(expression, visit.position));
    }

    /// A method call: the type `Typing` gives the method on its receiver and arguments.
    fn method_call(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, method: crate::model::ValueMethod, receiver: ExpressionId, args: &[ExpressionId]) {
        if visit.first {
            let arg_types: Option<Vec<&ValueType>> = args.iter().map(|a| self.reader.type_of(*a)).collect();
            let want = match (self.reader.type_of(receiver), arg_types) {
                (Some(r), Some(a)) => Typing::method(method, r, &a),
                _ => None,
            };
            self.typed(walk, &visit.origin, visit.recorded_type, want, "a method");
        }
        walk.pending.push(WalkStep::Expression(receiver, visit.position));
        walk.pending.extend(args.iter().map(|a| WalkStep::Expression(*a, visit.position)));
    }

    /// `same(a, b)`: the type `Typing` gives it.
    fn same(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, a: ExpressionId, b: ExpressionId) {
        if visit.first {
            let want = match (self.reader.type_of(a), self.reader.type_of(b)) {
                (Some(a), Some(b)) => Typing::same(a, b),
                _ => None,
            };
            self.typed(walk, &visit.origin, visit.recorded_type, want, "`same`");
        }
        walk.pending.push(WalkStep::Expression(a, visit.position));
        walk.pending.push(WalkStep::Expression(b, visit.position));
    }

    /// A level `cast`: the type `Typing` gives it over the type arena.
    fn level_cast(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, expression: ExpressionId, to: &ValueType, part: PresencePart) {
        if visit.first {
            let want = self.reader.type_of(expression).and_then(|t| Typing::level_cast(t, to, part, &self.reader.ir.types));
            self.typed(walk, &visit.origin, visit.recorded_type, want, "`cast`");
        }
        walk.pending.push(WalkStep::Expression(expression, visit.position));
    }

    /// The previous value of param `p`: in a body, of the param's type.
    fn param_previous(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, p: u32) {
        if !visit.first {
            return;
        }
        let origin = visit.origin.clone();
        if !walk.owner.in_body {
            self.wrong(walk, origin, "the previous value of a param outside a body".to_string());
        } else {
            match walk.owner.bounds.params.get(p as usize) {
                // A param's previous value has its type.
                Some(param) => self.own(walk, &origin, visit.recorded_type, &param.clone()),
                None => self.wrong(walk, origin, format!("previous value of param {p}, out of range ({} params)", walk.owner.bounds.params.len())),
            }
        }
    }

    /// A read of derivative site `k`: an `f64` of a site of the body.
    fn derivative_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, k: u32) {
        if !visit.first {
            return;
        }
        self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, visit.origin.clone(), "a derivative read outside a body".to_string());
        } else if k as usize >= walk.owner.bounds.derivatives {
            self.wrong(walk, visit.origin.clone(), format!("derivative read of site {k}, out of range ({} sites)", walk.owner.bounds.derivatives));
        }
    }

    /// A read of delay site `k`: an `f64` of a site of the body.
    fn delay_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, k: u32) {
        if !visit.first {
            return;
        }
        self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, visit.origin.clone(), "a delay read outside a body".to_string());
        } else if k as usize >= walk.owner.bounds.delays {
            self.wrong(walk, visit.origin.clone(), format!("delay read of site {k}, out of range ({} sites)", walk.owner.bounds.delays));
        }
    }

    /// A read of convolution site `k`: an `f64` of a site of the body.
    fn convolution_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, k: u32) {
        if !visit.first {
            return;
        }
        self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, visit.origin.clone(), "a convolution read outside a body".to_string());
        } else if k as usize >= walk.owner.bounds.convolutions {
            self.wrong(walk, visit.origin.clone(), format!("convolution read of site {k}, out of range ({} sites)", walk.owner.bounds.convolutions));
        }
    }

    /// A read of last-accepted site `k`: an `f64` of a site of the body.
    fn last_accepted_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, k: u32) {
        if !visit.first {
            return;
        }
        self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, visit.origin.clone(), "a last-accepted read outside a body".to_string());
        } else if k as usize >= walk.owner.bounds.last_accepted {
            self.wrong(walk, visit.origin.clone(), format!("last-accepted read of site {k}, out of range ({} sites)", walk.owner.bounds.last_accepted));
        }
    }

    /// A read of noise source `k`: an `f64` of a source of the body.
    fn noise_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, k: u32) {
        if !visit.first {
            return;
        }
        self.own(walk, &visit.origin, visit.recorded_type, &ValueType::F64);
        if !walk.owner.in_body {
            self.wrong(walk, visit.origin.clone(), "a noise read outside a body".to_string());
        } else if k as usize >= walk.owner.bounds.noise_sources {
            self.wrong(walk, visit.origin.clone(), format!("noise read of source {k}, out of range ({} sources)", walk.owner.bounds.noise_sources));
        }
    }

    /// A read of session parameter `parameter`: an `Option<f64>` of a parameter of the body.
    fn session_parameter_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, parameter: u32, part: PresencePart) {
        if !visit.first {
            return;
        }
        let read = match part {
            PresencePart::Present => ValueType::Bool,
            PresencePart::Value => ValueType::F64,
        };
        self.own(walk, &visit.origin, visit.recorded_type, &read);
        if !walk.owner.in_body {
            self.wrong(walk, visit.origin.clone(), "a session parameter read outside a body".to_string());
        } else if parameter as usize >= walk.owner.bounds.session_parameters {
            self.wrong(walk, visit.origin.clone(), format!("session parameter read {parameter}, out of range ({} parameters)", walk.owner.bounds.session_parameters));
        }
    }

    /// `fired` of event `e`: a `bool`, in a reaction or the guard of another event of the body.
    fn fired(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, e: u32) {
        if !visit.first {
            return;
        }
        let origin = visit.origin.clone();
        self.own(walk, &origin, visit.recorded_type, &ValueType::Bool);
        if !walk.owner.reaction && walk.owner.event.is_none() {
            self.wrong(walk, origin, "`fired` outside a reaction or the guard of an event".to_string());
        } else if walk.owner.event == Some(e) {
            self.wrong(walk, origin, format!("the guard of event {e} reads its own `fired`"));
        } else if e as usize >= walk.owner.bounds.events {
            self.wrong(walk, origin, format!("`fired` of event {e}, out of range ({} events)", walk.owner.bounds.events));
        }
    }


    /// A read of carrier `i`: in a body, the value it carries; an array of carriers read whole is the
    /// array of its elements' values.
    fn carrier_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, i: u32) {
        if !visit.first {
            return;
        }
        let origin = visit.origin.clone();
        if !walk.owner.in_body {
            self.wrong(walk, origin, "carrier read outside a body".to_string());
            return;
        }
        match walk.owner.bounds.carriers.get(i as usize) {
            Some(c) => match walk.owner.bounds.counts.get(i as usize).copied().flatten() {
                Some(count) => self.own(walk, &origin, visit.recorded_type, &ValueType::Array(Box::new(c.clone()), count)),
                None => self.own(walk, &origin, visit.recorded_type, &Typing::read_of(c)),
            },
            None => self.wrong(walk, origin, format!("carrier {i} out of range ({} carriers)", walk.owner.bounds.carriers.len())),
        }
    }

    /// `others()` of carrier `i`: in a body, of a resolved carrier, of its type.
    fn others_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, i: u32) {
        if !visit.first {
            return;
        }
        let origin = visit.origin.clone();
        match walk.owner.bounds.carriers.get(i as usize) {
            _ if !walk.owner.in_body => self.wrong(walk, origin, "`others()` outside a body".to_string()),
            Some(held) if walk.owner.bounds.drive_types.get(i as usize).is_some_and(Option::is_some) => self.own(walk, &origin, visit.recorded_type, held),
            Some(_) => self.wrong(walk, origin, format!("`others()` of carrier {i}, which is not a resolved carrier")),
            None => self.wrong(walk, origin, format!("`others()` of carrier {i}, out of range ({} carriers)", walk.owner.bounds.carriers.len())),
        }
    }

    /// A `resolve` form's own checks.
    fn resolve(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, by_count: &[FunctionId], drives: &[u32], except: Option<u32>) {
        if visit.first {
            self.resolve_form(walk, &visit.origin, visit.recorded_type, by_count, drives, except);
        }
    }

    /// The previous value of carrier `i`: in a body, of a carrier that is no array of carriers.
    fn previous_read(&mut self, walk: &CodeWalk, visit: &ExpressionVisit, i: u32) {
        if !visit.first {
            return;
        }
        let origin = visit.origin.clone();
        if !walk.owner.in_body {
            self.wrong(walk, origin, "a previous-value read outside a body".to_string());
            return;
        }
        match walk.owner.bounds.carriers.get(i as usize) {
            Some(_) if walk.owner.bounds.counts.get(i as usize).copied().flatten().is_some() => {
                self.wrong(walk, origin, format!("previous value of carrier {i}, an array of carriers: read one element's"));
            }
            Some(c) => self.own(walk, &origin, visit.recorded_type, &Typing::read_of(c)),
            None => self.wrong(walk, origin, format!("previous value of carrier {i}, out of range ({} carriers)", walk.owner.bounds.carriers.len())),
        }
    }

    /// An element of an array of carriers: read, its previous value, or its `changed()`.
    fn element(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, kind: &Expression) {
        let (form, carrier, index, want_bool) = match *kind {
            Expression::CarrierElement { carrier, index } => ("an element read", carrier, index, false),
            Expression::ElementPrevious { carrier, index } => ("an element's previous value", carrier, index, false),
            Expression::ElementChanged { carrier, index } => ("an element's `changed()`", carrier, index, true),
            _ => return,
        };
        if visit.first {
            self.element_read(walk, &visit.origin, form, carrier, index, visit.recorded_type, want_bool);
        }
        walk.pending.push(WalkStep::Expression(index, visit.position));
    }

    /// The walk of a loop expression: the checks of its own form (on the first visit), then the
    /// steps of its operands and its body, which run inside it (`break` and `continue` look the loop
    /// up through `WalkPosition::enclosing_loop`).
    fn looping(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, kind: &Expression) {
        let (value_type, origin, position) = (visit.recorded_type, &visit.origin, visit.position);
        let inside = WalkPosition { conditional: true, enclosing_loop: Some(visit.id), ..position };
        let outside = walk.bound.current();
        match kind {
            Expression::While { condition: cond, .. } => {
                if visit.first {
                    self.carried(walk, *cond, &ValueType::Bool, "the condition of a `while`");
                    self.own(walk, origin, value_type, &ValueType::Unit);
                }
                walk.pending.push(WalkStep::Expression(*cond, position));
            }
            Expression::ForRange { local, low, high, .. } => {
                if visit.first {
                    self.own(walk, origin, value_type, &ValueType::Unit);
                    if let (Some(l), Some(h)) = (self.reader.type_of(*low), self.reader.type_of(*high)) {
                        if l != h || !l.is_integer() {
                            self.wrong(walk, origin.clone(), format!("the bounds of a `for` range must have one integer type, found {l} and {h}"));
                        } else if walk.owner.locals.types.get(*local as usize) != Some(l) {
                            self.wrong(walk, origin.clone(), format!("the variable of a `for` range must be a local of type {l}"));
                        }
                    }
                }
                walk.pending.extend([WalkStep::Expression(*low, position), WalkStep::Expression(*high, position), WalkStep::Bind(*local)]);
            }
            _ => {}
        }
        walk.pending.extend(kind.statements().iter().map(|&s| WalkStep::Statement(s, inside, false)));
        // The body's `let`s, and a range's variable, end with the loop.
        walk.pending.push(WalkStep::Restore(outside));
    }

    /// `panic(message)`: the message is a `str`; the form's own type is the one its position asks for.
    fn panic_form(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, message: ExpressionId, shown: Option<ExpressionId>) {
        self.want(walk, message, &ValueType::Text, "the message of a `panic`");
        walk.pending.push(WalkStep::Expression(message, visit.position));
        walk.pending.extend(shown.map(|shown| WalkStep::Expression(shown, visit.position)));
    }

    /// A `break`, with the value it carries.
    fn break_form(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, value: Option<ExpressionId>) {
        self.leave_loop(walk, &visit.origin, visit.position, value, true);
        walk.pending.extend(value.iter().map(|v| WalkStep::Expression(*v, visit.position)));
    }

    /// A `break` (`is_break`, with `value` when it carries one) or a `continue` at `origin`: it
    /// must sit in a loop, and a `break` value only out of a `loop`, of the type the loop gives.
    fn leave_loop(&mut self, walk: &CodeWalk, origin: &IrOrigin, position: WalkPosition, value: Option<ExpressionId>, is_break: bool) {
        let word = if is_break { "break" } else { "continue" };
        let Some(enclosing) = position.enclosing_loop else {
            self.wrong(walk, origin.clone(), format!("`{word}` outside a loop"));
            return;
        };
        if !is_break {
            return;
        }
        let loop_ty = self.reader.type_of(enclosing).cloned();
        match (self.reader.ir.expressions.get(enclosing.index()).map(|d| &d.kind), value, loop_ty) {
            (Some(Expression::Loop { .. }), Some(v), Some(value_type)) => self.want(walk, v, &value_type, "the value of a `break`"),
            (Some(Expression::Loop { .. }), None, Some(value_type)) if value_type != ValueType::Unit => {
                self.wrong(walk, origin.clone(), format!("`break` without a value out of a `loop` of type {value_type}"));
            }
            (Some(Expression::Loop { .. }), ..) => {}
            (_, Some(_), _) => self.wrong(walk, origin.clone(), "`break` with a value out of a loop that is not `loop`".to_string()),
            _ => {}
        }
    }

    /// A `return`: in a closure, with a value of the closure's result type; else in a function, with a value of the function's.
    fn return_form(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, value: Option<ExpressionId>) {
        let origin = &visit.origin;
        // a `return` inside a closure is the closure's own exit, of the closure's result type; anywhere else it leaves the function
        let result = match visit.position.closure {
            // an arm of a dispatch is the body of its leaf: its `return` gives the dispatch's value
            Some(arm) if matches!(self.reader.ir.expressions.get(arm.index()).map(|e| &e.kind), Some(Expression::Dispatch { .. })) => self.reader.type_of(arm).cloned(),
            Some(closure) => match self.reader.type_of(closure) {
                Some(ValueType::Fn(_, result)) => Some((**result).clone()),
                _ => None,
            },
            None if walk.owner.in_body => {
                self.wrong(walk, origin.clone(), "`return` outside a function".to_string());
                None
            }
            None => Some(walk.owner.result.clone()),
        };
        if let Some(result) = result {
            match value {
                Some(v) => self.want(walk, v, &result, "the value of a `return`"),
                None if result != ValueType::Unit => self.wrong(walk, origin.clone(), format!("`return` without a value in a function that returns {result}")),
                None => {}
            }
        }
        walk.pending.extend(value.iter().map(|v| WalkStep::Expression(*v, visit.position)));
    }

    /// A reference to a function of the arena: the function type of its parameters and result.
    fn function_reference(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, function: FunctionId) {
        if let Some(f) = self.reader.ir.functions.get(function.index()) {
            if visit.first {
                let want = ValueType::Fn(f.params.iter().map(|p| p.value_type.clone()).collect(), Box::new(f.return_type.clone()));
                self.own(walk, &visit.origin, visit.recorded_type, &want);
            }
        }
    }

    /// A call through a function value: the callee has a function type, the call its result type, and
    /// one argument of each parameter's type.
    fn call_value(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit, callee: ExpressionId, args: &[ExpressionId]) {
        if visit.first {
            match self.reader.type_of(callee) {
                Some(ValueType::Fn(params, return_type)) => {
                    self.own(walk, &visit.origin, visit.recorded_type, return_type);
                    if params.len() != args.len() {
                        self.wrong(walk, visit.origin.clone(), format!("calls a function value with {} args, it takes {}", args.len(), params.len()));
                    }
                    for (a, p) in args.iter().zip(params) {
                        self.want(walk, *a, p, "argument of a call through a function value");
                    }
                }
                Some(other) => self.wrong(walk, visit.origin.clone(), format!("the callee of a call through a value must have a function type, found {other}")),
                None => {}
            }
        }
        walk.pending.push(WalkStep::Expression(callee, visit.position));
        walk.pending.extend(args.iter().map(|a| WalkStep::Expression(*a, visit.position)));
    }

    /// A `limit` (`kind` "limit") or `ac_stim` site met at the expression `user`: placement in this
    /// position, range, and the distinct expressions that claim the site. A result is a named value
    /// read many times, which is one node with many parents: it counts once.
    fn site(&mut self, walk: &mut CodeWalk, user: ExpressionId, origin: &IrOrigin, kind: &str, site: u32, position: WalkPosition) {
        let count = if kind == "limit" { walk.owner.bounds.limits } else { walk.owner.bounds.stimulus_sites };
        if !walk.owner.analog && !(kind == "ac_stim" && walk.owner.value_input) {
            self.wrong(walk, origin.clone(), format!("{kind} outside the analog block of a body"));
        } else if position.closure.is_some() {
            self.wrong(walk, origin.clone(), format!("{kind} inside a closure"));
        }
        if site as usize >= count {
            self.wrong(walk, origin.clone(), format!("{kind} site {site} out of range ({count} sites)"));
            return;
        }
        // An `ac_stim` may stand under a condition: its terms in an arm not taken read no
        // stimulus. A `limit` under a condition says when it runs, through `enabled`; one at the
        // top has none (analog-structure, "Guarded core sites"). A site read at the top runs whatever
        // the conditions its result is read again under, so a read under one is judged at the end of the walk.
        if kind == "limit" && walk.owner.analog && position.closure.is_none() {
            // a site under a condition is written at the top of the block with an `enabled` that says when it is on
            if position.conditional && !walk.owner.bounds.limit_guards[site as usize] {
                self.wrong(walk, origin.clone(), format!("limit site {site} under an `if` or a short-circuit operator has no `enabled`"));
            }
        }
        let users = if kind == "limit" { &mut walk.limit_users } else { &mut walk.stimulus_users };
        if users.len() < count {
            users.resize(count, BTreeSet::new());
        }
        users[site as usize].insert(user);
    }
}
