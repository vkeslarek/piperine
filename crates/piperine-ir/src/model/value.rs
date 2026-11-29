//! The expression and statement node set, its operators and the places a statement writes.

use serde::{Deserialize, Serialize};

use crate::ids::{WideId, ExpressionId, FunctionId, StatementId, IrTypeId};
use crate::real::IrReal;
use crate::model::{CommitTarget, EmitField, IrOrigin, Terminal, ValueType};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionData {
    pub(crate) kind: Expression,
    pub(crate) value_type: ValueType,
    pub(crate) origin: IrOrigin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expression {
    Real(IrReal),
    Bool(bool),
    Unit,
    Local(u32),
    Param(u32),
    Unary { op: UnaryOp, expression: ExpressionId },
    Binary { op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId },
    /// `if cond { then } else { otherwise }`: runs the arm `cond` selects.
    If { cond: ExpressionId, then: ExpressionId, otherwise: ExpressionId },
    Block { statements: Vec<StatementId>, value: Option<ExpressionId> },
    Call { function: FunctionId, args: Vec<ExpressionId> },
    Math { f: MathFn, args: Vec<ExpressionId> },
    Closure { params: Vec<u32>, body: ExpressionId },
    Probe { plus: Terminal, minus: Terminal },
    Environment(ValueEnvironment),
    Limit { site: u32, x: ExpressionId, f: ExpressionId, seed: Option<ExpressionId> },
    Stimulus { site: u32, mag: ExpressionId, phase: Option<ExpressionId> },
    /// An integer literal; its `UnsignedInteger<N>` or `Integer<N>` type is the expression's type.
    Integer(i128),
    /// A float literal of a width other than `f64`: its IEEE 754 bit pattern; the expression's type
    /// (`f32`, `f16` or `f128`) is its format.
    FloatBits(u128),
    /// A literal of an integer type wider than 64 bits: an entry of the arena of wide constants.
    Wide(WideId),
    /// `expression as to`: among integer types and `f64`, or from `bool` to an integer type.
    Cast { expression: ExpressionId, to: ValueType },
    /// `receiver.method(args)`: one of the closed set of value methods.
    Method { method: ValueMethod, receiver: ExpressionId, args: Vec<ExpressionId> },
    /// A read of a carrier of the body, by index; its type is the carrier's.
    Carrier(u32),
    /// `i(a, b)` of a branch the body drives with a potential contribution: the branch's flow,
    /// an `f64`, by branch index. The branch carries a potential contribution in the body.
    Flow { branch: u32 },
    /// `c.prev()`: carrier `c`'s value before its most recent change (§3.3), of the carrier's type;
    /// before the first change it is the initial value.
    Previous(u32),
    /// `p.prev()` of a param `p` of the body (§5.3.1): the value `p` held before its most recent
    /// change, of the param's own type.
    ParamPrevious(u32),
    /// The rate of the derivative site `k` of the body (`Body::derivatives`): an `f64`, read in
    /// the `analog` block, a body `let`, an event argument or a reaction.
    Derivative(u32),
    /// The output of the delay site `k` of the body (`Body::delays`): an `f64`, read in the
    /// `analog` block, a body `let`, an event argument or a reaction.
    Delay(u32),
    /// The value of the noise source `k` of the body (`Body::noise_sources`): an `f64` that is 0
    /// in every solve and the source's unit-variance input in a noise sweep. Read in the `analog`
    /// block, a body `let` or an event argument; a reaction reads 0.
    Noise(u32),
    /// `simparam(name)` (§14.4): the value of the body's session parameter `parameter`
    /// (`Body::session_parameters`), an `Option<f64>`: `Some` of what the run gave it, else `None`.
    /// Constant during an analysis; its parts are read through `OptionPart` like any packed option.
    SessionParameter { parameter: u32 },
    /// `fired(e)` in a reaction: whether the body's event `e` fired in this microstep (the
    /// `CHANGED` byte of its pin), a known `bool`.
    Fired(u32),
    /// `unwrap`/`expect` of an `Option` carried as the pair `(is, value)`: `value` when `is`
    /// holds, else a fault of the run naming `message` (Rust's `unwrap` text when absent). Its
    /// type is the value's.
    Unwrap { is: ExpressionId, value: ExpressionId, message: Option<String> },
    /// `same(a, b)` (§22.1.4): every level has the same value. `a` and `b` have one type; the
    /// result is a `bool`.
    Same { a: ExpressionId, b: ExpressionId },
    /// `cast::<A, B>(expression)` (§22.1.3): the levels of `expression` under type `to`, which has the same
    /// number of levels; the result is an `Option<to>`, `None` for a tag that names no variant.
    /// `tags` lists the tags `to` decodes when it is an enum.
    LevelCast { expression: ExpressionId, to: ValueType, tags: Option<Vec<i128>> },
    /// `loop { body }` (§1.8): runs `body` until a `Break`. Its type is its breaks' value type,
    /// `()` for a `break` with no value.
    Loop { body: Vec<StatementId> },
    /// `while cond { body }`: runs `body` while `cond`, a `bool`, holds. Its type is `()`.
    While { cond: ExpressionId, body: Vec<StatementId> },
    /// `for local in low..high { body }`, `..=` when `inclusive`, walked from the top down when
    /// `reverse` (`.rev()`): `local` takes each integer of the range, `low` and `high` have one
    /// integer type. Its type is `()`.
    ForRange { local: u32, low: ExpressionId, high: ExpressionId, inclusive: bool, reverse: bool, body: Vec<StatementId> },
    /// `break` or `break value`: leaves the innermost loop; a value only out of a `Loop`. It
    /// fits any expected type, as it never produces one.
    Break(Option<ExpressionId>),
    /// `continue`: starts the innermost loop's next iteration. It fits any expected type.
    Continue,
    /// `return` or `return value` in a function body: the value has the function's result type.
    /// It fits any expected type.
    Return(Option<ExpressionId>),
    /// A function used as a value (§1.5.10): the name of a function, of type `Fn`.
    FunctionRef(FunctionId),
    /// `callee(args)` where `callee` is a value of type `Fn`, not a named function.
    CallValue { callee: ExpressionId, args: Vec<ExpressionId> },
    /// `(a, b, ..)`: a tuple of the operands, lowest field first. Its type is `Tuple`.
    Tuple(Vec<ExpressionId>),
    /// `[a, b, ..]`: an array of the operands, all of one type. Its type is `Array`.
    Array(Vec<ExpressionId>),
    /// `[element; count]`: `count` copies of one value (§1.5.25).
    ArrayRepeat { element: ExpressionId, count: u64 },
    /// `S { x: a, y: b }` or `S(a, b)`: a struct of the arena, its fields in declaration order.
    StructOf { value_type: IrTypeId, fields: Vec<ExpressionId> },
    /// A variant of an enum of the arena with its fields in declaration order.
    VariantOf { value_type: IrTypeId, variant: u32, fields: Vec<ExpressionId> },
    /// `expression.field`, `expression.0`: field `index` of a struct or a tuple.
    Field { expression: ExpressionId, index: u32 },
    /// `expression[index]`: an element of an array; `index` has an integer type.
    Index { expression: ExpressionId, index: ExpressionId },
    /// `expression.len()`: the length of an array, a `UnsignedInteger<64>`.
    Length(ExpressionId),
    /// `matches!(expression, Enum::Variant ..)`: whether the enum value is variant `variant`. A `bool`.
    IsVariant { expression: ExpressionId, variant: u32 },
    /// Field `field` of variant `variant` of an enum value: defined where `IsVariant` holds.
    VariantField { expression: ExpressionId, variant: u32, field: u32 },
    /// The `Option<T>` made from the pair `(is, value)` that value code keeps (MD-67): `is` a
    /// `bool`, `value` a `T`.
    OptionPack { is: ExpressionId, value: ExpressionId },
    /// One half of an `Option<T>` as the pair: `Is` gives a `bool`, `Value` the `T`.
    OptionPart { option: ExpressionId, part: LevelPart },
    /// `T::default()` (H.8 rule 4): the type is the one written.
    Default(ValueType),
    /// `table_model(x, table, control)` (§22.2.15, PI-10): the interpolant of the `table` of `(abscissa,
    /// value)` samples, strictly increasing in the abscissa, read at `x`, an `f64`. The table and the
    /// control are elaboration constants, so the form holds them and the run only evaluates it.
    Table { x: ExpressionId, table: Vec<(IrReal, IrReal)>, control: TableControl },
    /// The derivative of the `Table` with the same `table` and `control` with respect to `x`: the slope of
    /// its interpolant at `x` (§22.2.15 rule 5). An `f64`.
    TableSlope { x: ExpressionId, table: Vec<(IrReal, IrReal)>, control: TableControl },
    /// `x[index]`: the value of one element of the array carrier `carrier`, `index` an integer expression (any
    /// integer; a run-time index past the end is a fault of the run, CV-25 AC 5). Typed as the carrier's `value_type`.
    CarrierElement { carrier: u32, index: ExpressionId },
    /// `x[index].prev()`: the value an element had before its last change; typed as the carrier's `value_type`.
    ElementPrevious { carrier: u32, index: ExpressionId },
    /// `x[index].changed()` read as a value in a reaction (§13 rule 9): a `bool`.
    ElementChanged { carrier: u32, index: ExpressionId },
    /// `s.others()` (§5.2.11): what the drives of the net but this body's own resolve to, of the type `V` of the
    /// `Resolved` carrier `carrier`.
    Others(u32),
    /// `resolve` of the present drives among the `drives` carriers of the resolver body (part II §4 rule 8), but
    /// `except` when it is `Some`. `by_count[k]` is the instance `resolve::<k>` of the net's `impl Resolve<X, V>`: it
    /// takes `[X; k]` and returns `V`, which is the type of the form. A drive is present when its `driving` byte is 1.
    Resolve { by_count: Vec<FunctionId>, drives: Vec<u32>, except: Option<u32> },
}

/// The control string of a `table_model` as the elaborator parsed it (§22.2.15 rules 2 to 4): the
/// interpolation, and the extrapolation at each end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableControl {
    /// The interpolation character.
    pub degree: TableDegree,
    /// What happens below the first abscissa.
    pub low: ValueExtrapolation,
    /// What happens above the last abscissa.
    pub high: ValueExtrapolation,
}

/// The interpolation of a `table_model`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableDegree {
    /// `D`: the closest sample, no interpolation.
    Closest,
    /// `1`: linear.
    Linear,
    /// `2`: a quadratic spline.
    Quadratic,
    /// `3`: a cubic spline.
    Cubic,
}

/// What a `table_model` does outside its table, at one end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueExtrapolation {
    /// `C`: the end value.
    Constant,
    /// `L`: the line of the end slope.
    Linear,
    /// `E`: an error, `E0705`, when `x` is outside the table.
    Error,
}

impl TableControl {
    /// The control string that parses to this control: the interpolation character then the two
    /// extrapolation characters.
    pub fn text(&self) -> String {
        let degree = match self.degree {
            TableDegree::Closest => 'D',
            TableDegree::Linear => '1',
            TableDegree::Quadratic => '2',
            TableDegree::Cubic => '3',
        };
        let end = |extrapolation: ValueExtrapolation| match extrapolation {
            ValueExtrapolation::Constant => 'C',
            ValueExtrapolation::Linear => 'L',
            ValueExtrapolation::Error => 'E',
        };
        format!("{degree}{}{}", end(self.low), end(self.high))
    }
}

impl Expression {
    /// The expressions the form evaluates directly, in evaluation order: not the statements of a
    /// block or a loop body (`Expression::statements`).
    pub fn operands(&self) -> Vec<ExpressionId> {
        match self {
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Param(_) | Expression::Probe { .. } | Expression::Environment(_) | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => Vec::new(),
            Expression::Carrier(_) | Expression::Flow { .. } | Expression::Previous(_) | Expression::ParamPrevious(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Noise(_) | Expression::Fired(_) | Expression::Continue | Expression::FunctionRef(_) => Vec::new(),
            Expression::Unary { expression, .. } | Expression::Cast { expression, .. } | Expression::LevelCast { expression, .. } => vec![*expression],
            Expression::Binary { lhs: a, rhs: b, .. } | Expression::Unwrap { is: a, value: b, .. } | Expression::Same { a, b } => vec![*a, *b],
            Expression::If { cond, then, otherwise } => vec![*cond, *then, *otherwise],
            Expression::Block { value, .. } => value.iter().copied().collect(),
            Expression::Call { args, .. } | Expression::Math { args, .. } => args.clone(),
            Expression::Closure { body, .. } => vec![*body],
            Expression::Method { receiver, args, .. } => [*receiver].into_iter().chain(args.iter().copied()).collect(),
            Expression::Limit { x, f, seed, .. } => [*x, *f].into_iter().chain(*seed).collect(),
            Expression::Stimulus { mag, phase, .. } => [*mag].into_iter().chain(*phase).collect(),
            Expression::SessionParameter { .. } => Vec::new(),
            Expression::Loop { .. } => Vec::new(),
            Expression::While { cond, .. } => vec![*cond],
            Expression::ForRange { low, high, .. } => vec![*low, *high],
            Expression::Break(value) | Expression::Return(value) => value.iter().copied().collect(),
            Expression::CallValue { callee, args } => [*callee].into_iter().chain(args.iter().copied()).collect(),
            Expression::Tuple(parts) | Expression::Array(parts) | Expression::StructOf { fields: parts, .. } | Expression::VariantOf { fields: parts, .. } => parts.clone(),
            Expression::ArrayRepeat { element, .. } => vec![*element],
            Expression::Field { expression, .. } | Expression::Length(expression) | Expression::IsVariant { expression, .. } | Expression::VariantField { expression, .. } => vec![*expression],
            Expression::OptionPack { is, value } => vec![*is, *value],
            Expression::OptionPart { option, .. } => vec![*option],
            Expression::Default(_) => Vec::new(),
            Expression::Table { x, .. } | Expression::TableSlope { x, .. } => vec![*x],
            Expression::Index { expression, index } => vec![*expression, *index],
            Expression::CarrierElement { index, .. } | Expression::ElementPrevious { index, .. } | Expression::ElementChanged { index, .. } => vec![*index],
            Expression::Others(_) | Expression::Resolve { .. } => Vec::new(),
        }
    }

    /// The statements the form runs: a block's, a loop's body; none for any other form.
    pub fn statements(&self) -> &[StatementId] {
        match self {
            Expression::Block { statements: body, .. } | Expression::Loop { body } | Expression::While { body, .. } | Expression::ForRange { body, .. } => body,
            _ => &[],
        }
    }
}

/// Which half of the `Option<bool>` of `x.level(k)` an `Expression::Level` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LevelPart {
    /// Whether the level is known: `true` for `Some`, `false` for `None`.
    Is,
    /// The level's value when it is known (`false` when it is not, the form `None` takes).
    Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Statement {
    Let { local: u32, initial_value: ExpressionId },
    Expression(ExpressionId),
    Contribute { branch: u32, quantity: QuantityRole, addends: Vec<Addend> },
    /// `carrier <- value;` or `carrier <- value after delay;`, in a reaction.
    Commit { carrier: u32, value: ExpressionId, after: Option<ExpressionId>, #[serde(default, skip_serializing_if = "Option::is_none")] target: Option<CommitTarget> },
    /// `emit("stream", f: value, …)`, in a reaction: one record of stream `stream` (its index
    /// in the body's streams). Counted with the commits in the reaction's statement numbering.
    Emit { stream: u32, fields: Vec<EmitField> },
    /// `emit("stream", f: value, …)` in the `analog` block: one record of the stream of trace
    /// site `site` (`Body::traces`), written when the statement executes.
    Trace { site: u32, fields: Vec<EmitField> },
    /// `bound_step(value);` at the top level of the `analog` block: the solver's next step is no
    /// longer than `value`, an `f64`. `site` numbers the statements of the body. `when` is the
    /// conjunction of the conditions the source wrote it under, a `bool` lowered standalone: a
    /// step whose solution did not execute the call (`when` false) is capped by nothing
    /// (§14.10.2). `None` for an unconditional call.
    BoundStep { site: u32, value: ExpressionId, when: Option<ExpressionId> },
    /// `place = value;`, or `place op= value;` when `op` is set (§1.5.12): the target is a place
    /// of a `mutable` local. Not an ABI statement: it writes a local, never the outside.
    Assign { place: Place, op: Option<BinaryOp>, value: ExpressionId },
}

/// The target of an assignment: a local and the projections that reach inside it (`s.f`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// The index of the local the assignment writes.
    pub local: u32,
    /// The steps from the local to the written part, outermost first; empty for the whole local.
    pub path: Vec<Projection>,
}

/// One step into a value from a place: a field of a struct or a tuple, by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Projection {
    /// `.n` or `.name`: the field at this index of a struct or a tuple.
    Field(u32),
    /// `[index]`: an element of an array, the index an expression of an integer type.
    Index(ExpressionId),
}

impl Place {
    /// The index expressions of the place's projections, outermost first.
    pub fn index_operands(&self) -> impl Iterator<Item = ExpressionId> + '_ {
        self.path.iter().filter_map(|step| match step {
            Projection::Index(index) => Some(*index),
            Projection::Field(_) => None,
        })
    }
}

impl Statement {
    /// The expressions the statement evaluates directly, in evaluation order: a commit's value
    /// before its delay, an emit's values in field order.
    pub fn operands(&self) -> Vec<ExpressionId> {
        match self {
            Statement::Let { initial_value, .. } => vec![*initial_value],
            Statement::Expression(e) => vec![*e],
            Statement::Assign { place, value, .. } => [*value].into_iter().chain(place.index_operands()).collect(),
            Statement::Contribute { addends, .. } => addends.iter().map(|a| a.value).collect(),
            Statement::Commit { value, after, target, .. } => {
                [*value].into_iter().chain(*after).chain(target.iter().flat_map(CommitTarget::index_operands)).collect()
            }
            Statement::BoundStep { value, when, .. } => [*value].into_iter().chain(*when).collect(),
            Statement::Emit { fields, .. } | Statement::Trace { fields, .. } => fields
                .iter()
                .filter_map(|f| match f {
                    EmitField::Value { value, .. } => Some(*value),
                    EmitField::Text { .. } => None,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuantityRole {
    Flow,
    Potential,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Addend {
    pub operator: Operator,
    pub negated: bool,
    pub value: ExpressionId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operator {
    Direct,
    Ddt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Not,
}

/// `And` and `Or` short-circuit, as in the source. `BitAnd`, `BitOr` and `BitXor` are the
/// non-short-circuit `&`, `|` and `^`, on `bool` or on integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    LessThan,
    LessEqual,
    GreaterThan,
    GreaterEqual,
    Eq,
    Ne,
    And,
    Or,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

impl BinaryOp {
    /// The operator's name as the checker's diagnostics spell it: the four comparisons keep the short
    /// names their messages always used (`Lt`, `Le`, `Gt`, `Ge`), the rest are the variant's name.
    pub fn diagnostic_name(&self) -> String {
        match self {
            BinaryOp::LessThan => "Lt".to_string(),
            BinaryOp::LessEqual => "Le".to_string(),
            BinaryOp::GreaterThan => "Gt".to_string(),
            BinaryOp::GreaterEqual => "Ge".to_string(),
            other => format!("{other:?}"),
        }
    }
}

/// The value methods an expression may call: the numeric rows of Appendix H.1 (integers) and
/// H.2 (`f64`). `Min`, `Max`, `Clamp`, `Signum` and `RemEuclid` take either; `Floor` through
/// `IsInfinite` are `f64` rows; `IntegerAbs` through `MulOverflows` are integer rows (`f64`'s `abs`
/// is `MathFn::Abs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueMethod {
    Min,
    Max,
    Clamp,
    Floor,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sinh,
    Cosh,
    Tanh,
    Powf,
    Powi,
    Log10,
    Log2,
    Ceil,
    Round,
    Trunc,
    Fract,
    Signum,
    RemEuclid,
    Hypot,
    IsNan,
    IsFinite,
    IsInfinite,
    IntegerAbs,
    Pow,
    SaturatingAdd,
    SaturatingSub,
    SaturatingMul,
    AddOverflows,
    SubOverflows,
    MulOverflows,
}

impl ValueMethod {
    /// The MSL name of the method: `sin` for `x.sin()`, `abs` for an integer's `x.abs()`.
    pub fn name(self) -> &'static str {
        match self {
            ValueMethod::Min => "min",
            ValueMethod::Max => "max",
            ValueMethod::Clamp => "clamp",
            ValueMethod::Floor => "floor",
            ValueMethod::Sin => "sin",
            ValueMethod::Cos => "cos",
            ValueMethod::Tan => "tan",
            ValueMethod::Asin => "asin",
            ValueMethod::Acos => "acos",
            ValueMethod::Atan => "atan",
            ValueMethod::Atan2 => "atan2",
            ValueMethod::Sinh => "sinh",
            ValueMethod::Cosh => "cosh",
            ValueMethod::Tanh => "tanh",
            ValueMethod::Powf => "powf",
            ValueMethod::Powi => "powi",
            ValueMethod::Log10 => "log10",
            ValueMethod::Log2 => "log2",
            ValueMethod::Ceil => "ceil",
            ValueMethod::Round => "round",
            ValueMethod::Trunc => "trunc",
            ValueMethod::Fract => "fract",
            ValueMethod::Signum => "signum",
            ValueMethod::RemEuclid => "rem_euclid",
            ValueMethod::Hypot => "hypot",
            ValueMethod::IsNan => "is_nan",
            ValueMethod::IsFinite => "is_finite",
            ValueMethod::IsInfinite => "is_infinite",
            ValueMethod::IntegerAbs => "abs",
            ValueMethod::Pow => "pow",
            ValueMethod::SaturatingAdd => "saturating_add",
            ValueMethod::SaturatingSub => "saturating_sub",
            ValueMethod::SaturatingMul => "saturating_mul",
            ValueMethod::AddOverflows => "add_overflows",
            ValueMethod::SubOverflows => "sub_overflows",
            ValueMethod::MulOverflows => "mul_overflows",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathFn {
    Exp,
    Ln,
    Sqrt,
    Abs,
}

/// Ordered as declared: the order of `Dependencies::environment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ValueEnvironment {
    Temperature,
    Gmin,
    SourceScale,
    /// `now()`: the simulation time, an `f64`. Read by `analog` and by reactions, never by a
    /// drive, an event guard or an `at` argument (abi.md §4.2).
    Time,
    /// `is_static()`: whether the analysis has no time axis, a `bool`. Read where `Time` is.
    Static,
    /// `freq()`: the analysis frequency in hertz, an `f64`; 0 outside an AC analysis (§14.4.4).
    /// An analog read: the ABI gives `FREQ` to analog functions only.
    Frequency,
    /// `analysis(kind)`: whether the running analysis is of this kind, a `bool` constant during
    /// the analysis (§14.4.1).
    Analysis(ValueAnalysisKind),
    /// Whether the run set its temperature, a `bool` constant during the analysis: with
    /// `Temperature` it is the pair of `temperature() -> Option<f64>` (§8.5.2). `Temperature`
    /// keeps its meaning: the run's temperature, the solver's 300.15 K when the run sets none.
    TemperatureGiven,
}

/// The analysis kinds `analysis(…)` names, ordered as declared (the order of `Dependencies::environment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ValueAnalysisKind {
    Dc,
    Transient,
    Ac,
    Noise,
}
