//! Scope: the tangent rule of `ddx` in the IR (§14.2.3): the tangent of a value by its shape, the
//! tangent statements beside the statements of a function, and the tangent function of a function called under `ddx`,
//! each built through `Differentiation` on a hand-built IR, checked, and evaluated by a reference evaluator against
//! its closed form.

use crate::machine::{Machine, Point, Value};
use piperine_ir::{
    BinaryOp, BodyId, BodyNode, BodySpec, Branch, BranchKind, BuildFunctionSpec, Derives, Differentiation, Expression, ExpressionId, FunctionId, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, IrTypeId, LevelPart, Local, MathFn,
    ModelTypeKind, NodeRef, NodeRole, BodyParam, Statement, TypeConstant, TypeData, TypeFieldsForm, TypeVariantData, Terminal, ValueType, Variable,
};
use piperine_ir_fixtures::devices::Devices;
use piperine_ir_fixtures::operators::Operators;

/// Writes the expressions of one test into a builder, each typed and placed at one origin.
struct Writer<'b> {
    builder: &'b mut IrBuilder,
}

impl<'b> Writer<'b> {
    /// A writer over `builder`.
    fn new(builder: &'b mut IrBuilder) -> Self {
        Writer { builder }
    }

    /// Adds `kind` of type `value_type`.
    fn add(&mut self, kind: Expression, value_type: ValueType) -> ExpressionId {
        self.builder.expression(kind, value_type, Operators::at())
    }

    /// The `f64` literal `value`.
    fn real(&mut self, value: f64) -> ExpressionId {
        self.add(Expression::Real(IrReal::new(value)), ValueType::F64)
    }

    /// The `i32` literal `value`.
    fn integer(&mut self, value: i128) -> ExpressionId {
        self.add(Expression::Integer(value), ValueType::Integer(32))
    }

    /// The `u64` literal `value`, an index.
    fn index(&mut self, value: i128) -> ExpressionId {
        self.add(Expression::Integer(value), ValueType::UnsignedInteger(64))
    }

    /// The `bool` literal `value`.
    fn truth(&mut self, value: bool) -> ExpressionId {
        self.add(Expression::Bool(value), ValueType::Bool)
    }

    /// The probe `v(a, gnd)`, the variable of every `ddx` here.
    fn variable(&mut self) -> ExpressionId {
        self.add(Expression::Probe { plus: Terminal::Node(0), minus: Terminal::Ground }, ValueType::F64)
    }

    /// The param `k`.
    fn gain(&mut self) -> ExpressionId {
        self.add(Expression::Param(0), ValueType::F64)
    }

    /// A read of local `index` of type `value_type`.
    fn local(&mut self, index: u32, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Local(index), value_type)
    }

    /// `left op right`: a `bool` for a comparison, else the type of `left`.
    fn binary(&mut self, operator: BinaryOp, left: ExpressionId, right: ExpressionId) -> ExpressionId {
        let value_type = match operator {
            BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual | BinaryOp::Eq | BinaryOp::Ne => ValueType::Bool,
            _ => self.builder.expression_type(left).cloned().unwrap_or(ValueType::F64),
        };
        self.add(Expression::Binary { operator, left, right }, value_type)
    }

    /// `if condition { then } else { otherwise }`, of the type of `then`.
    fn choice(&mut self, condition: ExpressionId, then: ExpressionId, otherwise: ExpressionId) -> ExpressionId {
        let value_type = self.builder.expression_type(then).cloned().unwrap_or(ValueType::F64);
        self.add(Expression::If { condition, then, otherwise }, value_type)
    }

    /// A tuple of `parts`.
    fn tuple(&mut self, parts: Vec<ExpressionId>) -> ExpressionId {
        let types = parts.iter().map(|part| self.builder.expression_type(*part).cloned().unwrap_or(ValueType::F64)).collect();
        self.add(Expression::Tuple(parts), ValueType::Tuple(types))
    }

    /// Field `index`, of type `value_type`, of a struct or a tuple.
    fn field(&mut self, expression: ExpressionId, index: u32, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Field { expression, index }, value_type)
    }

    /// The `f64` element of `expression` at `index`.
    fn element(&mut self, expression: ExpressionId, index: ExpressionId) -> ExpressionId {
        self.add(Expression::Index { expression, index }, ValueType::F64)
    }

    /// A call of `function`, whose result has type `value_type`.
    fn call(&mut self, function: FunctionId, arguments: Vec<ExpressionId>, value_type: ValueType) -> ExpressionId {
        self.add(Expression::Call { function, arguments }, value_type)
    }

    /// The function `name` with the params `params` and the further locals `locals`, returning `return_type`.
    fn function(&mut self, name: &str, params: &[(&str, ValueType)], locals: &[(&str, ValueType, bool)], return_type: ValueType, body: ExpressionId) -> FunctionId {
        let params: Vec<Local> = params.iter().map(|(name, value_type)| Local { name: (*name).into(), value_type: value_type.clone(), mutable: false }).collect();
        let mut all = params.clone();
        all.extend(locals.iter().map(|(name, value_type, mutable)| Local { name: (*name).into(), value_type: value_type.clone(), mutable: *mutable }));
        self.builder.function(BuildFunctionSpec { name: name.into(), origin: Operators::at(), params, return_type, locals: all, body })
    }
}

/// The struct `Pair { a: f64, n: i32 }` and the enum `Shape { Dot, Disc(f64), Box(f64, i32) }` of the tests.
struct Types {
    pair: IrTypeId,
    shape: IrTypeId,
}

impl Types {
    /// The two types, added to `builder`.
    fn new(builder: &mut IrBuilder) -> Self {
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
        Types { pair, shape }
    }
}

/// One differentiation against `v(a, gnd)`, its design checked and its tangent evaluated.
struct Bench;

impl Bench {
    /// The point every tangent is read at: `v(a) = x`, `v(b) = 0.3`, `k = 1.5`.
    fn at(x: f64) -> Point {
        Point { abscissa: x, other: 0.3, factor: 1.5, flow: 0.0 }
    }

    /// `ddx(expression, v(a, gnd))` as an expression of `builder`.
    fn tangent(builder: &mut IrBuilder, expression: ExpressionId) -> ExpressionId {
        let variable = Variable::Potential { plus: Terminal::Node(0), minus: Terminal::Ground };
        Differentiation::new(builder, BodyId(0), variable).of(expression).expect("differentiable")
    }

    /// The design whose `analog` block contributes `root` (an `f64`) or evaluates it (a composite), checked.
    fn finished(mut builder: IrBuilder, root: ExpressionId) -> Ir {
        let el = Devices::electrical(&mut builder);
        let origin = Operators::at();
        let statement = if builder.expression_type(root) == Some(&ValueType::F64) { Operators::contribute(&mut builder, root) } else { builder.statement(Statement::Expression(root)) };
        let k = BodyParam { name: "k".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.5))), check: None, structural: false, origin: origin.clone() };
        let node = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: origin.clone() };
        let body = builder.body(BodySpec {
            name: "Tangents".into(),
            origin: origin.clone(),
            params: vec![k],
            nodes: vec![node("a"), node("b")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![statement]),
            children: vec![],
        });
        let top = builder.instance(InstanceSpec { path: "Tangents".into(), name: "Tangents".into(), body, parent: None, nodes: vec![NodeRef::Ground, NodeRef::Ground], params: vec![TypeConstant::Real(IrReal::new(1.5))], origin });
        let ir = builder.finish(top);
        assert_eq!(ir.check(), vec![], "{ir}");
        ir
    }

    /// The tangent of the expression `build` writes, evaluated at `v(a) = x`.
    fn value(x: f64, build: impl FnOnce(&mut IrBuilder) -> ExpressionId) -> Value {
        let mut builder = IrBuilder::new();
        let expression = build(&mut builder);
        let tangent = Self::tangent(&mut builder, expression);
        let ir = Self::finished(builder, tangent);
        Machine::new(&ir, Self::at(x)).value(tangent)
    }

    /// The `f64` tangent of the expression `build` writes at `v(a) = x`, held to `closed` within a relative 1e-12.
    fn agrees(row: &str, x: f64, closed: f64, build: impl FnOnce(&mut IrBuilder) -> ExpressionId) {
        let actual = Self::value(x, build).real();
        let bound = 1e-12 * closed.abs().max(1.0);
        assert!((actual - closed).abs() <= bound, "{row}: tangent {actual}, closed form {closed}");
    }

    /// Whether the origin of every test is the fixture's.
    fn origin() -> IrOrigin {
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
        let mut s = Writer::new(b);
        let (yes, p, q) = (s.truth(true), s.variable(), s.variable());
        let square = s.binary(BinaryOp::Mul, p, q);
        let option = s.add(Expression::OptionPack { is: yes, value: square }, ValueType::Option(Box::new(ValueType::F64)));
        let is = s.add(Expression::OptionPart { option, part: LevelPart::Is }, ValueType::Bool);
        let value = s.add(Expression::OptionPart { option, part: LevelPart::Value }, ValueType::F64);
        s.add(Expression::Unwrap { is, value, message: None }, ValueType::F64)
    });
    let root = |b: &mut IrBuilder| {
        let mut s = Writer::new(b);
        let option = ValueType::Option(Box::new(ValueType::F64));
        let (u, zero, v) = (s.local(0, ValueType::F64), s.real(0.0), s.local(0, ValueType::F64));
        let positive = s.binary(BinaryOp::GreaterThan, u, zero);
        let root = s.add(Expression::Math { function: MathFn::Sqrt, arguments: vec![v] }, ValueType::F64);
        let packed = s.add(Expression::OptionPack { is: positive, value: root }, option.clone());
        let function = s.function("root", &[("u", ValueType::F64)], &[], option.clone(), packed);
        let argument = s.variable();
        s.call(function, vec![argument], option)
    };
    assert_eq!(Bench::value(x, root), Value::Optional(Some(Box::new(Value::Real(0.5 / x.sqrt())))), "the tangent of an Option is Some where the value is");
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
