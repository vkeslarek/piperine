//! The expression and statement node set, its operators and the places a statement writes.

mod fault_forms;

use serde::{Deserialize, Serialize};

use crate::ids::{WideId, ExpressionId, FunctionId, StatementId, IrTypeId};
use crate::real::IrReal;
use crate::differentiate::Variable;
use crate::model::{CommitTarget, DispatchArm, EmitField, IrOrigin, Terminal, ValueType};

/// An expression together with its value type and source origin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionData {
    /// The expression form and its operands.
    pub(crate) kind: Expression,
    /// The type of the expression's result.
    pub(crate) value_type: ValueType,
    /// The source location from which the expression was lowered.
    pub(crate) origin: IrOrigin,
}

/// An IR expression, referring to operands and body records by their identifiers or indices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expression {
    /// An `f64` literal.
    Real(IrReal),
    /// A boolean literal.
    Bool(bool),
    /// The unit value `()`.
    Unit,
    /// A local value, by local index.
    Local(u32),
    /// A body or function parameter, by index.
    Param(u32),
    /// A unary operation on an expression.
    Unary {
        /// The operation to apply.
        operator: UnaryOp,
        /// The operand.
        expression: ExpressionId
    },
    /// A binary operation on two expressions.
    Binary {
        /// The operation to apply.
        operator: BinaryOp,
        /// The left operand.
        left: ExpressionId,
        /// The right operand.
        right: ExpressionId
    },
    /// `if cond { then } else { otherwise }`: runs the arm `cond` selects.
    If {
        /// The boolean selecting an arm.
        condition: ExpressionId,
        /// The expression evaluated when the condition holds.
        then: ExpressionId,
        /// The expression evaluated otherwise.
        otherwise: ExpressionId
    },
    /// A sequence of statements followed by an optional result expression.
    Block {
        /// Statements executed in order.
        statements: Vec<StatementId>,
        /// The result, or unit when absent.
        value: Option<ExpressionId>
    },
    /// A call to a named IR function.
    Call {
        /// The function to call.
        function: FunctionId,
        /// Arguments in parameter order.
        arguments: Vec<ExpressionId>
    },
    /// A call to a built-in mathematical function.
    Math {
        /// The mathematical function.
        function: MathFn,
        /// Arguments in parameter order.
        arguments: Vec<ExpressionId>
    },
    /// A closure represented by local parameter slots and a body expression.
    Closure {
        /// Local indices receiving the arguments.
        params: Vec<u32>,
        /// The expression evaluated on invocation.
        body: ExpressionId
    },
    /// The potential difference between two terminals.
    Probe {
        /// The positive terminal.
        plus: Terminal,
        /// The negative terminal.
        minus: Terminal
    },
    /// A value supplied by the simulation environment.
    Environment(ValueEnvironment),
    /// A limiting site and the expressions used to evaluate it.
    Limit {
        /// The body's limit-site index.
        site: u32,
        /// The value before limiting.
        unlimited: ExpressionId,
        /// The limiter function value.
        limiter: ExpressionId,
        /// The optional initial value.
        seed: Option<ExpressionId>
    },
    /// An AC stimulus site and its magnitude and optional phase.
    Stimulus {
        /// The body's stimulus-site index.
        site: u32,
        /// The stimulus magnitude.
        magnitude: ExpressionId,
        /// The optional stimulus phase.
        phase: Option<ExpressionId>
    },
    /// An integer literal; its `UnsignedInteger<N>` or `Integer<N>` type is the expression's type.
    Integer(i128),
    /// A float literal of a width other than `f64`: its IEEE 754 bit pattern; the expression's type
    /// (`f32`, `f16` or `f128`) is its format.
    FloatBits(u128),
    /// A literal of an integer type wider than 64 bits: an entry of the arena of wide constants.
    Wide(WideId),
    /// `expression as to`: among integer types and `f64`, or from `bool` to an integer type.
    Cast {
        /// The value to cast.
        expression: ExpressionId,
        /// The destination type.
        to: ValueType
    },
    /// `receiver.method(args)`: one of the closed set of value methods.
    Method {
        /// The method to invoke.
        method: ValueMethod,
        /// The receiver value.
        receiver: ExpressionId,
        /// Arguments after the receiver, in order.
        arguments: Vec<ExpressionId>
    },
    /// A read of a carrier of the body, by index; its type is the carrier's.
    Carrier(u32),
    /// `i(a, b)` of a branch the body drives with a potential contribution: the branch's flow,
    /// an `f64`, by branch index. The branch carries a potential contribution in the body.
    Flow {
        /// The body branch index.
        branch: u32
    },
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
    /// The output of the convolution site `k` of the body (`Body::convolutions`): an `f64`, read where
    /// a delay's output is.
    Convolution(u32),
    /// The output of the last-accepted site `k` of the body (`Body::last_accepted`): an `f64`, read where a delay's
    /// output is.
    LastAccepted(u32),
    /// The value of the noise source `k` of the body (`Body::noise_sources`): an `f64` that is 0
    /// in every solve and the source's unit-variance input in a noise sweep. Read in the `analog`
    /// block, a body `let` or an event argument; a reaction reads 0.
    Noise(u32),
    /// One read of the body's session parameter `parameter` (`Body::session_parameters`) that `simparam(name)` (§14.4)
    /// names: `Present` is whether the run gave it a value, a `bool`; `Value` is that value, an `f64` (0 when the run gave
    /// none). Constant during an analysis.
    SessionParameter {
        /// The index into the body's session parameters.
        parameter: u32,
        /// Which of the two reads the form makes.
        part: PresencePart
    },
    /// `fired(e)` in a reaction: whether the body's event `e` fired in this microstep (the
    /// `CHANGED` byte of its pin), a known `bool`.
    Fired(u32),
    /// Field `field` of variant `variant` of the enum value `expression` when the value is that variant, else a fault of
    /// the run naming `message` (`unwrap` and `expect`). Its type is the field's.
    Unwrap {
        /// The enum value.
        expression: ExpressionId,
        /// The variant whose field the form reads.
        variant: u32,
        /// The field index within the variant.
        field: u32,
        /// The fault message when the value is another variant.
        message: String
    },
    /// `panic(msg)` (§1 rule 11): a fault of the run naming the text `message` holds. It diverges, so its type is the
    /// one its position asks for.
    Panic {
        /// The message, a value of type `str`.
        message: ExpressionId,
        /// A `bool`, an integer or an `f64` whose text follows the message: the value a signal's `where` refused
        /// (§5.1.11). `None` for a `panic` of the source.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shown: Option<ExpressionId>
    },
    /// `same(a, b)` (§22.1.4): every level has the same value. `a` and `b` have one type; the
    /// result is a `bool`.
    Same {
        /// The first value.
        first: ExpressionId,
        /// The second value.
        second: ExpressionId
    },
    /// One read of `cast::<A, B>(expression)` (§22.1.3), the levels of `expression` under type `to`, which has the same
    /// number of levels: `Present` is whether they name a value of `to` (a tag that names no variant does not), a `bool`;
    /// `Value` is that value, of type `to` (the zero of `to` when they name none). `tags` lists the tags `to` decodes
    /// when it is an enum.
    LevelCast {
        /// The value whose levels are cast.
        expression: ExpressionId,
        /// The destination value type.
        to: ValueType,
        /// Valid destination enum tags, when the destination is an enum.
        tags: Option<Vec<i128>>,
        /// Which of the two reads the form makes.
        part: PresencePart
    },
    /// `loop { body }` (§1.8): runs `body` until a `Break`. Its type is its breaks' value type,
    /// `()` for a `break` with no value.
    Loop {
        /// Statements executed on each iteration.
        body: Vec<StatementId>
    },
    /// `while cond { body }`: runs `body` while `cond`, a `bool`, holds. Its type is `()`.
    While {
        /// The condition tested before each iteration.
        condition: ExpressionId,
        /// Statements executed on each iteration.
        body: Vec<StatementId>
    },
    /// `for local in low..high { body }`, `..=` when `inclusive`, walked from the top down when
    /// `reverse` (`.rev()`): `local` takes each integer of the range, `low` and `high` have one
    /// integer type. Its type is `()`.
    ForRange {
        /// The local index receiving each range value.
        local: u32,
        /// The lower bound.
        low: ExpressionId,
        /// The upper bound.
        high: ExpressionId,
        /// Whether the upper bound is included.
        inclusive: bool,
        /// Whether to traverse the range in reverse.
        reverse: bool,
        /// Statements executed on each iteration.
        body: Vec<StatementId>
    },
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
    CallValue {
        /// The function value to call.
        callee: ExpressionId,
        /// Arguments in parameter order.
        arguments: Vec<ExpressionId>
    },
    /// The dispatch of an elaboration value (P2.3): `value`, an enum over its leaves (`leaf_enums.rs`), runs the arm of the
    /// variant it holds, the arm's locals bound to the variant's fields. An arm is the body of its leaf: a `return` in it leaves
    /// the arm with a value of the dispatch's type.
    Dispatch {
        /// The enum over the leaves.
        value: ExpressionId,
        /// One arm per variant, in variant order.
        arms: Vec<DispatchArm>,
    },
    /// `(a, b, ..)`: a tuple of the operands, lowest field first. Its type is `Tuple`.
    Tuple(Vec<ExpressionId>),
    /// `[a, b, ..]`: an array of the operands, all of one type. Its type is `Array`.
    Array(Vec<ExpressionId>),
    /// `[element; count]`: `count` copies of one value (§1.5.25).
    ArrayRepeat {
        /// The value to repeat.
        element: ExpressionId,
        /// The number of elements.
        count: u64
    },
    /// `S { x: a, y: b }` or `S(a, b)`: a struct of the arena, its fields in declaration order.
    StructOf {
        /// The struct's arena type.
        value_type: IrTypeId,
        /// Field values in declaration order.
        fields: Vec<ExpressionId>
    },
    /// A variant of an enum of the arena with its fields in declaration order.
    VariantOf {
        /// The enum's arena type.
        value_type: IrTypeId,
        /// The variant's index in the enum.
        variant: u32,
        /// Field values in declaration order.
        fields: Vec<ExpressionId>
    },
    /// `expression.field`, `expression.0`: field `index` of a struct or a tuple.
    Field {
        /// The struct or tuple value.
        expression: ExpressionId,
        /// The field index.
        index: u32
    },
    /// `expression[index]`: an element of an array; `index` has an integer type.
    Index {
        /// The array value.
        expression: ExpressionId,
        /// The element index expression.
        index: ExpressionId
    },
    /// `expression.len()`: the length of an array, a `UnsignedInteger<64>`.
    Length(ExpressionId),
    /// `matches!(expression, Enum::Variant ..)`: whether the enum value is variant `variant`. A `bool`.
    IsVariant {
        /// The enum value to inspect.
        expression: ExpressionId,
        /// The variant index to test.
        variant: u32
    },
    /// Field `field` of variant `variant` of an enum value: defined where `IsVariant` holds.
    VariantField {
        /// The enum value to inspect.
        expression: ExpressionId,
        /// The variant index.
        variant: u32,
        /// The field index within the variant.
        field: u32
    },
    /// `table_model(x, table, control)` (§22.2.15): the interpolant of the `table` of `(abscissa,
    /// value)` samples, strictly increasing in the abscissa, read at `x`, an `f64`. The table and the
    /// control are elaboration constants, so the form holds them and the run only evaluates it.
    Table {
        /// The point at which to evaluate the interpolant.
        abscissa: ExpressionId,
        /// The ordered sample pairs.
        table: Vec<(IrReal, IrReal)>,
        /// Interpolation and extrapolation rules.
        control: TableControl
    },
    /// The derivative of order `order` (2 or more) of the interpolant of a `Table` at `x`: it is the derivative of a
    /// `TableSlope` for the second order and of the one below for the next. It is 0 for the closest sample and the line,
    /// and outside the table under `C` and `L`. An `f64`.
    TableDerivative {
        /// The point at which to evaluate the derivative.
        abscissa: ExpressionId,
        /// The order of the derivative, 2 or more.
        order: u32,
        /// The ordered sample pairs.
        table: Vec<(IrReal, IrReal)>,
        /// Interpolation and extrapolation rules.
        control: TableControl
    },
    /// The derivative of the `Table` with the same `table` and `control` with respect to `x`: the slope of
    /// its interpolant at `x` (§22.2.15 rule 5). An `f64`.
    TableSlope {
        /// The point at which to evaluate the slope.
        abscissa: ExpressionId,
        /// The ordered sample pairs.
        table: Vec<(IrReal, IrReal)>,
        /// Interpolation and extrapolation rules.
        control: TableControl
    },
    /// `ddx(value, variable)` (§14.2.3): the partial derivative of `value` against a probe or a branch flow of the body, of the type of
    /// `value`. The tangent pass (`Differentiation::of_block`) puts an ordinary expression in its place, so a finished IR holds none.
    Ddx {
        /// The value differentiated.
        value: ExpressionId,
        /// What it is differentiated against.
        variable: Variable
    },
    /// `x[index]`: the value of one element of the array carrier `carrier`, `index` an integer expression (any integer; a run-time index past the end is a fault of the run). Typed as the carrier's `value_type`.
    CarrierElement {
        /// The array carrier's index in the body.
        carrier: u32,
        /// The element index expression.
        index: ExpressionId
    },
    /// `x[index].prev()`: the value an element had before its last change; typed as the carrier's `value_type`.
    ElementPrevious {
        /// The array carrier's index in the body.
        carrier: u32,
        /// The element index expression.
        index: ExpressionId
    },
    /// `x[index].changed()` read as a value in a reaction (§13 rule 9): a `bool`.
    ElementChanged {
        /// The array carrier's index in the body.
        carrier: u32,
        /// The element index expression.
        index: ExpressionId
    },
    /// `s.others()` (§5.2.11): what the drives of the net but this body's own resolve to, of the type `V` of the
    /// `Resolved` carrier `carrier`.
    Others(u32),
    /// `resolve` of the present drives among the `drives` carriers of the resolver body (part II §4 rule 8), but
    /// `except` when it is `Some`. `by_count[k]` is the instance `resolve::<k>` of the net's `impl Resolve<X, V>`: it
    /// takes `[X; k]` and returns `V`, which is the type of the form. A drive is present when its `driving` byte is 1.
    Resolve {
        /// Resolver functions indexed by the number of present drives.
        by_count: Vec<FunctionId>,
        /// Indices of the drive carriers to consider.
        drives: Vec<u32>,
        /// The drive carrier index to exclude, if any.
        except: Option<u32>
    },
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
    /// block or a loop body (`Expression::statements`). The passes that only walk a form ask this and
    /// `statements`, so both name every variant: a new one does not compile until it says what it holds.
    pub fn operands(&self) -> Vec<ExpressionId> {
        match self {
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Param(_) | Expression::Probe { .. } | Expression::Environment(_) | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => Vec::new(),
            Expression::Carrier(_) | Expression::Flow { .. } | Expression::Previous(_) | Expression::ParamPrevious(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::Fired(_) | Expression::Continue | Expression::FunctionRef(_) => Vec::new(),
            Expression::Unary { expression, .. } | Expression::Cast { expression, .. } | Expression::LevelCast { expression, .. } => vec![*expression],
            Expression::Binary { left: a, right: b, .. } | Expression::Same { first: a, second: b } => vec![*a, *b],
            Expression::If { condition: cond, then, otherwise } => vec![*cond, *then, *otherwise],
            Expression::Block { value, .. } => value.iter().copied().collect(),
            Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => args.clone(),
            Expression::Closure { body, .. } => vec![*body],
            Expression::Method { receiver, arguments: args, .. } => [*receiver].into_iter().chain(args.iter().copied()).collect(),
            Expression::Limit { unlimited: x, limiter: f, seed, .. } => [*x, *f].into_iter().chain(*seed).collect(),
            Expression::Stimulus { magnitude: mag, phase, .. } => [*mag].into_iter().chain(*phase).collect(),
            Expression::SessionParameter { .. } => Vec::new(),
            Expression::Loop { .. } => Vec::new(),
            Expression::While { condition: cond, .. } => vec![*cond],
            Expression::ForRange { low, high, .. } => vec![*low, *high],
            Expression::Break(value) | Expression::Return(value) => value.iter().copied().collect(),
            Expression::CallValue { callee, arguments: args } => [*callee].into_iter().chain(args.iter().copied()).collect(),
            Expression::Dispatch { value, arms } => [*value].into_iter().chain(arms.iter().map(|arm| arm.body)).collect(),
            Expression::Tuple(parts) | Expression::Array(parts) | Expression::StructOf { fields: parts, .. } | Expression::VariantOf { fields: parts, .. } => parts.clone(),
            Expression::ArrayRepeat { element, .. } => vec![*element],
            Expression::Field { expression, .. } | Expression::Length(expression) | Expression::IsVariant { expression, .. } | Expression::VariantField { expression, .. } | Expression::Unwrap { expression, .. } => vec![*expression],
            Expression::Panic { message, shown } => std::iter::once(*message).chain(*shown).collect(),
            Expression::Ddx { value, .. } => vec![*value],
            Expression::Table { abscissa: x, .. } | Expression::TableSlope { abscissa: x, .. } | Expression::TableDerivative { abscissa: x, .. } => vec![*x],
            Expression::Index { expression, index } => vec![*expression, *index],
            Expression::CarrierElement { index, .. } | Expression::ElementPrevious { index, .. } | Expression::ElementChanged { index, .. } => vec![*index],
            Expression::Others(_) | Expression::Resolve { .. } => Vec::new(),
        }
    }

    /// The statements the form runs: a block's, a loop's body; none for any other form.
    pub fn statements(&self) -> &[StatementId] {
        match self {
            Expression::Block { statements: body, .. } | Expression::Loop { body } | Expression::While { body, .. } | Expression::ForRange { body, .. } => body,
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Param(_) | Expression::Probe { .. } | Expression::Environment(_) | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => &[],
            Expression::Carrier(_) | Expression::Flow { .. } | Expression::Previous(_) | Expression::ParamPrevious(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::Fired(_) | Expression::SessionParameter { .. } | Expression::Others(_) | Expression::Resolve { .. } => &[],
            Expression::Unary { .. } | Expression::Binary { .. } | Expression::Same { .. } | Expression::Cast { .. } | Expression::LevelCast { .. } | Expression::Method { .. } | Expression::If { .. } | Expression::Call { .. } | Expression::Math { .. } | Expression::Closure { .. } | Expression::Limit { .. } | Expression::Stimulus { .. } => &[],
            Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) | Expression::CallValue { .. } | Expression::Dispatch { .. } | Expression::Panic { .. } | Expression::Ddx { .. } => &[],
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } => &[],
            Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } => &[],
        }
    }

    /// The form over other statements ([`Expression::statements`]); a form that runs none is as it was.
    pub fn with_statements(self, statements: Vec<StatementId>) -> Expression {
        match self {
            Expression::Block { value, .. } => Expression::Block { statements, value },
            Expression::Loop { .. } => Expression::Loop { body: statements },
            Expression::While { condition, .. } => Expression::While { condition, body: statements },
            Expression::ForRange { local, low, high, inclusive, reverse, .. } => Expression::ForRange { local, low, high, inclusive, reverse, body: statements },
            other => other,
        }
    }

    /// The form with its operands replaced by `operands`, given in the order [`Expression::operands`] lists them; the
    /// statements of a block or a loop body are kept. `None` when `operands` has another count than the form's.
    pub fn with_operands(&self, operands: &[ExpressionId]) -> Option<Expression> {
        if operands.len() != self.operands().len() {
            return None;
        }
        let at = |index: usize| operands[index];
        let after = |index: usize| operands[index..].to_vec();
        Some(match self {
            Expression::Unary { operator, .. } => Expression::Unary { operator: *operator, expression: at(0) },
            Expression::Cast { to, .. } => Expression::Cast { expression: at(0), to: to.clone() },
            Expression::LevelCast { to, tags, part, .. } => Expression::LevelCast { expression: at(0), to: to.clone(), tags: tags.clone(), part: *part },
            Expression::Binary { operator, .. } => Expression::Binary { operator: *operator, left: at(0), right: at(1) },
            Expression::Unwrap { variant, field, message, .. } => Expression::Unwrap { expression: at(0), variant: *variant, field: *field, message: message.clone() },
            Expression::Panic { shown, .. } => Expression::Panic { message: at(0), shown: shown.map(|_| at(1)) },
            Expression::Ddx { variable, .. } => Expression::Ddx { value: at(0), variable: *variable },
            Expression::Same { .. } => Expression::Same { first: at(0), second: at(1) },
            Expression::If { .. } => Expression::If { condition: at(0), then: at(1), otherwise: at(2) },
            Expression::Block { statements, .. } => Expression::Block { statements: statements.clone(), value: operands.first().copied() },
            Expression::Call { function, .. } => Expression::Call { function: *function, arguments: after(0) },
            Expression::Math { function, .. } => Expression::Math { function: *function, arguments: after(0) },
            Expression::Closure { params, .. } => Expression::Closure { params: params.clone(), body: at(0) },
            Expression::Method { method, .. } => Expression::Method { method: *method, receiver: at(0), arguments: after(1) },
            Expression::Limit { site, seed, .. } => Expression::Limit { site: *site, unlimited: at(0), limiter: at(1), seed: seed.map(|_| at(2)) },
            Expression::Stimulus { site, phase, .. } => Expression::Stimulus { site: *site, magnitude: at(0), phase: phase.map(|_| at(1)) },
            Expression::While { body, .. } => Expression::While { condition: at(0), body: body.clone() },
            Expression::ForRange { local, inclusive, reverse, body, .. } => Expression::ForRange { local: *local, low: at(0), high: at(1), inclusive: *inclusive, reverse: *reverse, body: body.clone() },
            Expression::Break(_) => Expression::Break(operands.first().copied()),
            Expression::Return(_) => Expression::Return(operands.first().copied()),
            Expression::CallValue { .. } => Expression::CallValue { callee: at(0), arguments: after(1) },
            Expression::Dispatch { arms, .. } => Expression::Dispatch { value: at(0), arms: arms.iter().zip(after(1)).map(|(arm, body)| DispatchArm { environment: arm.environment.clone(), body }).collect() },
            Expression::Tuple(_) => Expression::Tuple(after(0)),
            Expression::Array(_) => Expression::Array(after(0)),
            Expression::StructOf { value_type, .. } => Expression::StructOf { value_type: *value_type, fields: after(0) },
            Expression::VariantOf { value_type, variant, .. } => Expression::VariantOf { value_type: *value_type, variant: *variant, fields: after(0) },
            Expression::ArrayRepeat { count, .. } => Expression::ArrayRepeat { element: at(0), count: *count },
            Expression::Field { index, .. } => Expression::Field { expression: at(0), index: *index },
            Expression::Length(_) => Expression::Length(at(0)),
            Expression::IsVariant { variant, .. } => Expression::IsVariant { expression: at(0), variant: *variant },
            Expression::VariantField { variant, field, .. } => Expression::VariantField { expression: at(0), variant: *variant, field: *field },
            Expression::Table { table, control, .. } => Expression::Table { abscissa: at(0), table: table.clone(), control: *control },
            Expression::TableSlope { table, control, .. } => Expression::TableSlope { abscissa: at(0), table: table.clone(), control: *control },
            Expression::TableDerivative { table, control, order, .. } => Expression::TableDerivative { abscissa: at(0), order: *order, table: table.clone(), control: *control },
            Expression::Index { .. } => Expression::Index { expression: at(0), index: at(1) },
            Expression::CarrierElement { carrier, .. } => Expression::CarrierElement { carrier: *carrier, index: at(0) },
            Expression::ElementPrevious { carrier, .. } => Expression::ElementPrevious { carrier: *carrier, index: at(0) },
            Expression::ElementChanged { carrier, .. } => Expression::ElementChanged { carrier: *carrier, index: at(0) },
            leaf => leaf.clone(),
        })
    }
}

/// Which of its two reads a form whose value may be absent makes (`SessionParameter`, `LevelCast`): the elaborator builds
/// the source's `Option` of the two, as it builds any enum value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresencePart {
    /// Whether the value is present: a `bool`.
    Present,
    /// The value when it is present, the zero of its type when it is not.
    Value,
}

/// An executable statement of a body, reaction or expression block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Statement {
    /// Bind a local to its initial value.
    Let {
        /// Index of the local being bound.
        local: u32,
        /// Expression evaluated to initialize the local.
        initial_value: ExpressionId
    },
    /// Evaluate an expression as a statement.
    Expression(ExpressionId),
    /// Contribute signed terms to a branch quantity in an analog block.
    Contribute {
        /// Index of the driven branch.
        branch: u32,
        /// Whether the contribution drives flow or potential.
        quantity: QuantityRole,
        /// The signed terms of the contribution.
        addends: Vec<Addend>
    },
    /// `carrier <- value;` or `carrier <- value after delay;`, in a reaction.
    Commit {
        /// Index of the carrier being written.
        carrier: u32,
        /// Value to commit.
        value: ExpressionId,
        /// Optional delay before the commit.
        after: Option<ExpressionId>,
        /// Optional projection into the carrier; absent for a whole-carrier commit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<CommitTarget>
    },
    /// `emit("stream", f: value, …)`, in a reaction: one record of stream `stream` (its index
    /// in the body's streams). Counted with the commits in the reaction's statement numbering.
    Emit {
        /// Index of the body's stream.
        stream: u32,
        /// Fields of the emitted record.
        fields: Vec<EmitField>
    },
    /// `emit("stream", f: value, …)` in the `analog` block: one record of the stream of trace
    /// site `site` (`Body::traces`), written when the statement executes.
    Trace {
        /// Index of the body's trace site.
        site: u32,
        /// Fields of the emitted record.
        fields: Vec<EmitField>
    },
    /// `bound_step(value);` at the top level of the `analog` block: the solver's next step is no
    /// longer than `value`, an `f64`. `site` numbers the statements of the body. `when` is the
    /// conjunction of the conditions the source wrote it under, a `bool` lowered standalone: a
    /// step whose solution did not execute the call (`when` false) is capped by nothing
    /// (§14.10.2). `None` for an unconditional call.
    BoundStep {
        /// Index of the bound-step site in the body.
        site: u32,
        /// Maximum next step.
        value: ExpressionId,
        /// Optional condition under which the bound applies.
        when: Option<ExpressionId>
    },
    /// `place = value;`, or `place op= value;` when `op` is set (§1.5.12): the target is a place
    /// of a `mutable` local. Not an ABI statement: it writes a local, never the outside.
    Assign {
        /// Local and projections to write.
        place: Place,
        /// Compound-assignment operation, or `None` for a plain assignment.
        operator: Option<BinaryOp>,
        /// Right-hand side of the assignment.
        value: ExpressionId
    },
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

impl Statement {
    /// The operands of the statement ([`Statement::operands`]), each to be written over in place.
    pub fn operands_mut(&mut self) -> Vec<&mut ExpressionId> {
        match self {
            Statement::Let { initial_value, .. } => vec![initial_value],
            Statement::Expression(expression) => vec![expression],
            Statement::Assign { place, value, .. } => [value].into_iter().chain(Projection::indexes_mut(&mut place.path)).collect(),
            Statement::Contribute { addends, .. } => addends.iter_mut().map(|addend| &mut addend.value).collect(),
            Statement::Commit { value, after, target, .. } => {
                let target = target.iter_mut().flat_map(|target| target.element.iter_mut().chain(Projection::indexes_mut(&mut target.path)));
                [value].into_iter().chain(after).chain(target).collect()
            }
            Statement::BoundStep { value, when, .. } => [value].into_iter().chain(when).collect(),
            Statement::Emit { fields, .. } | Statement::Trace { fields, .. } => fields
                .iter_mut()
                .filter_map(|field| match field {
                    EmitField::Value { value, .. } => Some(value),
                    EmitField::Text { .. } => None,
                })
                .collect(),
        }
    }
}

impl Projection {
    /// The index expressions of the steps `path`, outermost first, each to be written over in place.
    pub fn indexes_mut(path: &mut [Projection]) -> impl Iterator<Item = &mut ExpressionId> {
        path.iter_mut().filter_map(|step| match step {
            Projection::Index(index) => Some(index),
            Projection::Field(_) => None,
        })
    }
}

/// The branch quantity receiving a contribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuantityRole {
    /// The branch's flow quantity.
    Flow,
    /// The branch's potential quantity.
    Potential,
}

/// One signed term of an analog contribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Addend {
    /// Whether the value contributes directly or through its time derivative.
    pub operator: Operator,
    /// Whether this term is subtracted.
    pub negated: bool,
    /// Expression supplying the term's value.
    pub value: ExpressionId,
}

/// How an analog contribution term uses its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operator {
    /// Contributes the value directly.
    Direct,
    /// Contributes the time derivative of the value.
    Ddt,
}

/// A unary operation on a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    /// Arithmetic negation.
    Neg,
    /// Logical or bitwise negation.
    Not,
}

/// `And` and `Or` short-circuit, as in the source. `BitAnd`, `BitOr` and `BitXor` are the
/// non-short-circuit `&`, `|` and `^`, on `bool` or on integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    /// Addition (`+`).
    Add,
    /// Subtraction (`-`).
    Sub,
    /// Multiplication (`*`).
    Mul,
    /// Division (`/`).
    Div,
    /// Less than (`<`).
    LessThan,
    /// Less than or equal (`<=`).
    LessEqual,
    /// Greater than (`>`).
    GreaterThan,
    /// Greater than or equal (`>=`).
    GreaterEqual,
    /// Equality (`==`).
    Eq,
    /// Inequality (`!=`).
    Ne,
    /// Short-circuit logical AND (`&&`).
    And,
    /// Short-circuit logical OR (`||`).
    Or,
    /// Remainder (`%`).
    Rem,
    /// Non-short-circuit AND (`&`).
    BitAnd,
    /// Non-short-circuit OR (`|`).
    BitOr,
    /// Exclusive OR (`^`).
    BitXor,
    /// Left shift (`<<`).
    Shl,
    /// Right shift (`>>`).
    Shr,
}

impl BinaryOp {
    /// The operator's name as the checker's diagnostics spell it: the variant's full name (`LessEqual`),
    /// the spelling the transpiler prints.
    pub fn diagnostic_name(&self) -> String {
        format!("{self:?}")
    }
}

/// The value methods an expression may call: the numeric rows of Appendix H.1 (integers) and
/// H.2 (`f64`). `Min`, `Max`, `Clamp`, `Signum`, `RemEuclid` and `DivEuclid` take either; `Floor` through
/// `IsInfinite` are `f64` rows; `IntegerAbs` through `MulOverflows` are integer rows (`f64`'s `abs`
/// is `MathFn::Abs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueMethod {
    /// Smaller of the receiver and argument.
    Min,
    /// Larger of the receiver and argument.
    Max,
    /// Restrict the receiver to the given bounds.
    Clamp,
    /// Round down to an integral value.
    Floor,
    /// Sine.
    Sin,
    /// Cosine.
    Cos,
    /// Tangent.
    Tan,
    /// Inverse sine.
    Asin,
    /// Inverse cosine.
    Acos,
    /// Inverse tangent.
    Atan,
    /// Two-argument inverse tangent.
    Atan2,
    /// Hyperbolic sine.
    Sinh,
    /// Hyperbolic cosine.
    Cosh,
    /// Hyperbolic tangent.
    Tanh,
    /// Raise to a floating-point power.
    Powf,
    /// Raise to an integer power.
    Powi,
    /// Base-10 logarithm.
    Log10,
    /// Base-2 logarithm.
    Log2,
    /// Round up to an integral value.
    Ceil,
    /// Round to the nearest integral value.
    Round,
    /// Discard the fractional part.
    Trunc,
    /// Fractional part.
    Fract,
    /// Sign of the receiver.
    Signum,
    /// Euclidean remainder.
    RemEuclid,
    /// Euclidean length of the receiver and argument.
    Hypot,
    /// Test whether the receiver is NaN.
    IsNan,
    /// Test whether the receiver is finite.
    IsFinite,
    /// Test whether the receiver is infinite.
    IsInfinite,
    /// Integer absolute value.
    IntegerAbs,
    /// Integer exponentiation.
    Pow,
    /// Addition clamped to the integer type's bounds.
    SaturatingAdd,
    /// Subtraction clamped to the integer type's bounds.
    SaturatingSub,
    /// Multiplication clamped to the integer type's bounds.
    SaturatingMul,
    /// Test whether integer addition overflows.
    AddOverflows,
    /// Test whether integer subtraction overflows.
    SubOverflows,
    /// Test whether integer multiplication overflows.
    MulOverflows,
    /// Distance of the receiver and argument as the unsigned integer of the same width.
    AbsDiff,
    /// Addition modulo `2^N`.
    WrappingAdd,
    /// Subtraction modulo `2^N`.
    WrappingSub,
    /// Multiplication modulo `2^N`.
    WrappingMul,
    /// Zero bits above the highest set bit, as a `u32`.
    LeadingZeros,
    /// Zero bits below the lowest set bit, as a `u32`.
    TrailingZeros,
    /// Set bits, as a `u32`.
    CountOnes,
    /// Rotation toward the high end by a `u32` amount.
    RotateLeft,
    /// Rotation toward the low end by a `u32` amount.
    RotateRight,
    /// Euclidean quotient, of an integer or a float.
    DivEuclid,
    /// Magnitude of the receiver with the sign of the argument.
    Copysign,
    /// Receiver times the first argument plus the second, rounded once.
    MulAdd,
    /// Radians to degrees.
    ToDegrees,
    /// Degrees to radians.
    ToRadians,
    /// Real cube root.
    Cbrt,
    /// `exp(x) - 1`, exact near zero.
    ExpM1,
    /// `ln(1 + x)`, exact near zero.
    Ln1p,
    /// The receiver where it is finite, with every partial of it, else `0.0` with none. No source spells it: it is what the
    /// elaborator reads the input of a site through where the condition around its call does not hold (§14 rule 9), so a
    /// value the source never asked for there reaches no state and no matrix.
    FiniteOrZero,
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
            ValueMethod::AbsDiff => "abs_diff",
            ValueMethod::WrappingAdd => "wrapping_add",
            ValueMethod::WrappingSub => "wrapping_sub",
            ValueMethod::WrappingMul => "wrapping_mul",
            ValueMethod::LeadingZeros => "leading_zeros",
            ValueMethod::TrailingZeros => "trailing_zeros",
            ValueMethod::CountOnes => "count_ones",
            ValueMethod::RotateLeft => "rotate_left",
            ValueMethod::RotateRight => "rotate_right",
            ValueMethod::DivEuclid => "div_euclid",
            ValueMethod::Copysign => "copysign",
            ValueMethod::MulAdd => "mul_add",
            ValueMethod::ToDegrees => "to_degrees",
            ValueMethod::ToRadians => "to_radians",
            ValueMethod::Cbrt => "cbrt",
            ValueMethod::ExpM1 => "exp_m1",
            ValueMethod::Ln1p => "ln_1p",
            ValueMethod::FiniteOrZero => "finite_or_zero",
        }
    }
}

/// A mathematical function applied to expression arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathFn {
    /// Exponential function.
    Exp,
    /// Natural logarithm.
    Ln,
    /// Square root.
    Sqrt,
    /// Floating-point absolute value.
    Abs,
}

/// Ordered as declared: the order of `Dependencies::environment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ValueEnvironment {
    /// Run temperature in kelvin, or the solver's default when none was set.
    Temperature,
    /// Solver shunt conductance in siemens, including the current continuation step.
    Gmin,
    /// Scale factor for independent sources, including the current continuation step.
    SourceScale,
    /// `now()`: the simulation time, an `f64`. Read by `analog` and by reactions, never by a
    /// drive, an event guard or an `at` argument (ABI §7.1).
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
    /// `Temperature` it makes the value of `temperature() -> Option<f64>` (§8.5.2). `Temperature`
    /// keeps its meaning: the run's temperature, the solver's 300.15 K when the run sets none.
    TemperatureGiven,
}

/// The analysis kinds `analysis(…)` names, ordered as declared (the order of `Dependencies::environment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ValueAnalysisKind {
    /// DC analysis.
    Dc,
    /// Transient analysis.
    Transient,
    /// AC analysis.
    Ac,
    /// Noise analysis.
    Noise,
    /// A DC sweep: every point of it, not the operating point of `op` or of another analysis.
    DcSweep,
}
