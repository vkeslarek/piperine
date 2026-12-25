//! Scope: the tangent rule of `ddx` in the IR (§14.2.3): the tangent of a value by its shape, the
//! tangent statements beside the statements of a function, and the tangent function of a function called under `ddx`,
//! each built through `Differentiation` on a hand-built IR, checked, and evaluated by a reference evaluator against
//! its closed form.

use crate::machine::{Machine, Point, Value};
use crate::tangent_pass::{Program, TangentPass};
use piperine_ir::{
    BinaryOp, BodyNode, BodySpec, Branch, BranchKind, BuildFunctionSpec, Derives, Differentiation, EmitField, Expression, ExpressionId, FunctionId, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, IrTypeId, Local, MathFn,
    ModelTypeKind, NotDifferentiable, NodeRef, NodeRole, BodyParam, Place, Projection, SignalValues, Statement, StatementId, TypeConstant, TypeData, TypeFieldsForm, TypeVariantData, Terminal, ValueMethod, ValueType, Variable,
};
use piperine_ir_fixtures::devices::Devices;
use piperine_ir_fixtures::operators::Operators;

/// Writes the expressions of one test into a builder, each typed and placed at one origin.
pub(crate) struct Writer<'b> {
    pub(crate) builder: &'b mut IrBuilder,
    /// The locals and the body of the last function written, for a test that runs the body in the `analog` block.
    pub(crate) made: Option<(Vec<Local>, ExpressionId)>,
    /// Whether a function written keeps no code, its body being `made` alone.
    pub(crate) bodies_only: bool,
}

impl<'b> Writer<'b> {
    /// A writer over `builder`.
    pub(crate) fn new(builder: &'b mut IrBuilder) -> Self {
        Writer { builder, made: None, bodies_only: false }
    }

    /// Adds `kind` of type `value_type`.
    pub(crate) fn add(&mut self, kind: Expression, value_type: ValueType) -> ExpressionId {
        self.builder.expression(kind, value_type, Operators::at())
    }

    /// The `f64` literal `value`.
    pub(crate) fn real(&mut self, value: f64) -> ExpressionId {
        self.add(Expression::Real(IrReal::new(value)), ValueType::F64)
    }

    /// The `i32` literal `value`.
    pub(crate) fn integer(&mut self, value: i128) -> ExpressionId {
        self.add(Expression::Integer(value), ValueType::Integer(32))
    }

    /// The `u64` literal `value`, an index.
    pub(crate) fn index(&mut self, value: i128) -> ExpressionId {
        self.add(Expression::Integer(value), ValueType::UnsignedInteger(64))
    }

    /// The probe `v(a, gnd)`, the variable of every `ddx` here.
    pub(crate) fn variable(&mut self) -> ExpressionId {
        self.add(Expression::Probe { plus: Terminal::Node(0), minus: Terminal::Ground }, ValueType::F64)
    }

    /// The param `k`.
    pub(crate) fn gain(&mut self) -> ExpressionId {
        self.add(Expression::Param(0), ValueType::F64)
    }

    /// A read of local `index` of type `value_type`.
    pub(crate) fn local(&mut self, index: u32, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Local(index), value_type)
    }

    /// `left op right`: a `bool` for a comparison, else the type of `left`.
    pub(crate) fn binary(&mut self, operator: BinaryOp, left: ExpressionId, right: ExpressionId) -> ExpressionId {
        let value_type = match operator {
            BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual | BinaryOp::Eq | BinaryOp::Ne => ValueType::Bool,
            _ => self.builder.expression_type(left).cloned().unwrap_or(ValueType::F64),
        };
        self.add(Expression::Binary { operator, left, right }, value_type)
    }

    /// `if condition { then } else { otherwise }`, of the type of `then`.
    pub(crate) fn choice(&mut self, condition: ExpressionId, then: ExpressionId, otherwise: ExpressionId) -> ExpressionId {
        let value_type = self.builder.expression_type(then).cloned().unwrap_or(ValueType::F64);
        self.add(Expression::If { condition, then, otherwise }, value_type)
    }

    /// A tuple of `parts`.
    pub(crate) fn tuple(&mut self, parts: Vec<ExpressionId>) -> ExpressionId {
        let types = parts.iter().map(|part| self.builder.expression_type(*part).cloned().unwrap_or(ValueType::F64)).collect();
        self.add(Expression::Tuple(parts), ValueType::Tuple(types))
    }

    /// Field `index`, of type `value_type`, of a struct or a tuple.
    pub(crate) fn field(&mut self, expression: ExpressionId, index: u32, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Field { expression, index }, value_type)
    }

    /// The `f64` element of `expression` at `index`.
    pub(crate) fn element(&mut self, expression: ExpressionId, index: ExpressionId) -> ExpressionId {
        self.add(Expression::Index { expression, index }, ValueType::F64)
    }

    /// A call of `function`, whose result has type `value_type`.
    pub(crate) fn call(&mut self, function: FunctionId, arguments: Vec<ExpressionId>, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Call { function, arguments }, value_type)
    }

    /// A block of `statements` whose value is `value`.
    pub(crate) fn block(&mut self, statements: Vec<StatementId>, value: Option<ExpressionId>, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Block { statements, value }, value_type)
    }

    /// `let local = initial_value;`.
    pub(crate) fn bind(&mut self, local: u32, initial_value: ExpressionId) -> StatementId {
        self.builder.statement(Statement::Let { local, initial_value })
    }

    /// `local.path = value;`, or `local.path op= value;` with `operator`.
    pub(crate) fn assign(&mut self, local: u32, path: Vec<Projection>, operator: Option<BinaryOp>, value: ExpressionId) -> StatementId {
        self.builder.statement(Statement::Assign { place: Place { local, path }, operator, value })
    }

    /// The function `name` with the params `params` and the further locals `locals`, returning `return_type`.
    pub(crate) fn function(&mut self, name: &str, params: &[(&str, ValueType)], locals: &[(&str, ValueType, bool)], return_type: ValueType, body: ExpressionId) -> FunctionId {
        let params: Vec<Local> = params.iter().map(|(name, value_type)| Local { name: (*name).into(), value_type: value_type.clone(), mutable: false }).collect();
        let mut all = params.clone();
        all.extend(locals.iter().map(|(name, value_type, mutable)| Local { name: (*name).into(), value_type: value_type.clone(), mutable: *mutable }));
        self.made = Some((all.clone(), body));
        let body = if self.bodies_only { self.add(Expression::Loop { body: Vec::new() }, return_type.clone()) } else { body };
        self.builder.function(BuildFunctionSpec { name: name.into(), origin: Operators::at(), params, return_type, locals: all, body })
    }
}

/// The struct `Pair { a: f64, n: i32 }`, the enum `Shape { Dot, Disc(f64), Box(f64, i32) }` and `Option<f64>`, the enum
/// `std` declares (`enum Option<T> { None, Some(T) }`, H.4, C148), of the tests.
pub(crate) struct Types {
    pub(crate) pair: IrTypeId,
    pub(crate) shape: IrTypeId,
    pub(crate) option: IrTypeId,
}

impl Types {
    /// The three types, added to `builder`.
    pub(crate) fn new(builder: &mut IrBuilder) -> Self {
        let origin = Operators::at();
        let entry = |name: &str, kind: ModelTypeKind| TypeData { name: name.into(), path: name.into(), origin: origin.clone(), kind, derives: Derives::default(), instance: None, repr: Default::default() };
        let pair = builder.type_data(entry("Pair", ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields: vec![("a".into(), ValueType::F64), ("n".into(), ValueType::Integer(32))] }));
        let variant = |name: &str, discriminant: i128, fields: Vec<ValueType>| TypeVariantData {
            name: name.into(),
            discriminant,
            form: if fields.is_empty() { TypeFieldsForm::Unit } else { TypeFieldsForm::Tuple },
            fields: fields.into_iter().enumerate().map(|(k, field)| (k.to_string(), field)).collect(),
        };
        let variants = vec![variant("Dot", 0, vec![]), variant("Disc", 1, vec![ValueType::F64]), variant("Box", 2, vec![ValueType::F64, ValueType::Integer(32)])];
        let shape = builder.type_data(entry("Shape", ModelTypeKind::Enum { tag_levels: 2, variants }));
        let option = builder.type_data(entry("Option_f64", ModelTypeKind::Enum { tag_levels: 1, variants: vec![variant("None", 0, vec![]), variant("Some", 1, vec![ValueType::F64])] }));
        Types { pair, shape, option }
    }
}

/// One differentiation against `v(a, gnd)`, its design checked and its tangent evaluated.
pub(crate) struct Bench;

impl Bench {
    /// The point every tangent is read at: `v(a) = x`, `v(b) = 0.3`, `k = 1.5`.
    pub(crate) fn at(x: f64) -> Point {
        Point { abscissa: x, other: 0.3, factor: 1.5, flow: 0.0 }
    }

    /// `ddx(expression, variable)` as an expression of `builder` on its own, and the locals the pass bound for it; or why the pass
    /// refuses it.
    pub(crate) fn resolved(builder: &mut IrBuilder, expression: ExpressionId, variable: Variable) -> Result<(ExpressionId, Vec<Local>), NotDifferentiable> {
        let value_type = builder.expression_type(expression).cloned().expect("the value is in the builder");
        let derivative = Writer::new(builder).add(Expression::Ddx { value: expression, variable }, value_type);
        let code = Differentiation::of_value(builder, vec![], derivative, SignalValues::default())?;
        Ok((derivative, code.locals))
    }

    /// [`Bench::resolved`] against `v(a, gnd)`, of an expression with a derivative.
    pub(crate) fn tangent(builder: &mut IrBuilder, expression: ExpressionId) -> (ExpressionId, Vec<Local>) {
        Self::resolved(builder, expression, TangentPass::OWN).expect("differentiable")
    }

    /// The design whose `analog` block contributes `root` (an `f64`) or evaluates it (a composite), checked.
    pub(crate) fn finished(builder: IrBuilder, root: ExpressionId) -> Ir {
        Self::finished_in(builder, root, vec![], vec![])
    }

    /// The design whose `analog` block runs `prefix`, then contributes or evaluates `root`, with the locals `locals`.
    pub(crate) fn finished_in(builder: IrBuilder, root: ExpressionId, locals: Vec<Local>, prefix: Vec<StatementId>) -> Ir {
        let ir = Self::design(builder, root, locals, prefix);
        assert_eq!(ir.check(), vec![], "{ir}");
        ir
    }

    /// The design of `finished_in`, not checked.
    pub(crate) fn design(mut builder: IrBuilder, root: ExpressionId, locals: Vec<Local>, prefix: Vec<StatementId>) -> Ir {
        let el = Devices::electrical(&mut builder);
        let origin = Operators::at();
        let statement = if builder.expression_type(root) == Some(&ValueType::F64) { Operators::contribute(&mut builder, root) } else { builder.statement(Statement::Expression(root)) };
        let analog: Vec<StatementId> = prefix.into_iter().chain([statement]).collect();
        let k = BodyParam { name: "k".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.5))), check: None, check_label: None, structural: false, source: Default::default(), origin: origin.clone() };
        let node = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: origin.clone() };
        let body = builder.body(BodySpec {
            name: "Tangents".into(),
            origin: origin.clone(),
            params: vec![k],
            nodes: vec![node("a"), node("b")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals,
            analog: Some(analog),
            children: vec![],
        });
        let top = builder.instance(InstanceSpec { path: "Tangents".into(), name: "Tangents".into(), body, parent: None, nodes: vec![NodeRef::Ground, NodeRef::Ground], params: vec![TypeConstant::Real(IrReal::new(1.5))], origin });
        builder.finish(top)
    }

    /// The tangent of the expression `build` writes, evaluated at `v(a) = x`.
    pub(crate) fn value(x: f64, build: impl Fn(&mut IrBuilder) -> ExpressionId) -> Value {
        TangentPass::derivative(x, |b| Program { locals: vec![], statements: vec![], value: build(b) })
    }

    /// The value of the expression `build` writes at `v(a) = x`, not differentiated.
    pub(crate) fn plain_value(x: f64, build: impl FnOnce(&mut IrBuilder) -> ExpressionId) -> f64 {
        let mut builder = IrBuilder::new();
        let expression = build(&mut builder);
        let ir = Self::finished(builder, expression);
        Machine::new(&ir, Self::at(x)).value(expression).real()
    }

    /// The `f64` tangent of the expression `build` writes at `v(a) = x`, held to `closed` within a relative 1e-12.
    pub(crate) fn agrees(row: &str, x: f64, closed: f64, build: impl Fn(&mut IrBuilder) -> ExpressionId) {
        let actual = Self::value(x, build).real();
        let bound = 1e-12 * closed.abs().max(1.0);
        assert!((actual - closed).abs() <= bound, "{row}: tangent {actual}, closed form {closed}");
    }

    /// Whether the origin of every test is the fixture's.
    pub(crate) fn origin() -> IrOrigin {
        Operators::at()
    }
}

#[test]
fn eval08_ac2_e_reads_struct_tuple_array_enum_option() {
    let x = 0.7f64;
    // a struct written out: `Pair { a: x * x, n: 3 }.a` is 2x, and its tangent is a `Pair` whose `n` is the value's
    Bench::agrees("Pair { a: x*x, n: 3 }.a", x, 2.0 * x, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (p, q, n) = (s.variable(), s.variable(), s.integer(3));
        let square = s.binary(BinaryOp::Mul, p, q);
        let pair = s.add(Expression::StructOf { value_type: types.pair, fields: vec![square, n] }, ValueType::Struct(types.pair));
        s.field(pair, 0, ValueType::F64)
    });
    let whole = Bench::value(x, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (p, q, n) = (s.variable(), s.variable(), s.integer(3));
        let square = s.binary(BinaryOp::Mul, p, q);
        s.add(Expression::StructOf { value_type: types.pair, fields: vec![square, n] }, ValueType::Struct(types.pair))
    });
    assert_eq!(whole, Value::Parts(vec![Value::Real(2.0 * x), Value::Integer(3)]), "the tangent of a struct is a struct of the value's type");
    // a struct a function returns: `make(u) = Pair { a: u * u * u, n: 2 }`, `make(x).a` is 3x²
    Bench::agrees("make(x).a", x, 3.0 * x * x, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (u1, u2, u3, n) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.integer(2));
        let square = s.binary(BinaryOp::Mul, u1, u2);
        let cube = s.binary(BinaryOp::Mul, square, u3);
        let made = s.add(Expression::StructOf { value_type: types.pair, fields: vec![cube, n] }, ValueType::Struct(types.pair));
        let make = s.function("make", &[("u", ValueType::F64)], &[], ValueType::Struct(types.pair), made);
        let argument = s.variable();
        let call = s.call(make, vec![argument], ValueType::Struct(types.pair));
        s.field(call, 0, ValueType::F64)
    });
    // a struct that does not move with the leaf: `fixed().a * x` is `fixed().a`, 2
    Bench::agrees("fixed().a * x", x, 2.0, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (two, n) = (s.real(2.0), s.integer(1));
        let made = s.add(Expression::StructOf { value_type: types.pair, fields: vec![two, n] }, ValueType::Struct(types.pair));
        let fixed = s.function("fixed", &[], &[], ValueType::Struct(types.pair), made);
        let call = s.call(fixed, vec![], ValueType::Struct(types.pair));
        let a = s.field(call, 0, ValueType::F64);
        let argument = s.variable();
        s.binary(BinaryOp::Mul, a, argument)
    });
    // a tuple: `(x, x * k).1` is k; `split(u) = (u * u, u)`, `split(x).0 + split(x).1` is 2x + 1
    Bench::agrees("(x, x*k).1", x, 1.5, |b| {
        let mut s = Writer::new(b);
        let (p, q, k) = (s.variable(), s.variable(), s.gain());
        let scaled = s.binary(BinaryOp::Mul, q, k);
        let pair = s.tuple(vec![p, scaled]);
        s.field(pair, 1, ValueType::F64)
    });
    Bench::agrees("split(x).0 + split(x).1", x, 2.0 * x + 1.0, |b| {
        let mut s = Writer::new(b);
        let (u1, u2, u3) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u1, u2);
        let made = s.tuple(vec![square, u3]);
        let pair = ValueType::Tuple(vec![ValueType::F64, ValueType::F64]);
        let split = s.function("split", &[("u", ValueType::F64)], &[], pair.clone(), made);
        let (p, q) = (s.variable(), s.variable());
        let (first, second) = (s.call(split, vec![p], pair.clone()), s.call(split, vec![q], pair));
        let (first, second) = (s.field(first, 0, ValueType::F64), s.field(second, 1, ValueType::F64));
        s.binary(BinaryOp::Add, first, second)
    });
    // an array: `[x, x * x, k][1]` is 2x, `[x; 3][2]` is 1, and `powers(u) = [1, u, u * u]` read at the index
    // `1 + 1`, computed in the run, is 2x
    Bench::agrees("[x, x*x, k][1]", x, 2.0 * x, |b| {
        let mut s = Writer::new(b);
        let (p, q, r, k, one) = (s.variable(), s.variable(), s.variable(), s.gain(), s.index(1));
        let square = s.binary(BinaryOp::Mul, q, r);
        let array = s.add(Expression::Array(vec![p, square, k]), ValueType::Array(Box::new(ValueType::F64), 3));
        s.element(array, one)
    });
    Bench::agrees("[x; 3][2]", x, 1.0, |b| {
        let mut s = Writer::new(b);
        let (p, two) = (s.variable(), s.index(2));
        let array = s.add(Expression::ArrayRepeat { element: p, count: 3 }, ValueType::Array(Box::new(ValueType::F64), 3));
        s.element(array, two)
    });
    Bench::agrees("powers(x)[1 + 1]", x, 2.0 * x, |b| {
        let mut s = Writer::new(b);
        let (one, u1, u2, u3) = (s.real(1.0), s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u2, u3);
        let array_type = ValueType::Array(Box::new(ValueType::F64), 3);
        let made = s.add(Expression::Array(vec![one, u1, square]), array_type.clone());
        let powers = s.function("powers", &[("u", ValueType::F64)], &[], array_type.clone(), made);
        let argument = s.variable();
        let call = s.call(powers, vec![argument], array_type);
        let (i, j) = (s.index(1), s.index(1));
        let at = s.binary(BinaryOp::Add, i, j);
        s.element(call, at)
    });
    // an enum: `choose(u) = if u > 0 { Disc(u * u) } else { Dot }`; the field of `Disc` is 2x, and the tangent of
    // `choose(x)` is in the value's variant: `Disc(2x)` above 0, `Dot` below
    let choose = |b: &mut IrBuilder| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let shape = ValueType::Enum(types.shape);
        let (u, zero, u1, u2) = (s.local(0, ValueType::F64), s.real(0.0), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let positive = s.binary(BinaryOp::GreaterThan, u, zero);
        let square = s.binary(BinaryOp::Mul, u1, u2);
        let disc = s.add(Expression::VariantOf { value_type: types.shape, variant: 1, fields: vec![square] }, shape.clone());
        let dot = s.add(Expression::VariantOf { value_type: types.shape, variant: 0, fields: vec![] }, shape.clone());
        let body = s.choice(positive, disc, dot);
        let function = s.function("choose", &[("u", ValueType::F64)], &[], shape.clone(), body);
        let argument = s.variable();
        s.call(function, vec![argument], shape)
    };
    Bench::agrees("choose(x).Disc.0", x, 2.0 * x, |b| {
        let chosen = choose(b);
        b.expression(Expression::VariantField { expression: chosen, variant: 1, field: 0 }, ValueType::F64, Bench::origin())
    });
    assert_eq!(Bench::value(x, choose), Value::Variant(1, vec![Value::Real(2.0 * x)]), "the tangent of an enum is in the value's variant");
    assert_eq!(Bench::value(-x, choose), Value::Variant(0, vec![]), "the tangent of an enum is in the value's variant");
    Bench::agrees("Box(x * k, 4).0", x, 1.5, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (p, k, four) = (s.variable(), s.gain(), s.integer(4));
        let scaled = s.binary(BinaryOp::Mul, p, k);
        let boxed = s.add(Expression::VariantOf { value_type: types.shape, variant: 2, fields: vec![scaled, four] }, ValueType::Enum(types.shape));
        s.add(Expression::VariantField { expression: boxed, variant: 2, field: 0 }, ValueType::F64)
    });
    // an `Option`: `Some(x * x)` unwrapped is 2x; `root(u) = if u > 0 { Some(sqrt(u)) } else { None }` has the
    // tangent `Some(1 / (2 sqrt x))` where it is `Some`
    Bench::agrees("Some(x*x).unwrap()", x, 2.0 * x, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (p, q) = (s.variable(), s.variable());
        let square = s.binary(BinaryOp::Mul, p, q);
        let option = s.add(Expression::VariantOf { value_type: types.option, variant: 1, fields: vec![square] }, ValueType::Enum(types.option));
        s.add(Expression::Unwrap { expression: option, variant: 1, field: 0, message: "called `Option::unwrap()` on a `None` value".into() }, ValueType::F64)
    });
    let root = |b: &mut IrBuilder| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let option = ValueType::Enum(types.option);
        let (u, zero, v) = (s.local(0, ValueType::F64), s.real(0.0), s.local(0, ValueType::F64));
        let positive = s.binary(BinaryOp::GreaterThan, u, zero);
        let root = s.add(Expression::Math { function: MathFn::Sqrt, arguments: vec![v] }, ValueType::F64);
        let some = s.add(Expression::VariantOf { value_type: types.option, variant: 1, fields: vec![root] }, option.clone());
        let none = s.add(Expression::VariantOf { value_type: types.option, variant: 0, fields: vec![] }, option.clone());
        let chosen = s.choice(positive, some, none);
        let function = s.function("root", &[("u", ValueType::F64)], &[], option.clone(), chosen);
        let argument = s.variable();
        s.call(function, vec![argument], option)
    };
    // re-pinned by T250 (C148): an `Option` is the arena enum, so its tangent is the variant `Some` (1) of the tangent payload
    assert_eq!(Bench::value(x, root), Value::Variant(1, vec![Value::Real(0.5 / x.sqrt())]), "the tangent of an Option is Some where the value is");
    // a function that returns no `f64` is constant: `if positive(x) { x * x } else { -x }` is 2x, and
    // `count(x) as f64 * x`, `count` an `i32`, is 3
    Bench::agrees("if positive(x) { x*x } else { -x }", x, 2.0 * x, |b| {
        let mut s = Writer::new(b);
        let (u, zero) = (s.local(0, ValueType::F64), s.real(0.0));
        let test = s.binary(BinaryOp::GreaterThan, u, zero);
        let positive = s.function("positive", &[("u", ValueType::F64)], &[], ValueType::Bool, test);
        let argument = s.variable();
        let condition = s.call(positive, vec![argument], ValueType::Bool);
        let (p, q, r) = (s.variable(), s.variable(), s.variable());
        let square = s.binary(BinaryOp::Mul, p, q);
        let negative = s.add(Expression::Unary { operator: piperine_ir::UnaryOp::Neg, expression: r }, ValueType::F64);
        s.choice(condition, square, negative)
    });
    Bench::agrees("count(x) as f64 * x", x, 3.0, |b| {
        let mut s = Writer::new(b);
        let three = s.integer(3);
        let count = s.function("count", &[("u", ValueType::F64)], &[], ValueType::Integer(32), three);
        let argument = s.variable();
        let counted = s.call(count, vec![argument], ValueType::Integer(32));
        let real = s.add(Expression::Cast { expression: counted, to: ValueType::F64 }, ValueType::F64);
        let p = s.variable();
        s.binary(BinaryOp::Mul, real, p)
    });
}

/// The functions whose bodies run statements and control flow, each of one `f64` param `u`, written into one builder.
pub(crate) struct Bodies;

impl Bodies {
    /// `power(u) { let mut r = 1.0; let mut n = 0; while n < 3 { r = r * u; n = n + 1; } r }`: u³.
    pub(crate) fn power(s: &mut Writer<'_>) -> FunctionId {
        let (one, zero) = (s.real(1.0), s.integer(0));
        let (bind_r, bind_n) = (s.bind(1, one), s.bind(2, zero));
        let (n, three) = (s.local(2, ValueType::Integer(32)), s.integer(3));
        let condition = s.binary(BinaryOp::LessThan, n, three);
        let (r, u) = (s.local(1, ValueType::F64), s.local(0, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, r, u);
        let grow = s.assign(1, vec![], None, product);
        let (n, step) = (s.local(2, ValueType::Integer(32)), s.integer(1));
        let next = s.binary(BinaryOp::Add, n, step);
        let count = s.assign(2, vec![], None, next);
        let looped = s.add(Expression::While { condition, body: vec![grow, count] }, ValueType::Unit);
        let run = s.builder.statement(Statement::Expression(looped));
        let r = s.local(1, ValueType::F64);
        let body = s.block(vec![bind_r, bind_n, run], Some(r), ValueType::F64);
        s.function("power", &[("u", ValueType::F64)], &[("r", ValueType::F64, true), ("n", ValueType::Integer(32), true)], ValueType::F64, body)
    }

    /// `grow(u) { let mut r = u; loop { if r > 4 { break r * 2 } r = r * u; } }`: 2u⁴ for u in (√2, 4^(1/3)).
    pub(crate) fn grow(s: &mut Writer<'_>) -> FunctionId {
        let u = s.local(0, ValueType::F64);
        let bind_r = s.bind(1, u);
        let (r, four) = (s.local(1, ValueType::F64), s.real(4.0));
        let over = s.binary(BinaryOp::GreaterThan, r, four);
        let (r, two) = (s.local(1, ValueType::F64), s.real(2.0));
        let doubled = s.binary(BinaryOp::Mul, r, two);
        let leave = s.add(Expression::Break(Some(doubled)), ValueType::Unit);
        let unit = s.add(Expression::Unit, ValueType::Unit);
        let test = s.add(Expression::If { condition: over, then: leave, otherwise: unit }, ValueType::Unit);
        let test = s.builder.statement(Statement::Expression(test));
        let (r, u) = (s.local(1, ValueType::F64), s.local(0, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, r, u);
        let step = s.assign(1, vec![], None, product);
        let looped = s.add(Expression::Loop { body: vec![test, step] }, ValueType::F64);
        let body = s.block(vec![bind_r], Some(looped), ValueType::F64);
        s.function("grow", &[("u", ValueType::F64)], &[("r", ValueType::F64, true)], ValueType::F64, body)
    }

    /// `skip(u) { let mut r = 0.0; for i in 0..4 { if i == 1 { continue } r = r + u * u; } r }`: 3u².
    pub(crate) fn skip(s: &mut Writer<'_>) -> FunctionId {
        let zero = s.real(0.0);
        let bind_r = s.bind(1, zero);
        let (i, one) = (s.local(2, ValueType::Integer(32)), s.integer(1));
        let first = s.binary(BinaryOp::Eq, i, one);
        let next = s.add(Expression::Continue, ValueType::Unit);
        let unit = s.add(Expression::Unit, ValueType::Unit);
        let test = s.add(Expression::If { condition: first, then: next, otherwise: unit }, ValueType::Unit);
        let test = s.builder.statement(Statement::Expression(test));
        let (r, u, v) = (s.local(1, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u, v);
        let sum = s.binary(BinaryOp::Add, r, square);
        let add = s.assign(1, vec![], None, sum);
        let (low, high) = (s.integer(0), s.integer(4));
        let looped = s.add(Expression::ForRange { local: 2, low, high, inclusive: false, reverse: false, body: vec![test, add] }, ValueType::Unit);
        let run = s.builder.statement(Statement::Expression(looped));
        let r = s.local(1, ValueType::F64);
        let body = s.block(vec![bind_r, run], Some(r), ValueType::F64);
        s.function("skip", &[("u", ValueType::F64)], &[("r", ValueType::F64, true), ("i", ValueType::Integer(32), false)], ValueType::F64, body)
    }

    /// `clip(u) { if u > 1 { return u * u } u * 3 }`: u² above 1, 3u below.
    pub(crate) fn clip(s: &mut Writer<'_>) -> FunctionId {
        let (u, one) = (s.local(0, ValueType::F64), s.real(1.0));
        let over = s.binary(BinaryOp::GreaterThan, u, one);
        let (u, v) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u, v);
        let early = s.add(Expression::Return(Some(square)), ValueType::Unit);
        let unit = s.add(Expression::Unit, ValueType::Unit);
        let test = s.add(Expression::If { condition: over, then: early, otherwise: unit }, ValueType::Unit);
        let test = s.builder.statement(Statement::Expression(test));
        let (u, three) = (s.local(0, ValueType::F64), s.real(3.0));
        let tripled = s.binary(BinaryOp::Mul, u, three);
        let body = s.block(vec![test], Some(tripled), ValueType::F64);
        s.function("clip", &[("u", ValueType::F64)], &[], ValueType::F64, body)
    }

    /// `unpack(u) { let (a, b) = (u * u, u); a * b }`, the pattern `let` as the IR holds it: u³.
    pub(crate) fn unpack(s: &mut Writer<'_>) -> FunctionId {
        let pair = ValueType::Tuple(vec![ValueType::F64, ValueType::F64]);
        let (u, v, w) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u, v);
        let made = s.tuple(vec![square, w]);
        let bind_pair = s.bind(1, made);
        let (whole, again) = (s.local(1, pair.clone()), s.local(1, pair.clone()));
        let (first, second) = (s.field(whole, 0, ValueType::F64), s.field(again, 1, ValueType::F64));
        let (bind_a, bind_b) = (s.bind(2, first), s.bind(3, second));
        let (a, b) = (s.local(2, ValueType::F64), s.local(3, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, a, b);
        let body = s.block(vec![bind_pair, bind_a, bind_b], Some(product), ValueType::F64);
        s.function("unpack", &[("u", ValueType::F64)], &[("pair", pair, false), ("a", ValueType::F64, false), ("b", ValueType::F64, false)], ValueType::F64, body)
    }

    /// `maybe(u) { let o = if u > 0 { Some(u * u) } else { None }; if let Some(v) = o { v * u } else { 0 } }`, the
    /// `if let` as the IR holds it: u³ above 0.
    pub(crate) fn maybe(s: &mut Writer<'_>, types: &Types) -> FunctionId {
        let option = ValueType::Enum(types.option);
        let (u, zero, v, w) = (s.local(0, ValueType::F64), s.real(0.0), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let positive = s.binary(BinaryOp::GreaterThan, u, zero);
        let square = s.binary(BinaryOp::Mul, v, w);
        let some = s.add(Expression::VariantOf { value_type: types.option, variant: 1, fields: vec![square] }, option.clone());
        let none = s.add(Expression::VariantOf { value_type: types.option, variant: 0, fields: vec![] }, option.clone());
        let built = s.choice(positive, some, none);
        let bind_o = s.bind(1, built);
        let o = s.local(1, option.clone());
        let is = s.add(Expression::IsVariant { expression: o, variant: 1 }, ValueType::Bool);
        let o = s.local(1, option.clone());
        let payload = s.add(Expression::VariantField { expression: o, variant: 1, field: 0 }, ValueType::F64);
        let bind_v = s.bind(2, payload);
        let (v, u) = (s.local(2, ValueType::F64), s.local(0, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, v, u);
        let arm = s.block(vec![bind_v], Some(product), ValueType::F64);
        let none = s.real(0.0);
        let chosen = s.choice(is, arm, none);
        let body = s.block(vec![bind_o], Some(chosen), ValueType::F64);
        s.function("maybe", &[("u", ValueType::F64)], &[("o", option, false), ("v", ValueType::F64, false)], ValueType::F64, body)
    }

    /// `fields(u) { let mut s = Pair { a: u, n: 1 }; s.a = s.a * u; s.a += u; s.n = 5; s.a * s.n as f64 }`: 5(u² + u).
    pub(crate) fn fields(s: &mut Writer<'_>, types: &Types) -> FunctionId {
        let pair = ValueType::Struct(types.pair);
        let (u, one) = (s.local(0, ValueType::F64), s.integer(1));
        let made = s.add(Expression::StructOf { value_type: types.pair, fields: vec![u, one] }, pair.clone());
        let bind_s = s.bind(1, made);
        let held = s.local(1, pair.clone());
        let (a, u) = (s.field(held, 0, ValueType::F64), s.local(0, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, a, u);
        let scale = s.assign(1, vec![Projection::Field(0)], None, product);
        let u = s.local(0, ValueType::F64);
        let add = s.assign(1, vec![Projection::Field(0)], Some(BinaryOp::Add), u);
        let five = s.integer(5);
        let count = s.assign(1, vec![Projection::Field(1)], None, five);
        let (held, again) = (s.local(1, pair.clone()), s.local(1, pair.clone()));
        let (a, n) = (s.field(held, 0, ValueType::F64), s.field(again, 1, ValueType::Integer(32)));
        let n = s.add(Expression::Cast { expression: n, to: ValueType::F64 }, ValueType::F64);
        let product = s.binary(BinaryOp::Mul, a, n);
        let body = s.block(vec![bind_s, scale, add, count], Some(product), ValueType::F64);
        s.function("fields", &[("u", ValueType::F64)], &[("s", pair, true)], ValueType::F64, body)
    }

    /// `elements(u) { let mut a = [u, 0.0]; a[1] = a[0] * u; a[1] *= u; a[1] }`: u³.
    pub(crate) fn elements(s: &mut Writer<'_>) -> FunctionId {
        let array = ValueType::Array(Box::new(ValueType::F64), 2);
        let (u, zero) = (s.local(0, ValueType::F64), s.real(0.0));
        let made = s.add(Expression::Array(vec![u, zero]), array.clone());
        let bind_a = s.bind(1, made);
        let (held, first) = (s.local(1, array.clone()), s.index(0));
        let (read, u) = (s.element(held, first), s.local(0, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, read, u);
        let second = s.index(1);
        let set = s.assign(1, vec![Projection::Index(second)], None, product);
        let (u, second) = (s.local(0, ValueType::F64), s.index(1));
        let scale = s.assign(1, vec![Projection::Index(second)], Some(BinaryOp::Mul), u);
        let (held, second) = (s.local(1, array.clone()), s.index(1));
        let read = s.element(held, second);
        let body = s.block(vec![bind_a, set, scale], Some(read), ValueType::F64);
        s.function("elements", &[("u", ValueType::F64)], &[("a", array, true)], ValueType::F64, body)
    }

    /// `compound(u) { let mut y = u; y += { y *= 3.0; y }; y }`: u + 3u, the old value read before the right operand writes it.
    fn compound(s: &mut Writer<'_>) -> FunctionId {
        let u = s.local(0, ValueType::F64);
        let bind_y = s.bind(1, u);
        let three = s.real(3.0);
        let scale = s.assign(1, vec![], Some(BinaryOp::Mul), three);
        let y = s.local(1, ValueType::F64);
        let right = s.block(vec![scale], Some(y), ValueType::F64);
        let add = s.assign(1, vec![], Some(BinaryOp::Add), right);
        let y = s.local(1, ValueType::F64);
        let body = s.block(vec![bind_y, add], Some(y), ValueType::F64);
        s.function("compound", &[("u", ValueType::F64)], &[("y", ValueType::F64, true)], ValueType::F64, body)
    }

    /// `moving(u) { let mut a = [u, 1.0]; let mut i = 0; a[i] += { i = 1; u * 5.0 }; a[0] * 100.0 + a[1] }`: 600u + 1, the place
    /// found once, before the right operand moves its index.
    fn moving(s: &mut Writer<'_>) -> FunctionId {
        let (array, index) = (ValueType::Array(Box::new(ValueType::F64), 2), ValueType::UnsignedInteger(64));
        let (u, one) = (s.local(0, ValueType::F64), s.real(1.0));
        let made = s.add(Expression::Array(vec![u, one]), array.clone());
        let first = s.index(0);
        let (bind_a, bind_i) = (s.bind(1, made), s.bind(2, first));
        let second = s.index(1);
        let step = s.assign(2, vec![], None, second);
        let (u, five) = (s.local(0, ValueType::F64), s.real(5.0));
        let product = s.binary(BinaryOp::Mul, u, five);
        let right = s.block(vec![step], Some(product), ValueType::F64);
        let i = s.local(2, index.clone());
        let add = s.assign(1, vec![Projection::Index(i)], Some(BinaryOp::Add), right);
        let (held, first, hundred) = (s.local(1, array.clone()), s.index(0), s.real(100.0));
        let left = s.element(held, first);
        let left = s.binary(BinaryOp::Mul, left, hundred);
        let (held, second) = (s.local(1, array.clone()), s.index(1));
        let right = s.element(held, second);
        let sum = s.binary(BinaryOp::Add, left, right);
        let body = s.block(vec![bind_a, bind_i, add], Some(sum), ValueType::F64);
        s.function("moving", &[("u", ValueType::F64)], &[("a", array, true), ("i", index, true)], ValueType::F64, body)
    }

    /// `placed(u) { let mut a = [0.0, 0.0]; let mut w = u; a[{ w *= 3.0; 0 }] = w; a[0] }`: u, the value of a plain assignment read
    /// before its place writes.
    fn placed(s: &mut Writer<'_>) -> FunctionId {
        let array = ValueType::Array(Box::new(ValueType::F64), 2);
        let (left, right, u) = (s.real(0.0), s.real(0.0), s.local(0, ValueType::F64));
        let made = s.add(Expression::Array(vec![left, right]), array.clone());
        let (bind_a, bind_w) = (s.bind(1, made), s.bind(2, u));
        let three = s.real(3.0);
        let scale = s.assign(2, vec![], Some(BinaryOp::Mul), three);
        let first = s.index(0);
        let index = s.block(vec![scale], Some(first), ValueType::UnsignedInteger(64));
        let w = s.local(2, ValueType::F64);
        let set = s.assign(1, vec![Projection::Index(index)], None, w);
        let (held, first) = (s.local(1, array.clone()), s.index(0));
        let read = s.element(held, first);
        let body = s.block(vec![bind_a, bind_w, set], Some(read), ValueType::F64);
        s.function("placed", &[("u", ValueType::F64)], &[("a", array, true), ("w", ValueType::F64, true)], ValueType::F64, body)
    }
}

#[test]
fn sm05_ac1_ddx_taken_through_fn_whose_body_has() {
    // each row: the function, the point, the closed form of d f(x) / dx there
    type Make = fn(&mut Writer<'_>, &Types) -> FunctionId;
    let rows: Vec<(&str, Make, f64, f64)> = vec![
        ("a while", |s, _| Bodies::power(s), 0.7, 3.0 * 0.49),
        ("a loop and a break with a value", |s, _| Bodies::grow(s), 1.5, 8.0 * 1.5f64.powi(3)),
        ("a for and a continue", |s, _| Bodies::skip(s), 0.7, 6.0 * 0.7),
        ("an early return, taken (2 x = 4, where the other branch gives 3)", |s, _| Bodies::clip(s), 2.0, 4.0),
        ("an early return, not taken", |s, _| Bodies::clip(s), 0.7, 3.0),
        ("a pattern let", |s, _| Bodies::unpack(s), 0.7, 3.0 * 0.49),
        ("an if let, Some", Bodies::maybe, 0.7, 3.0 * 0.49),
        ("an if let, None", Bodies::maybe, -0.7, 0.0),
        ("a field assignment", Bodies::fields, 0.7, 5.0 * (2.0 * 0.7 + 1.0)),
        ("an element assignment", |s, _| Bodies::elements(s), 0.7, 3.0 * 0.49),
        ("a compound assignment whose right operand writes the local", |s, _| Bodies::compound(s), 0.7, 4.0),
        ("a compound assignment whose right operand moves its index", |s, _| Bodies::moving(s), 0.7, 600.0),
        ("a plain assignment whose place writes what the value reads", |s, _| Bodies::placed(s), 0.7, 1.0),
    ];
    for (row, make, x, closed) in rows {
        Bench::agrees(row, x, closed, |b| {
            let types = Types::new(b);
            let mut s = Writer::new(b);
            let function = make(&mut s, &types);
            let argument = s.variable();
            s.call(function, vec![argument], ValueType::F64)
        });
    }
}


/// The functions of the tangent function tests.
struct Callees;

impl Callees {
    /// `f(u, w) = { let t = u * u; t * w }`.
    fn product(s: &mut Writer<'_>) -> FunctionId {
        let (u, v) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u, v);
        let bind = s.bind(2, square);
        let (t, w) = (s.local(2, ValueType::F64), s.local(1, ValueType::F64));
        let value = s.binary(BinaryOp::Mul, t, w);
        let body = s.block(vec![bind], Some(value), ValueType::F64);
        s.function("f", &[("u", ValueType::F64), ("w", ValueType::F64)], &[("t", ValueType::F64, false)], ValueType::F64, body)
    }

    /// `g(u) = f(u, u) * u`.
    fn caller(s: &mut Writer<'_>, f: FunctionId) -> FunctionId {
        let (u, v, w) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let called = s.call(f, vec![u, v], ValueType::F64);
        let body = s.binary(BinaryOp::Mul, called, w);
        s.function("g", &[("u", ValueType::F64)], &[], ValueType::F64, body)
    }

    /// `norm(p: Pair) = p.a * p.a`.
    fn norm(s: &mut Writer<'_>, types: &Types) -> FunctionId {
        let pair = ValueType::Struct(types.pair);
        let (p, q) = (s.local(0, pair.clone()), s.local(0, pair.clone()));
        let (a, b) = (s.field(p, 0, ValueType::F64), s.field(q, 0, ValueType::F64));
        let body = s.binary(BinaryOp::Mul, a, b);
        s.function("norm", &[("p", pair)], &[], ValueType::F64, body)
    }
}

#[test]
fn eval08_ac3_function_called_under_ddx_call_tangent_function() {
    let x = 0.7f64;
    let k = 1.5f64;
    // `ddx(f(x, k))`: the tangent function of `f` is called once, `f` never, and it returns the value with its tangent
    let mut b = IrBuilder::new();
    let mut s = Writer::new(&mut b);
    let f = Callees::product(&mut s);
    let (argument, gain) = (s.variable(), s.gain());
    let call = s.call(f, vec![argument, gain], ValueType::F64);
    let (tangent, locals) = Bench::tangent(&mut b, call);
    let count = locals.len();
    let ir = Bench::finished_in(b, tangent, locals, vec![]);
    let machine = Machine::new(&ir, Bench::at(x));
    assert_eq!(machine.value_in_block(tangent, count), Value::Real(2.0 * x * k), "d f(x, k) / dx = 2xk");
    assert_eq!((machine.calls_of("f$tangent"), machine.calls_of("f")), (1, 0), "the tangent function runs once, the function never");
    let handle = ir.functions().find(|function| function.name() == "f$tangent").expect("the tangent function of f");
    assert_eq!(handle.return_type(), &ValueType::Tuple(vec![ValueType::F64, ValueType::F64]), "f'(args, dargs) returns the value and its tangent");
    assert_eq!(handle.params().len(), 4, "f'(u, w, du, dw)");
    // the call and its tangent read together are one call, which returns the value of `f` with its tangent
    let (pass, at) = TangentPass::derivatives(&[TangentPass::OWN], |b| {
        let mut s = Writer::new(b);
        let f = Callees::product(&mut s);
        let (argument, gain) = (s.variable(), s.gain());
        Program { locals: vec![], statements: vec![], value: s.call(f, vec![argument, gain], ValueType::F64) }
    });
    assert_eq!(pass.locals_at(x)[at..=at + 1], [Value::Real(x * x * k), Value::Real(2.0 * x * k)], "the value of f with its tangent");
    assert_eq!(pass.calls(x, ["f$tangent", "f"]), [1, 0], "one call gives both");
    // `ddx(g(x))`, `g(u) = f(u, u) * u` = u⁴: the tangent function of `g` calls that of `f` once, and neither function runs
    let mut b = IrBuilder::new();
    let mut s = Writer::new(&mut b);
    let f = Callees::product(&mut s);
    let g = Callees::caller(&mut s, f);
    let argument = s.variable();
    let call = s.call(g, vec![argument], ValueType::F64);
    let (tangent, locals) = Bench::tangent(&mut b, call);
    let count = locals.len();
    let ir = Bench::finished_in(b, tangent, locals, vec![]);
    let machine = Machine::new(&ir, Bench::at(x));
    assert_eq!(machine.value_in_block(tangent, count), Value::Real(4.0 * x * x * x), "d g(x) / dx = 4x³");
    let counts = ["g$tangent", "f$tangent", "g", "f"].map(|name| machine.calls_of(name));
    assert_eq!(counts, [1, 1, 0, 0], "each tangent function runs once, no function runs beside it");
    // two calls of `f` have one tangent function: `f(x, k) + f(k, x)` is 2xk + k²
    let mut b = IrBuilder::new();
    let mut s = Writer::new(&mut b);
    let f = Callees::product(&mut s);
    let (p, q, k1, k2) = (s.variable(), s.variable(), s.gain(), s.gain());
    let (first, second) = (s.call(f, vec![p, k1], ValueType::F64), s.call(f, vec![k2, q], ValueType::F64));
    let sum = s.binary(BinaryOp::Add, first, second);
    let (tangent, locals) = Bench::tangent(&mut b, sum);
    let count = locals.len();
    let ir = Bench::finished_in(b, tangent, locals, vec![]);
    let machine = Machine::new(&ir, Bench::at(x));
    let made = ir.functions().filter(|function| function.name() == "f$tangent").count();
    assert_eq!(made, 1, "one tangent function per function");
    assert_eq!(machine.value_in_block(tangent, count), Value::Real(2.0 * x * k + k * k), "d (f(x, k) + f(k, x)) / dx = 2xk + k²");
    assert_eq!(machine.calls_of("f$tangent"), 2, "each call site calls the tangent function once");
    // a struct passed to a function carries its tangent in: `norm(Pair { a: x, n: 1 })` is 2x
    Bench::agrees("norm(Pair { a: x, n: 1 })", x, 2.0 * x, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let norm = Callees::norm(&mut s, &types);
        let (argument, one) = (s.variable(), s.integer(1));
        let pair = s.add(Expression::StructOf { value_type: types.pair, fields: vec![argument, one] }, ValueType::Struct(types.pair));
        s.call(norm, vec![pair], ValueType::F64)
    });
}

/// The `analog` block of the block frame tests: `let t = v(a) * k; let mutable m = t; <contribute>; <bound_step>;
/// m = m * v(a); let u = m + t * t;` with the locals `t` (0), `m` (1) and `u` (2).
struct Block {
    /// The statements the tangent is read after.
    prefix: Vec<StatementId>,
    /// `u`, the expression whose tangent is wanted.
    value: ExpressionId,
    /// The locals of the block.
    locals: Vec<Local>,
}

impl Block {
    /// The block, written into `builder`.
    fn new(builder: &mut IrBuilder) -> Self {
        let mut s = Writer::new(builder);
        let (x, k) = (s.variable(), s.gain());
        let product = s.binary(BinaryOp::Mul, x, k);
        let bind_t = s.bind(0, product);
        let t = s.local(0, ValueType::F64);
        let bind_m = s.bind(1, t);
        let (m, x) = (s.local(1, ValueType::F64), s.variable());
        let squared = s.binary(BinaryOp::Mul, m, x);
        let scale = s.assign(1, vec![], None, squared);
        let (m, t, again) = (s.local(1, ValueType::F64), s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let t_squared = s.binary(BinaryOp::Mul, t, again);
        let sum = s.binary(BinaryOp::Add, m, t_squared);
        let bind_u = s.bind(2, sum);
        let [contributed, step] = [(); 2].map(|()| Writer::new(builder).local(0, ValueType::F64));
        let contribute = Operators::contribute(builder, contributed);
        let bound = builder.statement(Statement::BoundStep { site: 0, value: step, when: None });
        let local = |name: &str, mutable: bool| Local { name: name.into(), value_type: ValueType::F64, mutable };
        let u = Writer::new(builder).local(2, ValueType::F64);
        Block { prefix: vec![bind_t, bind_m, contribute, bound, scale, bind_u], value: u, locals: vec![local("t", false), local("m", true), local("u", false)] }
    }

    /// The block as a program whose value is `u`.
    fn program(builder: &mut IrBuilder) -> Program {
        let block = Block::new(builder);
        Program { locals: block.locals, statements: block.prefix, value: block.value }
    }

    /// The tangent of `u` against `variable` at `v(a) = x`, the design checked, and how many locals the pass added.
    fn tangent(variable: Variable, x: f64) -> (f64, usize) {
        let (pass, at) = TangentPass::derivatives(&[variable], Block::program);
        let locals = pass.locals_at(x);
        (locals[at + 1].real(), locals.len() - (at + 2))
    }
}

#[test]
fn eval08_ac1_compute_ddx_e_p_forward_tangent_residual() {
    let (x, k) = (0.7f64, 1.5f64);
    // u = x²k + x²k², so ddx(u, v(a)) = 2xk + 2xk²: the tangent of the prefix, a mutable local and a dropped contribution
    let own = Variable::Potential { plus: Terminal::Node(0), minus: Terminal::Ground };
    let (same, added) = Block::tangent(own, x);
    let closed = 2.0 * x * k + 2.0 * x * k * k;
    assert!((same - closed).abs() <= 1e-12 * closed, "same branch: tangent {same}, closed form {closed}");
    assert!(added > 0, "the tangent statements bind locals of their own, which the body declares");
    // the reversed probe is -1: the leaf `v(gnd, a)` reads `v(a)` as -1 times itself
    let reversed = Variable::Potential { plus: Terminal::Ground, minus: Terminal::Node(0) };
    assert_eq!(Block::tangent(reversed, x).0, -closed, "reversed branch is -1");
    // another probe is constant against the leaf: nothing moves
    let other = Variable::Potential { plus: Terminal::Node(1), minus: Terminal::Ground };
    assert_eq!(Block::tangent(other, x).0, 0.0, "another probe is a constant");
}

#[test]
fn eval08_ac4_ddx_applied_name_holds_ddx_give_second() {
    let (x, k) = (0.7f64, 1.5f64);
    // u = x²k + x²k², so u'' = 2k + 2k²
    let closed = 2.0 * k + 2.0 * k * k;
    // `ddx(ddx(u, v(a)), v(a))`: the second tangent takes the tangent of the tangent statements of the first
    let (pass, at) = TangentPass::derivatives(&[TangentPass::OWN; 2], Block::program);
    let actual = pass.locals_at(x)[at + 1].real();
    assert!((actual - closed).abs() <= 1e-12 * closed, "ddx(ddx(u)): {actual}, closed form {closed}");
    // `let d = ddx(u, v(a)); ddx(d, v(a))`: a name that holds a `ddx`
    let (pass, at) = TangentPass::derivatives(&[TangentPass::OWN], |b| {
        let Program { mut locals, mut statements, value } = Block::program(b);
        let held = locals.len() as u32;
        let mut s = Writer::new(b);
        let first = s.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64);
        statements.push(s.bind(held, first));
        locals.push(Program::local("d", ValueType::F64, false));
        Program { locals, statements, value: s.local(held, ValueType::F64) }
    });
    let actual = pass.locals_at(x)[at + 1].real();
    assert!((actual - closed).abs() <= 1e-12 * closed, "let d = ddx(u); ddx(d): {actual}, closed form {closed}");
}

#[test]
fn a_recursive_function_has_its_closed_form_derivative() {
    // f(u) = if u < 1 { u } else { u * f(u / 2) }: f(x) = x * x/2 * x/4 on [2, 4), so f'(3) = 3x²/8
    let x = 3.0f64;
    let mut b = IrBuilder::new();
    let mut s = Writer::new(&mut b);
    let (u, one) = (s.local(0, ValueType::F64), s.real(1.0));
    let below = s.binary(BinaryOp::LessThan, u, one);
    let (then, scaled, half) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64), s.real(0.5));
    let smaller = s.binary(BinaryOp::Mul, scaled, half);
    // the function being written is the first of the builder
    let again = s.call(FunctionId(0), vec![smaller], ValueType::F64);
    let factor = s.local(0, ValueType::F64);
    let product = s.binary(BinaryOp::Mul, factor, again);
    let body = s.choice(below, then, product);
    let f = s.function("f", &[("u", ValueType::F64)], &[], ValueType::F64, body);
    assert_eq!(f, FunctionId(0));
    let argument = s.variable();
    let call = s.call(f, vec![argument], ValueType::F64);
    let (tangent, locals) = Bench::tangent(&mut b, call);
    let count = locals.len();
    // a recursion `analog` reaches, the tangent function's included, is a residual recursive function (§3 rule 12)
    let ir = Bench::design(b, tangent, locals, vec![]);
    assert_eq!(ir.check(), vec![]);
    let machine = Machine::new(&ir, Bench::at(x));
    let closed = 3.0 * x * x / 8.0;
    assert_eq!(machine.value_in_block(tangent, count), Value::Real(closed), "d f(x) / dx = 3x²/8");
    assert_eq!((machine.calls_of("f$tangent"), machine.calls_of("f")), (3, 0), "the tangent function calls itself, the function never runs");
    assert_eq!(ir.functions().filter(|function| function.name() == "f$tangent").count(), 1, "one tangent function for the recursive function");
}

/// The `analog` block `let k = v(a) * 3.0; let f = |x| x * k;` of the closure tests: the locals `k` (0), `f` (1) and `x` (2).
pub(crate) struct Captured {
    /// The statements the call is read after.
    pub(crate) prefix: Vec<StatementId>,
    /// The locals of the block.
    pub(crate) locals: Vec<Local>,
}

impl Captured {
    /// The block, written into `builder`.
    pub(crate) fn new(builder: &mut IrBuilder) -> Self {
        let mut s = Writer::new(builder);
        let (x, three) = (s.variable(), s.real(3.0));
        let scaled = s.binary(BinaryOp::Mul, x, three);
        let bind_k = s.bind(0, scaled);
        let (parameter, captured) = (s.local(2, ValueType::F64), s.local(0, ValueType::F64));
        let body = s.binary(BinaryOp::Mul, parameter, captured);
        let function_type = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
        let closure = s.add(Expression::Closure { params: vec![2], body }, function_type.clone());
        let bind_f = s.bind(1, closure);
        let local = |name: &str, value_type: ValueType| Local { name: name.into(), value_type, mutable: false };
        Captured { prefix: vec![bind_k, bind_f], locals: vec![local("k", ValueType::F64), local("f", function_type), local("x", ValueType::F64)] }
    }

    /// `f(argument)`, a call of the closure `f` of the block.
    pub(crate) fn call(builder: &mut IrBuilder, argument: ExpressionId) -> ExpressionId {
        let mut s = Writer::new(builder);
        let callee = s.local(1, ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64)));
        s.add(Expression::CallValue { callee, arguments: vec![argument] }, ValueType::F64)
    }

    /// The tangent of the expression `build` writes after the block, at `v(a) = x`.
    pub(crate) fn tangent(x: f64, build: impl Fn(&mut IrBuilder) -> ExpressionId) -> f64 {
        let derivative = TangentPass::derivative(x, |b| {
            let block = Captured::new(b);
            Program { locals: block.locals, statements: block.prefix, value: build(b) }
        });
        derivative.real()
    }
}

#[test]
fn a_captured_f64_carries_its_tangent() {
    let x = 0.7f64;
    // `let k = v(a) * 3.0; let f = |x| x * k; ddx(f(2.0), v(a))` is 6: the tangent flows through the environment
    let called = Captured::tangent(x, |b| {
        let two = Writer::new(b).real(2.0);
        Captured::call(b, two)
    });
    assert_eq!(called, 6.0, "d f(2) / dv = 2 * 3");
    // the closure runs twice, each call binding its param again: `f(2) * f(v)` is `2k * vk` with `k = 3v`, so 54 v²
    let twice = Captured::tangent(x, |b| {
        let (two, variable) = {
            let mut s = Writer::new(b);
            (s.real(2.0), s.variable())
        };
        let (first, second) = (Captured::call(b, two), Captured::call(b, variable));
        Writer::new(b).binary(BinaryOp::Mul, first, second)
    });
    assert!((twice - 54.0 * x * x).abs() <= 1e-12 * 54.0, "d (f(2) f(v)) / dv = 54 v^2, got {twice}");
    // the argument carries a tangent of its own: `f(v)` is `v * 3v`, so 6 v
    let argument = Captured::tangent(x, |b| {
        let variable = Writer::new(b).variable();
        Captured::call(b, variable)
    });
    assert!((argument - 6.0 * x).abs() <= 1e-12 * 6.0, "d f(v) / dv = 6 v, got {argument}");
    // a function used as a value is the call of that function: `g(u) = u * u`, `ddx(g(v))` is `2 v`
    let named = Captured::tangent(x, |b| {
        let mut s = Writer::new(b);
        let (u, v) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, u, v);
        let g = s.function("g", &[("u", ValueType::F64)], &[], ValueType::F64, square);
        let callee = s.add(Expression::FunctionRef(g), ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64)));
        let argument = s.variable();
        s.add(Expression::CallValue { callee, arguments: vec![argument] }, ValueType::F64)
    });
    assert_eq!(named, 2.0 * x, "d g(v) / dv = 2 v");
}

/// One row of the table of Appendix H.2: a method of the floats, with its derivative column.
struct MethodRow {
    /// The method's name.
    name: String,
    /// The types of the parameters after `self`.
    parameters: Vec<String>,
    /// The result type as written (`Self` or `bool`).
    result: String,
    /// The derivative column's cell.
    derivative: String,
}

impl MethodRow {
    /// The rows of the table of H.2 in `docs/spec/appendix_h_library.md`.
    fn table() -> Vec<MethodRow> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_h_library.md");
        let text = std::fs::read_to_string(&path).expect("the Appendix H file");
        let start = text.find("## H.2 Float types").expect("the section H.2");
        let end = start + text[start..].find("**Dynamic semantics**").expect("the end of the table");
        text[start..end].lines().filter(|line| line.starts_with("| `")).map(Self::parse).collect()
    }

    /// The row a table line writes.
    fn parse(line: &str) -> MethodRow {
        let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
        assert_eq!(cells.len(), 4, "name, signature, note and derivative: {line}");
        let signature = cells[1].trim_matches('`');
        let inside = &signature[signature.find('(').expect("a parameter list") + 1..signature.rfind(')').expect("a parameter list")];
        let parameters = inside.split(", ").skip(1).map(|parameter| parameter.split(": ").nth(1).expect("a typed parameter").to_string()).collect();
        let result = signature.rsplit("-> ").next().expect("a result type").to_string();
        MethodRow { name: cells[0].trim_matches('`').to_string(), parameters, result, derivative: cells[3].to_string() }
    }

    /// How the method is written in the IR.
    fn form(&self) -> Option<MethodForm> {
        Some(match self.name.as_str() {
            "abs" => MethodForm::Math(MathFn::Abs),
            "sqrt" => MethodForm::Math(MathFn::Sqrt),
            "exp" => MethodForm::Math(MathFn::Exp),
            "ln" => MethodForm::Math(MathFn::Ln),
            "powf" => MethodForm::Method(ValueMethod::Powf),
            "powi" => MethodForm::Method(ValueMethod::Powi),
            "log10" => MethodForm::Method(ValueMethod::Log10),
            "log2" => MethodForm::Method(ValueMethod::Log2),
            "sin" => MethodForm::Method(ValueMethod::Sin),
            "cos" => MethodForm::Method(ValueMethod::Cos),
            "tan" => MethodForm::Method(ValueMethod::Tan),
            "asin" => MethodForm::Method(ValueMethod::Asin),
            "acos" => MethodForm::Method(ValueMethod::Acos),
            "atan" => MethodForm::Method(ValueMethod::Atan),
            "atan2" => MethodForm::Method(ValueMethod::Atan2),
            "sinh" => MethodForm::Method(ValueMethod::Sinh),
            "cosh" => MethodForm::Method(ValueMethod::Cosh),
            "tanh" => MethodForm::Method(ValueMethod::Tanh),
            "floor" => MethodForm::Method(ValueMethod::Floor),
            "ceil" => MethodForm::Method(ValueMethod::Ceil),
            "round" => MethodForm::Method(ValueMethod::Round),
            "trunc" => MethodForm::Method(ValueMethod::Trunc),
            "fract" => MethodForm::Method(ValueMethod::Fract),
            "min" => MethodForm::Method(ValueMethod::Min),
            "max" => MethodForm::Method(ValueMethod::Max),
            "clamp" => MethodForm::Method(ValueMethod::Clamp),
            "signum" => MethodForm::Method(ValueMethod::Signum),
            "rem_euclid" => MethodForm::Method(ValueMethod::RemEuclid),
            "hypot" => MethodForm::Method(ValueMethod::Hypot),
            "copysign" => MethodForm::Method(ValueMethod::Copysign),
            "mul_add" => MethodForm::Method(ValueMethod::MulAdd),
            "to_degrees" => MethodForm::Method(ValueMethod::ToDegrees),
            "to_radians" => MethodForm::Method(ValueMethod::ToRadians),
            "div_euclid" => MethodForm::Method(ValueMethod::DivEuclid),
            "cbrt" => MethodForm::Method(ValueMethod::Cbrt),
            "exp_m1" => MethodForm::Method(ValueMethod::ExpM1),
            "ln_1p" => MethodForm::Method(ValueMethod::Ln1p),
            _ => return None,
        })
    }

    /// The operands the method is differentiated at, each row of the list one call: where the receiver and the arguments
    /// move with the leaf, and where each is constant, away from a point where the method is not differentiable.
    fn cases(&self) -> Vec<Vec<Operand>> {
        let moving = |scale: f64, offset: f64| Operand::Moving { scale, offset };
        match self.name.as_str() {
            "rem_euclid" => vec![vec![moving(5.0, 0.0), Operand::Constant(1.5)], vec![Operand::Constant(3.5), moving(2.0, 0.0)], vec![moving(5.0, 0.0), moving(2.0, 0.0)]],
            "mul_add" => vec![
                vec![moving(1.0, 0.0), Operand::Constant(1.5), Operand::Constant(0.25)],
                vec![Operand::Constant(1.5), moving(1.0, 0.0), Operand::Constant(0.25)],
                vec![Operand::Constant(1.5), Operand::Constant(0.5), moving(1.0, 0.0)],
                vec![moving(1.0, 0.0), moving(0.5, 0.3), moving(2.0, 1.0)],
            ],
            "powi" => vec![vec![moving(1.0, 0.0), Operand::Integer(3)], vec![moving(1.0, 0.0), Operand::Integer(-2)]],
            "clamp" => vec![
                vec![moving(1.0, 0.0), Operand::Constant(0.2), Operand::Constant(1.2)],
                vec![moving(1.0, 0.0), moving(0.5, 0.5), Operand::Constant(2.0)],
                vec![moving(1.0, 0.0), Operand::Constant(0.0), moving(0.5, 0.1)],
            ],
            _ => match self.parameters.len() {
                0 => vec![vec![moving(1.0, 0.0)]],
                _ => vec![vec![moving(1.0, 0.0), Operand::Constant(1.5)], vec![Operand::Constant(1.5), moving(1.0, 0.0)], vec![moving(1.0, 0.0), moving(0.5, 0.3)]],
            },
        }
    }
}

/// How a float method is written in the IR.
enum MethodForm {
    /// A built-in mathematical function.
    Math(MathFn),
    /// A method of a value.
    Method(ValueMethod),
}

/// One operand of a method call under test.
#[derive(Clone, Copy)]
enum Operand {
    /// `scale * v(a) + offset`: it moves with the leaf.
    Moving {
        /// The factor of the leaf.
        scale: f64,
        /// The constant added.
        offset: f64,
    },
    /// A constant `f64`.
    Constant(f64),
    /// An integer argument.
    Integer(i128),
}

impl Operand {
    /// The expression of the operand.
    fn write(self, s: &mut Writer<'_>) -> ExpressionId {
        match self {
            Operand::Moving { scale, offset } => {
                let mut value = s.variable();
                if scale != 1.0 {
                    let factor = s.real(scale);
                    value = s.binary(BinaryOp::Mul, value, factor);
                }
                if offset != 0.0 {
                    let shift = s.real(offset);
                    value = s.binary(BinaryOp::Add, value, shift);
                }
                value
            }
            Operand::Constant(value) => s.real(value),
            Operand::Integer(value) => s.integer(value),
        }
    }
}

impl MethodForm {
    /// The call of the method over `operands`.
    fn call(&self, s: &mut Writer<'_>, operands: &[Operand]) -> ExpressionId {
        let written: Vec<ExpressionId> = operands.iter().map(|operand| operand.write(s)).collect();
        match self {
            MethodForm::Math(function) => s.add(Expression::Math { function: *function, arguments: vec![written[0]] }, ValueType::F64),
            MethodForm::Method(method) => s.add(Expression::Method { method: *method, receiver: written[0], arguments: written[1..].to_vec() }, ValueType::F64),
        }
    }
}

#[test]
fn eval08_ac8_give_f64_method_appendix_h_derivative_column() {
    let rows = MethodRow::table();
    assert!(rows.len() >= 31, "the table of H.2 has its rows: {}", rows.len());
    let (x, h) = (0.7f64, 1e-6f64);
    for row in rows {
        assert!(!row.derivative.is_empty(), "{}: the derivative column of H.2 has a cell", row.name);
        if row.result == "bool" {
            assert!(row.derivative.starts_with("none"), "{}: a predicate is a bool, constant under ddx: {}", row.name, row.derivative);
            continue;
        }
        let form = row.form().unwrap_or_else(|| panic!("{}: a method of H.2 with an f64 result has a derivative row in the differentiator", row.name));
        for operands in row.cases() {
            let at = |point: f64| Bench::plain_value(point, |b| form.call(&mut Writer::new(b), &operands));
            let closed = (at(x + h) - at(x - h)) / (2.0 * h);
            let actual = Bench::value(x, |b| form.call(&mut Writer::new(b), &operands)).real();
            let bound = 1e-7 * closed.abs().max(1.0);
            assert!((actual - closed).abs() <= bound, "{}: tangent {actual}, central difference {closed}", row.name);
        }
    }
}

#[test]
fn every_float_method_has_a_derivative_row() {
    // H.2: no float method is declared without its derivative. Every `extern "intrinsic"` method of `impl<const N: usize>
    // Float<N>` in `std/numbers.msl` is a row of the table with a cell, and a row with an `f64` result is one the
    // differentiator builds a tangent for.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/std/numbers.msl");
    let text = std::fs::read_to_string(&path).expect("the std file of the number methods");
    let start = text.find("impl<const N: usize> Float<N> {").expect("the impl of the floats");
    let methods: Vec<&str> = text[start..].split("\n}\n").next().unwrap_or_default().lines().filter_map(|line| line.trim().strip_prefix("pub extern \"intrinsic\" fn ")).map(|rest| rest.split(['(', '<']).next().unwrap_or_default()).collect();
    assert!(methods.len() >= 39, "the float impl declares its methods: {methods:?}");
    let rows = MethodRow::table();
    for name in &methods {
        let row = rows.iter().find(|row| row.name == *name).unwrap_or_else(|| panic!("{name}: a float method of std has no row in the table of H.2"));
        assert!(!row.derivative.is_empty(), "{name}: the derivative column has a cell");
        if row.result != "bool" {
            assert!(row.form().is_some(), "{name}: an f64 method has a derivative the differentiator builds");
        }
    }
    for row in &rows {
        assert!(methods.contains(&row.name.as_str()), "{}: a row of the table that std does not declare", row.name);
    }
    for survey in ["copysign", "mul_add", "to_degrees", "to_radians", "div_euclid", "cbrt", "exp_m1", "ln_1p"] {
        assert!(methods.contains(&survey), "{survey}: the survey of CD-15 declares it on the floats");
    }
}

#[test]
fn the_tangent_of_abs_is_signum_times_the_tangent_at_negative_zero_and_nan() {
    // H.2: `abs` has the derivative `signum(x) · dx`, and rule 5 gives `signum(-0.0)` = -1.0 and NaN for NaN
    let tangent = |x: f64| Bench::value(x, |b| {
        let mut s = Writer::new(b);
        let argument = s.variable();
        s.add(Expression::Math { function: MathFn::Abs, arguments: vec![argument] }, ValueType::F64)
    }).real();
    assert_eq!(tangent(2.0), 1.0);
    assert_eq!(tangent(-2.0), -1.0);
    assert_eq!(tangent(0.0), 1.0);
    assert_eq!(tangent(-0.0), -1.0, "signum(-0.0) is -1.0");
    assert!(tangent(f64::NAN).is_nan(), "signum(NaN) is NaN");
}

#[test]
fn a_call_through_a_fn_pointer_has_a_tangent_only_when_no_argument_moves() {
    // `g(1.5)` with `g` a `fn` pointer the run chooses: its argument is constant, so the call is constant; the call whose argument
    // moves is refused (`a_callee_the_run_chooses_takes_an_argument_that_moves_only_when_a_closure_is_among_its_leaves`)
    let constant = TangentPass::derivative(0.7, |b| {
        let mut s = Writer::new(b);
        let functions = [Callees::product(&mut s), Callees::product(&mut s)];
        let pointer = ValueType::Fn(vec![ValueType::F64, ValueType::F64], Box::new(ValueType::F64));
        let [first, second] = functions.map(|function| s.add(Expression::FunctionRef(function), pointer.clone()));
        let (x, zero) = (s.variable(), s.real(0.0));
        let positive = s.binary(BinaryOp::GreaterThan, x, zero);
        let chosen = s.choice(positive, first, second);
        let bind = s.bind(0, chosen);
        let callee = s.local(0, pointer.clone());
        let (left, right) = (s.real(1.5), s.real(2.0));
        let value = s.add(Expression::CallValue { callee, arguments: vec![left, right] }, ValueType::F64);
        Program { locals: vec![Program::local("g", pointer, false)], statements: vec![bind], value }
    });
    assert_eq!(constant.real(), 0.0, "a call whose arguments do not move has the tangent 0");
}

#[test]
fn sm05_ac2_fn_emits_record_record_written_once_per() {
    // f(u) = { emit u; u * u }: the tangent function computes the value and its tangent in one body, so the record is
    // written once by it, not once for the value and once more for the derivative
    let mut b = IrBuilder::new();
    let mut s = Writer::new(&mut b);
    let u = s.local(0, ValueType::F64);
    let record = s.builder.statement(Statement::Emit { stream: 0, fields: vec![EmitField::Value { field: 0, value: u }] });
    let (again, square) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
    let product = s.binary(BinaryOp::Mul, again, square);
    let body = s.block(vec![record], Some(product), ValueType::F64);
    let f = s.function("f", &[("u", ValueType::F64)], &[], ValueType::F64, body);
    let argument = s.variable();
    let call = s.call(f, vec![argument], ValueType::F64);
    let (tangent, locals) = Bench::tangent(&mut b, call);
    let count = locals.len();
    let ir = Bench::design(b, tangent, locals, vec![]);
    let emits = |name: &str| {
        let function = ir.functions().find(|function| function.name() == name).unwrap_or_else(|| panic!("the function {name}"));
        let Expression::Block { statements, .. } = ir.expression(function.body()) else { panic!("the body of {name} is a block") };
        statements.iter().filter(|statement| matches!(ir.statement(**statement), Statement::Emit { .. })).count()
    };
    assert_eq!((emits("f"), emits("f$tangent")), (1, 1), "the function and its tangent function write the record once each, and the analog block calls only the tangent");
    let machine = Machine::new(&ir, Bench::at(3.0));
    assert_eq!(machine.value_in_block(tangent, count), Value::Real(6.0), "d (u * u) / du at 3");
    assert_eq!((machine.calls_of("f$tangent"), machine.calls_of("f")), (1, 0), "the function itself does not run beside its tangent");
    assert_eq!(machine.records(), [[Value::Real(3.0)]], "a record is written once per evaluation, not once more for the derivative");
}

#[test]
fn the_derivative_of_a_float_remainder_holds_the_quotient_at_its_integer_part() {
    // `a % b` is `a - b · trunc(a / b)`, so its tangent is `da - db · trunc(a / b)` (H.2 rule 11)
    let x = 0.7f64;
    // `x % k` with k = 1.5: the divisor does not move, the tangent is that of the dividend, 1
    Bench::agrees("x % k", x, 1.0, |b| {
        let mut s = Writer::new(b);
        let (variable, gain) = (s.variable(), s.gain());
        let remainder = s.binary(BinaryOp::Rem, variable, gain);
        remainder
    });
    // `k % x`: the dividend is constant, the tangent is `-trunc(1.5 / 0.7)` = -2
    Bench::agrees("k % x", x, -2.0, |b| {
        let mut s = Writer::new(b);
        let (variable, gain) = (s.variable(), s.gain());
        let remainder = s.binary(BinaryOp::Rem, gain, variable);
        remainder
    });
    // `(2 x) % x`: the quotient is 2 exactly, so `2 - 1 · 2` = 0
    Bench::agrees("(2 x) % x", x, 0.0, |b| {
        let mut s = Writer::new(b);
        let (variable, divisor, two) = (s.variable(), s.variable(), s.real(2.0));
        let doubled = s.binary(BinaryOp::Mul, two, variable);
        let remainder = s.binary(BinaryOp::Rem, doubled, divisor);
        remainder
    });
}
