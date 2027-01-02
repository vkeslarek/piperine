//! The five M1 device bodies, the functions they call and the divider design, built by hand
//! through `IrBuilder` exactly as `tests/e2e/twins/devices.msl` and `divider.msl` read, in source
//! order.

use piperine_ir::{
    Addend, BinaryOp, BodyId, BodyNode, BodySpec, Branch, BranchKind, Child, TypeConstant, ValueEnvironment, Expression,
    ExpressionId, FunctionId, BuildFunctionSpec, InstanceId, InstanceSpec, Ir, IrBuilder, Local, ValueMethod,
    NatureId, NodeRef, NodeRole, NodeSpec, Operator, IrOrigin, BodyParam, IrQuantity, QuantityRole, IrReal,
    AnalogSite, Statement, Terminal, UnaryOp, ValueType, IrTypeId, TypeData, TypeVariantData, TypeFieldsForm, ModelTypeKind, Derives,
    GenericInstance,
};

/// Expression construction at one source position; types follow the operator.
pub struct ExpressionBuilder<'b> {
    /// The builder every node is made through.
    pub builder: &'b mut IrBuilder,
    /// The source file every node is attributed to.
    pub file: &'static str,
    /// The source line the next node is attributed to.
    pub line: u32,
    /// The source column the next node is attributed to.
    pub column: u32,
}

impl<'b> ExpressionBuilder<'b> {
    /// A builder positioned at `file:line:column`.
    pub fn new(builder: &'b mut IrBuilder, file: &'static str, line: u32, column: u32) -> Self {
        ExpressionBuilder { builder, file, line, column }
    }

    /// A copy of `expression`, which holds no statement, for a second place that reads the same value: an expression has one
    /// parent.
    pub fn copy(builder: &mut IrBuilder, expression: ExpressionId) -> ExpressionId {
        let form = builder.expression_kind(expression).expect("an expression of the builder").clone();
        let (value_type, origin) = (builder.expression_type(expression).cloned().expect("typed"), builder.expression_origin(expression).cloned().expect("placed"));
        let operands: Vec<ExpressionId> = form.operands().into_iter().map(|operand| Self::copy(builder, operand)).collect();
        builder.expression(form.with_operands(&operands).unwrap_or(form), value_type, origin)
    }

    fn origin(&self) -> IrOrigin {
        IrOrigin { file: self.file.into(), line: self.line, column: self.column }
    }

    /// Moves the position the next nodes are attributed to.
    pub fn at(&mut self, line: u32, column: u32) -> &mut Self {
        self.line = line;
        self.column = column;
        self
    }

    /// A real literal.
    pub fn real(&mut self, v: f64) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Real(IrReal::new(v)), ValueType::F64, o)
    }

    /// A boolean literal.
    pub fn boolean(&mut self, v: bool) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Bool(v), ValueType::Bool, o)
    }

    /// The unit value.
    pub fn unit(&mut self) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Unit, ValueType::Unit, o)
    }

    /// The read of local `i`.
    pub fn local(&mut self, i: u32) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Local(i), ValueType::F64, o)
    }

    /// The read of parameter `i`.
    pub fn param(&mut self, i: u32) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Param(i), ValueType::F64, o)
    }

    /// A unary operation, `f64` for negation and `bool` otherwise.
    pub fn unary(&mut self, op: UnaryOp, expr: ExpressionId) -> ExpressionId {
        let o = self.origin();
        let ty = if op == UnaryOp::Neg { ValueType::F64 } else { ValueType::Bool };
        self.builder.expression(Expression::Unary { operator: op, expression: expr }, ty, o)
    }

    /// A binary operation, `f64` for arithmetic and `bool` otherwise.
    pub fn binary(&mut self, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId) -> ExpressionId {
        let o = self.origin();
        let ty = match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => ValueType::F64,
            _ => ValueType::Bool,
        };
        self.builder.expression(Expression::Binary { operator: op, left: lhs, right: rhs }, ty, o)
    }

    /// An `if` of `f64` arms.
    pub fn if_f64(&mut self, cond: ExpressionId, then: ExpressionId, otherwise: ExpressionId) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::If { condition: cond, then, otherwise }, ValueType::F64, o)
    }

    /// A block of statements with an optional value of type `ty`.
    pub fn block(&mut self, stmts: Vec<piperine_ir::StatementId>, value: Option<ExpressionId>, ty: ValueType) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Block { statements: stmts, value }, ty, o)
    }

    /// A call of `function`.
    pub fn call(&mut self, function: FunctionId, args: Vec<ExpressionId>) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Call { function, arguments: args }, ValueType::F64, o)
    }

    /// A math function applied to `arg`.
    pub fn math(&mut self, f: ValueMethod, arg: ExpressionId) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Method { method: f, receiver: arg, arguments: Vec::new() }, ValueType::F64, o)
    }

    /// A closure over the parameters `params` with body `body`.
    pub fn closure(&mut self, params: Vec<u32>, body: ExpressionId) -> ExpressionId {
        let o = self.origin();
        let ty = ValueType::Fn(vec![ValueType::F64; params.len()], Box::new(ValueType::F64));
        self.builder.expression(Expression::Closure { params, body }, ty, o)
    }

    /// The probe of the branch from `plus` to `minus`.
    pub fn probe(&mut self, plus: Terminal, minus: Terminal) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Probe { plus, minus }, ValueType::F64, o)
    }

    /// The read of an environment value.
    pub fn environment(&mut self, environment: ValueEnvironment) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Environment(environment), ValueType::F64, o)
    }

    /// A boolean environment read (`temperature_given`).
    pub fn environment_flag(&mut self, environment: ValueEnvironment) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Environment(environment), ValueType::Bool, o)
    }

    /// The variant `variant` of the enum `enumeration`, holding `fields`.
    pub fn variant(&mut self, enumeration: IrTypeId, variant: u32, fields: Vec<ExpressionId>) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::VariantOf { value_type: enumeration, variant, fields }, ValueType::Enum(enumeration), o)
    }

    /// An `if` whose arms have the type `ty`.
    pub fn choice(&mut self, cond: ExpressionId, then: ExpressionId, otherwise: ExpressionId, ty: ValueType) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::If { condition: cond, then, otherwise }, ty, o)
    }

    /// The read of local `i`, of the type `ty`.
    pub fn typed_local(&mut self, i: u32, ty: ValueType) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Local(i), ty, o)
    }

        /// A `$limit` call at `site` of `x` through `f`, with an optional seed.
    pub fn limit(&mut self, site: u32, x: ExpressionId, f: ExpressionId, seed: Option<ExpressionId>) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Limit { site, unlimited: x, limiter: f, seed }, ValueType::F64, o)
    }

    /// An AC stimulus at `site` of magnitude `mag` and optional `phase`.
    pub fn stimulus(&mut self, site: u32, mag: ExpressionId, phase: Option<ExpressionId>) -> ExpressionId {
        let o = self.origin();
        self.builder.expression(Expression::Stimulus { site, magnitude: mag, phase }, ValueType::F64, o)
    }
}

/// The hand-built library.
pub struct Devices;

impl Devices {
    const FILE: &'static str = "devices.msl";

    fn origin(line: u32, column: u32) -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line, column }
    }

    fn param(name: &str, default: Option<f64>, check: Option<ExpressionId>, line: u32) -> BodyParam {
        BodyParam {
            name: name.to_string(),
            value_type: ValueType::F64,
            default: default.map(|v| TypeConstant::Real(IrReal::new(v))),
            check,
            check_label: None,
            structure: Default::default(),
            source: Default::default(),
            origin: Self::origin(line, 5),
        }
    }

    fn port(name: &str, nature: NatureId, line: u32, column: u32) -> BodyNode {
        BodyNode { name: name.to_string(), nature, role: NodeRole::Port, initial_value: None, origin: Self::origin(line, column) }
    }

    /// `where <param> <op> 0.0` over param `index`.
    fn positive(b: &mut IrBuilder, op: BinaryOp, index: u32, line: u32, column: u32) -> ExpressionId {
        let mut e = ExpressionBuilder::new(b, Self::FILE, line, column);
        let p = e.param(index);
        let zero = e.real(0.0);
        e.binary(op, p, zero)
    }

    /// The `Electrical` nature of `std/carriers.msl`, added once per builder.
    pub fn electrical(b: &mut IrBuilder) -> NatureId {
        if let Some(id) = b.find_nature("Electrical") {
            return id;
        }
        let voltage = IrQuantity { name: "Voltage".into(), access: "v".into(), units: "V".into(), abstol: IrReal::new(1e-6) };
        let current = IrQuantity { name: "Current".into(), access: "i".into(), units: "A".into(), abstol: IrReal::new(1e-12) };
        b.nature("Electrical", voltage, Some(current))
    }

    /// The arena entry of `std::option::Option<f64>`, the instance of `enum Option<T> { None, Some(T) }` of `std/option.msl`,
    /// with the derives it holds at `f64` (H.8 rule 6: no `Eq`, `Ord` or `Hash`).
    pub fn option_of_f64(b: &mut IrBuilder) -> IrTypeId {
        let variants = vec![
            TypeVariantData { name: "None".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] },
            TypeVariantData { name: "Some".into(), discriminant: 1, form: TypeFieldsForm::Tuple, fields: vec![("0".into(), ValueType::F64)] },
        ];
        b.type_data(TypeData {
            name: "Option<f64>".into(),
            path: "std::option::Option<f64>".into(),
            origin: IrOrigin { file: "option.msl".into(), line: 1, column: 1 },
            kind: ModelTypeKind::Enum { tag_levels: 1, variants },
            derives: Derives { clone: true, copy: true, partial_eq: true, partial_ord: true, debug: true, repr: true, ..Derives::default() },
            instance: Some(GenericInstance { item: "Option".into(), arguments: vec!["f64".into()] }),
            repr: Default::default(),
        })
    }

    /// `std/option.msl`: `fn unwrap_or(self, d: T) -> T { if let Some(v) = self { v } else { d } }` at `T = f64`, the instance the
    /// elaborator gives a call of it. Locals: `self` 0, `d` 1, `v` 2.
    pub fn unwrap_or(b: &mut IrBuilder, option: IrTypeId) -> FunctionId {
        let name = "std::option::Option<T>.unwrap_or::<f64>";
        if let Some(id) = b.find_function(name) {
            return id;
        }
        let mut e = ExpressionBuilder::new(b, "option.msl", 1, 1);
        let receiver = e.typed_local(0, ValueType::Enum(option));
        let o = e.origin();
        let present = e.builder.expression(Expression::IsVariant { expression: receiver, variant: 1 }, ValueType::Bool, o.clone());
        let read = e.typed_local(0, ValueType::Enum(option));
        let payload = e.builder.expression(Expression::VariantField { expression: read, variant: 1, field: 0 }, ValueType::F64, o);
        let bind = e.builder.statement(Statement::Let { local: 2, initial_value: payload });
        let value = e.local(2);
        let then = e.block(vec![bind], Some(value), ValueType::F64);
        let otherwise = e.local(1);
        let body = e.if_f64(present, then, otherwise);
        let local = |name: &str, value_type: ValueType| Local { name: name.into(), value_type, mutable: false };
        let function = b.function(BuildFunctionSpec {
            name: name.into(),
            origin: IrOrigin { file: "option.msl".into(), line: 1, column: 1 },
            params: vec![local("self", ValueType::Enum(option)), local("d", ValueType::F64)],
            return_type: ValueType::F64,
            locals: vec![local("self", ValueType::Enum(option)), local("d", ValueType::F64), local("v", ValueType::F64)],
            body,
        });
        b.mark_instance(function, GenericInstance { item: "std::option::Option<T>.unwrap_or".into(), arguments: vec!["f64".into()] });
        function
    }

        /// `std/analog.msl`: `pub fn vt(t: f64) -> f64 { K_B * t / Q }`, constants folded.
    pub fn vt(b: &mut IrBuilder) -> FunctionId {
        if let Some(id) = b.find_function("vt") {
            return id;
        }
        let mut e = ExpressionBuilder::new(b, "analog.msl", 10, 24);
        let kb = e.real(1.380649e-23);
        let t = e.local(0);
        let num = e.binary(BinaryOp::Mul, kb, t);
        let q = e.real(1.602176634e-19);
        let body = e.binary(BinaryOp::Div, num, q);
        b.function(BuildFunctionSpec {
            name: "vt".into(),
            origin: IrOrigin { file: "analog.msl".into(), line: 10, column: 1 },
            params: vec![Local { name: "t".into(), value_type: ValueType::F64, mutable: false }],
            return_type: ValueType::F64,
            locals: vec![Local { name: "t".into(), value_type: ValueType::F64, mutable: false }],
            body,
        })
    }

    /// `std/analog.msl`: `pnjlim(new, old, nvt, vcrit)`. Locals 0..4 are the params; 4 and 5 the
    /// two `arg` lets.
    pub fn pnjlim(b: &mut IrBuilder) -> FunctionId {
        if let Some(id) = b.find_function("pnjlim") {
            return id;
        }
        let mut e = ExpressionBuilder::new(b, "analog.msl", 22, 8);
        let (new, old, nvt, vcrit) = (0u32, 1u32, 2u32, 3u32);
        // new > vcrit && (new - old).abs() > 2.0 * nvt
        let n = e.local(new);
        let vc = e.local(vcrit);
        let c1 = e.binary(BinaryOp::GreaterThan, n, vc);
        let n = e.local(new);
        let o = e.local(old);
        let diff = e.binary(BinaryOp::Sub, n, o);
        let abs = e.math(ValueMethod::Abs, diff);
        let two = e.real(2.0);
        let nv = e.local(nvt);
        let lim = e.binary(BinaryOp::Mul, two, nv);
        let c2 = e.binary(BinaryOp::GreaterThan, abs, lim);
        let cond = e.binary(BinaryOp::And, c1, c2);

        // old > 0.0
        e.at(23, 12);
        let o = e.local(old);
        let z = e.real(0.0);
        let old_pos = e.binary(BinaryOp::GreaterThan, o, z);
        // let arg = (new - old) / nvt;
        e.at(24, 17);
        let n = e.local(new);
        let o = e.local(old);
        let d = e.binary(BinaryOp::Sub, n, o);
        let nv = e.local(nvt);
        let arg_init = e.binary(BinaryOp::Div, d, nv);
        let let_arg = e.builder.statement(Statement::Let { local: 4, initial_value: arg_init });
        let mut e = ExpressionBuilder::new(e.builder, "analog.msl", 25, 17);
        // if arg > 0.0 { old + nvt * (2.0 + (arg - 2.0).ln()) } else { old - nvt * (2.0 + (2.0 - arg).ln()) }
        let a = e.local(4);
        let z = e.real(0.0);
        let arg_pos = e.binary(BinaryOp::GreaterThan, a, z);
        let o = e.local(old);
        let nv = e.local(nvt);
        let two = e.real(2.0);
        let a = e.local(4);
        let two2 = e.real(2.0);
        let am2 = e.binary(BinaryOp::Sub, a, two2);
        let ln = e.math(ValueMethod::Ln, am2);
        let inner = e.binary(BinaryOp::Add, two, ln);
        let scaled = e.binary(BinaryOp::Mul, nv, inner);
        let up = e.binary(BinaryOp::Add, o, scaled);
        let o = e.local(old);
        let nv = e.local(nvt);
        let two = e.real(2.0);
        let two2 = e.real(2.0);
        let a = e.local(4);
        let m = e.binary(BinaryOp::Sub, two2, a);
        let ln = e.math(ValueMethod::Ln, m);
        let inner = e.binary(BinaryOp::Add, two, ln);
        let scaled = e.binary(BinaryOp::Mul, nv, inner);
        let down = e.binary(BinaryOp::Sub, o, scaled);
        let by_arg = e.if_f64(arg_pos, up, down);
        let positive_branch = e.block(vec![let_arg], Some(by_arg), ValueType::F64);
        // else { nvt * (new / nvt).ln() }
        let nv = e.local(nvt);
        let n = e.local(new);
        let nv2 = e.local(nvt);
        let q = e.binary(BinaryOp::Div, n, nv2);
        let ln = e.math(ValueMethod::Ln, q);
        let nonpos_branch = e.binary(BinaryOp::Mul, nv, ln);
        let junction = e.if_f64(old_pos, positive_branch, nonpos_branch);

        // else if new < 0.0 { let arg = if old > 0.0 { -old - 1.0 } else { 2.0 * old - 1.0 }; if new < arg { arg } else { new } }
        e.at(27, 15);
        let n = e.local(new);
        let z = e.real(0.0);
        let new_neg = e.binary(BinaryOp::LessThan, n, z);
        e.at(28, 19);
        let o = e.local(old);
        let z = e.real(0.0);
        let old_pos = e.binary(BinaryOp::GreaterThan, o, z);
        let o = e.local(old);
        let neg = e.unary(UnaryOp::Neg, o);
        let one = e.real(1.0);
        let lhs = e.binary(BinaryOp::Sub, neg, one);
        let two = e.real(2.0);
        let o = e.local(old);
        let twice = e.binary(BinaryOp::Mul, two, o);
        let one = e.real(1.0);
        let rhs = e.binary(BinaryOp::Sub, twice, one);
        let arg_init = e.if_f64(old_pos, lhs, rhs);
        let let_arg = e.builder.statement(Statement::Let { local: 5, initial_value: arg_init });
        let mut e = ExpressionBuilder::new(e.builder, "analog.msl", 29, 12);
        let n = e.local(new);
        let a = e.local(5);
        let below = e.binary(BinaryOp::LessThan, n, a);
        let a = e.local(5);
        let n = e.local(new);
        let clamp = e.if_f64(below, a, n);
        let negative_branch = e.block(vec![let_arg], Some(clamp), ValueType::F64);
        let n = e.local(new);
        let tail = e.if_f64(new_neg, negative_branch, n);
        let body = e.if_f64(cond, junction, tail);
        let local = |name: &str| Local { name: name.to_string(), value_type: ValueType::F64, mutable: false };
        b.function(BuildFunctionSpec {
            name: "pnjlim".into(),
            origin: IrOrigin { file: "analog.msl".into(), line: 21, column: 1 },
            params: vec![local("new"), local("old"), local("nvt"), local("vcrit")],
            return_type: ValueType::F64,
            locals: vec![local("new"), local("old"), local("nvt"), local("vcrit"), local("arg"), local("arg")],
            body,
        })
    }

    /// `pub module Resistor(p, n) { r: f64 where r > 0.0 }` and `i(p, n) +> v(p, n) / r`.
    pub fn resistor(b: &mut IrBuilder) -> BodyId {
        let el = Self::electrical(b);
        let check = Self::positive(b, BinaryOp::GreaterThan, 0, 6, 17);
        let mut e = ExpressionBuilder::new(b, Self::FILE, 8, 32);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let r = e.param(0);
        let value = e.binary(BinaryOp::Div, v, r);
        let statement = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        b.body(BodySpec {
            name: "Resistor".into(),
            origin: Self::origin(5, 1),
            params: vec![Self::param("r", None, Some(check), 6)],
            nodes: vec![Self::port("p", el, 5, 21), Self::port("n", el, 5, 36)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![statement]),
            children: vec![],
        })
    }

    /// `i(p, n) +> ddt(c * v(p, n))`.
    pub fn capacitor(b: &mut IrBuilder) -> BodyId {
        let el = Self::electrical(b);
        let check = Self::positive(b, BinaryOp::GreaterEqual, 0, 12, 17);
        let mut e = ExpressionBuilder::new(b, Self::FILE, 14, 40);
        let c = e.param(0);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let value = e.binary(BinaryOp::Mul, c, v);
        let statement = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Ddt, negated: false, value }],
        });
        b.body(BodySpec {
            name: "Capacitor".into(),
            origin: Self::origin(11, 1),
            params: vec![Self::param("c", None, Some(check), 12)],
            nodes: vec![Self::port("p", el, 11, 22), Self::port("n", el, 11, 37)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![statement]),
            children: vec![],
        })
    }

    /// A source: `<q>(p, n) +> dc * source_scale() + ac_stim(ac)`.
    fn source(b: &mut IrBuilder, name: &str, line: u32, kind: BranchKind) -> BodyId {
        let el = Self::electrical(b);
        let column = 20;
        let mut e = ExpressionBuilder::new(b, Self::FILE, line + 4, 30);
        let dc = e.param(0);
        let scale = e.environment(ValueEnvironment::SourceScale);
        let scaled = e.binary(BinaryOp::Mul, dc, scale);
        let ac = e.param(1);
        let stimulus = e.stimulus(0, ac, None);
        let value = e.binary(BinaryOp::Add, scaled, stimulus);
        let quantity = if kind == BranchKind::Flow { QuantityRole::Flow } else { QuantityRole::Potential };
        let statement = b.statement(Statement::Contribute {
            branch: 0,
            quantity,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        b.body(BodySpec {
            name: name.to_string(),
            origin: Self::origin(line, 1),
            params: vec![
                Self::param("dc", Some(0.0), None, line + 1),
                Self::param("ac", Some(0.0), None, line + 2),
            ],
            nodes: vec![Self::port("p", el, line, column), Self::port("n", el, line, column + 15)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind }],
            limits: vec![],
            stimuli: vec![AnalogSite { name: "ac".into(), origin: Self::origin(line + 4, 62), enabled: None }],
            locals: vec![],
            analog: Some(vec![statement]),
            children: vec![],
        })
    }

    /// `v(p, n) +> dc * source_scale() + ac_stim(ac)`.
    pub fn voltage_source(b: &mut IrBuilder) -> BodyId {
        Self::source(b, "Vsource", 17, BranchKind::Potential)
    }

    /// `i(p, n) +> dc * source_scale() + ac_stim(ac)`.
    pub fn current_source(b: &mut IrBuilder) -> BodyId {
        Self::source(b, "Isource", 24, BranchKind::Flow)
    }

    /// The junction diode with its junction shunt. The contribution is two addends: the direct
    /// `id + gmin() * vd` and `ddt(cj0 * vd)`. Locals: nvt 0, vcrit 1, vd 2, id 3, new 4, old 5.
    pub fn diode(b: &mut IrBuilder) -> BodyId {
        let el = Self::electrical(b);
        let vt = Self::vt(b);
        let pnjlim = Self::pnjlim(b);
        let (is, n, cj0) = (0u32, 1u32, 2u32);
        let (nvt, vcrit, vd, id) = (0u32, 1u32, 2u32, 3u32);
        let checks = [
            Self::positive(b, BinaryOp::GreaterThan, is, 32, 17),
            Self::positive(b, BinaryOp::GreaterThan, n, 33, 17),
            Self::positive(b, BinaryOp::GreaterEqual, cj0, 34, 18),
        ];
        // let nvt = n * vt(temperature().unwrap_or(AMBIENT_TEMPERATURE)): `temperature()` is the `Option<f64>` the run gives,
        // `Some` of the temperature when it was given, and `unwrap_or` the call of the method `std` writes (C148)
        let option = Self::option_of_f64(b);
        let unwrap_or = Self::unwrap_or(b, option);
        let mut e = ExpressionBuilder::new(b, Self::FILE, 37, 17);
        let p = e.param(n);
        let given = e.environment_flag(ValueEnvironment::TemperatureGiven);
        let temperature = e.environment(ValueEnvironment::Temperature);
        let some = e.variant(option, 1, vec![temperature]);
        let none = e.variant(option, 0, vec![]);
        let read = e.choice(given, some, none, ValueType::Enum(option));
        let ambient = e.real(300.15);
        let kelvin = e.call(unwrap_or, vec![read, ambient]);
        let call = e.call(vt, vec![kelvin]);
        let init = e.binary(BinaryOp::Mul, p, call);
        let let_nvt = b.statement(Statement::Let { local: nvt, initial_value: init });
        // let vcrit = nvt * (nvt / (2.0_f64.sqrt() * is)).ln();
        let mut e = ExpressionBuilder::new(b, Self::FILE, 38, 17);
        let l = e.local(nvt);
        let l2 = e.local(nvt);
        let two = e.real(2.0);
        let root = e.math(ValueMethod::Sqrt, two);
        let p = e.param(is);
        let denom = e.binary(BinaryOp::Mul, root, p);
        let ratio = e.binary(BinaryOp::Div, l2, denom);
        let ln = e.math(ValueMethod::Ln, ratio);
        let init = e.binary(BinaryOp::Mul, l, ln);
        let let_vcrit = b.statement(Statement::Let { local: vcrit, initial_value: init });
        // let vd = limit(a, |new, old| pnjlim(new, old, nvt, vcrit), vcrit, b: k);
        let mut e = ExpressionBuilder::new(b, Self::FILE, 39, 28);
        let x = e.probe(Terminal::Node(0), Terminal::Node(1));
        let (a_new, a_old, a_nvt, a_vcrit) = (e.local(4), e.local(5), e.local(nvt), e.local(vcrit));
        let call = e.call(pnjlim, vec![a_new, a_old, a_nvt, a_vcrit]);
        let f = e.closure(vec![4, 5], call);
        let seed = e.local(vcrit);
        let init = e.limit(0, x, f, Some(seed));
        let let_vd = b.statement(Statement::Let { local: vd, initial_value: init });
        // let id = is * ((vd / nvt).exp() - 1.0);
        let mut e = ExpressionBuilder::new(b, Self::FILE, 40, 17);
        let p = e.param(is);
        let v = e.local(vd);
        let nv = e.local(nvt);
        let ratio = e.binary(BinaryOp::Div, v, nv);
        let expression_builder = e.math(ValueMethod::Exp, ratio);
        let one = e.real(1.0);
        let minus = e.binary(BinaryOp::Sub, expression_builder, one);
        let init = e.binary(BinaryOp::Mul, p, minus);
        let let_id = b.statement(Statement::Let { local: id, initial_value: init });
        // i(a, k) +> id + gmin() * vd + ddt(cj0 * vd);
        let mut e = ExpressionBuilder::new(b, Self::FILE, 41, 17);
        let i = e.local(id);
        let g = e.environment(ValueEnvironment::Gmin);
        let v = e.local(vd);
        let shunt = e.binary(BinaryOp::Mul, g, v);
        let direct = e.binary(BinaryOp::Add, i, shunt);
        let c = e.param(cj0);
        let v = e.local(vd);
        let charge = e.binary(BinaryOp::Mul, c, v);
        let contribute = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![
                Addend { operator: Operator::Direct, negated: false, value: direct },
                Addend { operator: Operator::Ddt, negated: false, value: charge },
            ],
        });
        let local = |name: &str| Local { name: name.to_string(), value_type: ValueType::F64, mutable: false };
        b.body(BodySpec {
            name: "Diode".into(),
            origin: Self::origin(31, 1),
            params: vec![
                Self::param("is", Some(1e-14), Some(checks[0]), 32),
                Self::param("n", Some(1.0), Some(checks[1]), 33),
                Self::param("cj0", Some(0.0), Some(checks[2]), 34),
            ],
            nodes: vec![Self::port("a", el, 31, 18), Self::port("k", el, 31, 33)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![AnalogSite { name: "vd".into(), origin: Self::origin(39, 17), enabled: None }],
            stimuli: vec![],
            locals: vec![local("nvt"), local("vcrit"), local("vd"), local("id"), local("new"), local("old")],
            analog: Some(vec![let_nvt, let_vcrit, let_vd, let_id, contribute]),
            children: vec![],
        })
    }

    /// The design that holds every M1 device body: `Resistor`, `Capacitor`, `Vsource`, `Isource`, `Diode`,
    /// with a resistor alone as the top.
    pub fn design_of_every_device() -> Ir {
        let mut b = IrBuilder::new();
        let resistor = Devices::resistor(&mut b);
        Devices::capacitor(&mut b);
        Devices::voltage_source(&mut b);
        Devices::current_source(&mut b);
        Devices::diode(&mut b);
        let top = Devices::alone(&mut b, resistor, "R", 1, vec![1000.0]);
        b.finish(top)
    }

    /// The body alone as the design: a top instance named after it, both ports on ground, the
    /// given param values. For the two-port devices only.
    pub fn alone(b: &mut IrBuilder, body: BodyId, name: &str, line: u32, params: Vec<f64>) -> InstanceId {
        b.instance(InstanceSpec {
            path: name.to_string(),
            name: name.to_string(),
            body,
            parent: None,
            nodes: vec![NodeRef::Ground, NodeRef::Ground],
            params: params.into_iter().map(|v| TypeConstant::Real(IrReal::new(v))).collect(),
            origin: Self::origin(line, 1),
        })
    }

    fn everything_origin() -> IrOrigin {
        IrOrigin { file: "all.msl".into(), line: 1, column: 1 }
    }

    /// A body that constructs every `Expression`, `Statement`, `Addend`, `Terminal` and `AnalogSite` variant the
    /// five devices leave out.
    pub fn everything(b: &mut IrBuilder) -> BodyId {
        let el = Self::electrical(b);
        let f64_local = |name: &str| Local { name: name.to_string(), value_type: ValueType::F64, mutable: false };
        // fn id(x: f64) -> f64 { x }
        let mut e = ExpressionBuilder::new(b, "all.msl", 2, 1);
        let x = e.local(0);
        let function = b.function(BuildFunctionSpec {
            name: "identity".into(),
            origin: Self::everything_origin(),
            params: vec![f64_local("x")],
            return_type: ValueType::F64,
            locals: vec![f64_local("x")],
            body: x,
        });
        let mut e = ExpressionBuilder::new(b, "all.msl", 3, 1);
        let one = e.real(1.0);
        let two = e.real(2.0);
        let sum = e.binary(BinaryOp::Add, one, two);
        let let_x = b.statement(Statement::Let { local: 0, initial_value: sum });
        let mut e = ExpressionBuilder::new(b, "all.msl", 4, 1);
        // a block with a let and a value, inside a statement
        let t = e.boolean(true);
        let not = e.unary(UnaryOp::Not, t);
        let unit = e.unit();
        let inner_let = e.local(0);
        let blk_let = e.builder.statement(Statement::Let { local: 1, initial_value: inner_let });
        let mut e = ExpressionBuilder::new(b, "all.msl", 5, 1);
        let y = e.local(1);
        let neg = e.unary(UnaryOp::Neg, y);
        let abs = e.math(ValueMethod::Abs, neg);
        let block = e.block(vec![blk_let], Some(abs), ValueType::F64);
        let block_stmt = b.statement(Statement::Expression(block));
        let unit_stmt = b.statement(Statement::Expression(unit));
        let mut e = ExpressionBuilder::new(b, "all.msl", 6, 1);
        let tt = e.boolean(true);
        let cond = e.binary(BinaryOp::Or, not, tt);
        let a1 = e.real(1.0);
        let a2 = e.real(2.0);
        let pick = e.if_f64(cond, a1, a2);
        let ln = e.math(ValueMethod::Ln, pick);
        let expression_builder = e.math(ValueMethod::Exp, ln);
        let sq = e.math(ValueMethod::Sqrt, expression_builder);
        let call_arg = e.local(0);
        let called = e.call(function, vec![call_arg]);
        let temp = e.environment(ValueEnvironment::Temperature);
        let probe = e.probe(Terminal::Node(0), Terminal::Ground);
        let seed = e.real(0.0);
        let body_local = e.local(2);
        let closure = e.closure(vec![2], body_local);
        let limited = e.limit(0, probe, closure, Some(seed));
        let mag = e.real(1.0);
        let phase = e.real(90.0);
        let stimulus = e.stimulus(0, mag, Some(phase));
        let s1 = e.binary(BinaryOp::Add, sq, called);
        let s2 = e.binary(BinaryOp::Add, s1, temp);
        let s3 = e.binary(BinaryOp::Add, s2, limited);
        let total = e.binary(BinaryOp::Add, s3, stimulus);
        let contribute = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Potential,
            addends: vec![Addend { operator: Operator::Ddt, negated: true, value: total }],
        });
        b.body(BodySpec {
            name: "Everything".into(),
            origin: Self::everything_origin(),
            params: vec![
                BodyParam {
                    name: "flag".into(),
                    value_type: ValueType::Bool,
                    default: Some(TypeConstant::Bool(true)),
                    check: None,
                    check_label: None,
                    structure: piperine_ir::ParamStructure::Whole,
                    source: Default::default(),
                    origin: Self::everything_origin(),
                },
            ],
            nodes: vec![
                BodyNode { name: "a".into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Self::everything_origin() },
                BodyNode { name: "s".into(), nature: el, role: NodeRole::Signal, initial_value: Some(IrReal::new(0.5)), origin: Self::everything_origin() },
            ],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Potential }],
            limits: vec![AnalogSite { name: "lim".into(), origin: Self::everything_origin(), enabled: None }],
            stimuli: vec![AnalogSite { name: "stim".into(), origin: Self::everything_origin(), enabled: None }],
            locals: vec![f64_local("x"), f64_local("y"), f64_local("t")],
            analog: Some(vec![let_x, block_stmt, unit_stmt, contribute]),
            children: vec![],
        })
    }

    fn child(name: &str, body: BodyId, nodes: Vec<Terminal>, params: Vec<(u32, f64)>, line: u32) -> Child {
        Child {
            name: name.to_string(),
            body,
            nodes,
            params: params.into_iter().map(|(i, v)| (i, TypeConstant::Real(IrReal::new(v)))).collect(),
            origin: IrOrigin { file: "divider.msl".into(), line, column: 5 },
        }
    }

    /// Twin of `tests/e2e/twins/divider.msl`: the top `Divider` with signals `vin` and `mid`, and
    /// `v1`, `r1`, `r2`. Paths `Divider`, `Divider.v1`, `Divider.r1`, `Divider.r2`, `Divider.vin`,
    /// `Divider.mid`.
    pub fn divider(b: &mut IrBuilder) -> InstanceId {
        let el = Self::electrical(b);
        let voltage_source = Self::voltage_source(b);
        let resistor = Self::resistor(b);
        let at = |line: u32, column: u32| IrOrigin { file: "divider.msl".into(), line, column };
        let signal = |name: &str, line: u32| BodyNode {
            name: name.to_string(),
            nature: el,
            role: NodeRole::Signal,
            initial_value: None,
            origin: at(line, 5),
        };
        let (vin, mid, gnd) = (Terminal::Node(0), Terminal::Node(1), Terminal::Ground);
        let body = b.body(BodySpec {
            name: "Divider".into(),
            origin: at(5, 1),
            params: vec![],
            nodes: vec![signal("vin", 6), signal("mid", 7)],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![
                Self::child("v1", voltage_source, vec![vin, gnd], vec![(0, 10.0)], 8),
                Self::child("r1", resistor, vec![vin, mid], vec![(0, 1000.0)], 9),
                Self::child("r2", resistor, vec![mid, gnd], vec![(0, 3000.0)], 10),
            ],
        });
        // Pre-order: the top instance is the next id, then its children. Its nodes are added
        // first because the top binds them.
        let top = b.next_instance_id();
        let node = |path: &str, line: u32| NodeSpec {
            path: path.to_string(),
            nature: el,
            declared_by: top,
            initial_value: None,
            origin: at(line, 5),
        };
        let n_vin = b.node(node("Divider.vin", 6));
        let n_mid = b.node(node("Divider.mid", 7));
        let top = b.instance(InstanceSpec {
            path: "Divider".into(),
            name: "Divider".into(),
            body,
            parent: None,
            nodes: vec![NodeRef::Node(n_vin), NodeRef::Node(n_mid)],
            params: vec![],
            origin: at(5, 1),
        });
        let real = |v: f64| TypeConstant::Real(IrReal::new(v));
        let placements = [
            ("v1", voltage_source, [NodeRef::Node(n_vin), NodeRef::Ground], vec![real(10.0), real(0.0)], 8),
            ("r1", resistor, [NodeRef::Node(n_vin), NodeRef::Node(n_mid)], vec![real(1000.0)], 9),
            ("r2", resistor, [NodeRef::Node(n_mid), NodeRef::Ground], vec![real(3000.0)], 10),
        ];
        for (name, body, nodes, params, line) in placements {
            b.instance(InstanceSpec {
                path: format!("Divider.{name}"),
                name: name.to_string(),
                body,
                parent: Some(top),
                nodes: nodes.to_vec(),
                params,
                origin: at(line, 5),
            });
        }
        top
    }
}
