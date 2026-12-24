//! [`ExpressionRead`]: what a form reads by itself, apart from what its operands and statements read. The passes that follow
//! reads ask it, and its match names every form: a new one does not compile until it says what it reads.

use super::{Expression, ValueEnvironment};
use crate::ids::FunctionId;
use crate::model::Terminal;

/// What one expression reads by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionRead<'a> {
    /// Nothing: whatever it reads, its operands and statements do.
    Nothing,
    /// The local of this index.
    Local(u32),
    /// The param of this index.
    Param(u32),
    /// The value the param of this index held before its most recent change.
    ParamPrevious(u32),
    /// A value of the simulation environment.
    Environment(ValueEnvironment),
    /// The potential between two terminals.
    Probe {
        /// The positive terminal.
        plus: Terminal,
        /// The negative terminal.
        minus: Terminal,
    },
    /// The flow of the branch of this index.
    Flow(u32),
    /// The value of the carrier of this index, whole or an element.
    Carrier(u32),
    /// The value the carrier of this index, or an element of it, held before its most recent change.
    CarrierPrevious(u32),
    /// Whether an element of the carrier of this index changed.
    CarrierChanged(u32),
    /// What the other drives of the resolved carrier of this index hold.
    Others(u32),
    /// The drive carriers a resolution combines.
    Drives(&'a [u32]),
    /// A call of this function: what its body reads of the environment.
    Called(FunctionId),
    /// This function as a value: what its body reads of the environment.
    Named(FunctionId),
    /// The limiting site of this index.
    Limit(u32),
    /// The AC stimulus site of this index.
    Stimulus(u32),
    /// The rate of the derivative site of this index.
    Derivative(u32),
    /// The output of the delay site of this index.
    Delay(u32),
    /// The output of the convolution site of this index.
    Convolution(u32),
    /// The output of the last-accepted site of this index.
    LastAccepted(u32),
    /// The value of the noise source of this index.
    Noise(u32),
    /// The session parameter of this index.
    SessionParameter(u32),
    /// Whether the event of this index fired.
    Fired(u32),
}

impl Expression {
    /// What the form reads by itself.
    pub fn own_read(&self) -> ExpressionRead<'_> {
        match self {
            Expression::Local(local) => ExpressionRead::Local(*local),
            Expression::Param(param) => ExpressionRead::Param(*param),
            Expression::ParamPrevious(param) => ExpressionRead::ParamPrevious(*param),
            Expression::Environment(environment) => ExpressionRead::Environment(*environment),
            Expression::Probe { plus, minus } => ExpressionRead::Probe { plus: *plus, minus: *minus },
            Expression::Flow { branch } => ExpressionRead::Flow(*branch),
            Expression::Carrier(carrier) | Expression::CarrierElement { carrier, .. } => ExpressionRead::Carrier(*carrier),
            Expression::Previous(carrier) | Expression::ElementPrevious { carrier, .. } => ExpressionRead::CarrierPrevious(*carrier),
            Expression::ElementChanged { carrier, .. } => ExpressionRead::CarrierChanged(*carrier),
            Expression::Others(carrier) => ExpressionRead::Others(*carrier),
            Expression::Resolve { drives, .. } => ExpressionRead::Drives(drives),
            Expression::Call { function, .. } => ExpressionRead::Called(*function),
            Expression::FunctionRef(function) => ExpressionRead::Named(*function),
            Expression::Limit { site, .. } => ExpressionRead::Limit(*site),
            Expression::Stimulus { site, .. } => ExpressionRead::Stimulus(*site),
            Expression::Derivative(site) => ExpressionRead::Derivative(*site),
            Expression::Delay(site) => ExpressionRead::Delay(*site),
            Expression::Convolution(site) => ExpressionRead::Convolution(*site),
            Expression::LastAccepted(site) => ExpressionRead::LastAccepted(*site),
            Expression::Noise(source) => ExpressionRead::Noise(*source),
            Expression::SessionParameter { parameter, .. } => ExpressionRead::SessionParameter(*parameter),
            Expression::Fired(event) => ExpressionRead::Fired(*event),
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => ExpressionRead::Nothing,
            Expression::Unary { .. } | Expression::Binary { .. } | Expression::Same { .. } | Expression::Cast { .. } | Expression::LevelCast { .. } | Expression::Method { .. } | Expression::Math { .. } => ExpressionRead::Nothing,
            Expression::If { .. } | Expression::Block { .. } | Expression::Closure { .. } | Expression::CallValue { .. } | Expression::Dispatch { .. } | Expression::Panic { .. } | Expression::Ddx { .. } => ExpressionRead::Nothing,
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) => ExpressionRead::Nothing,
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } => ExpressionRead::Nothing,
            Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } => ExpressionRead::Nothing,
        }
    }
}
