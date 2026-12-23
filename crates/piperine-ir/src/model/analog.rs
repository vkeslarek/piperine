//! The sites of the analog block: the places a body's code asks the engine for a limit, a stimulus, a derivative, a delay, a noise source or a trace.

use serde::{Deserialize, Serialize};

use crate::ids::ExpressionId;
use crate::model::{IrOrigin, Local};
use crate::real::IrReal;

/// A `limit` or `ac_stim` site; its index in the body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogSite {
    /// Name of the site.
    pub name: String,
    /// Source location of the site.
    pub origin: IrOrigin,
    /// A `limit` read under a condition: the conjunction of the enclosing conditions, a `bool`
    /// lowered standalone (outside every condition). When it is false the limiter does not run
    /// and the held value stays (ABI §6.2, §14.7.4). `None` for a `limit` at the top of the
    /// `analog` block and for every `ac_stim` site, which needs none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<ExpressionId>,
}

/// A derivative site: a `ddt` whose result is read anywhere but as a whole addend of an
/// unconditional contribution (ABI §6.1). Its rate is the private continuous pin `d<k>.rate`,
/// an unknown that is 0 in an equilibrium solve, the integrator's derivative of `state` in a
/// transient step and `jω·state` in a sweep; `Expression::Derivative(k)` reads it. Its index in the
/// body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Derivative {
    /// Name of the derivative site.
    pub name: String,
    /// The differentiated quantity, an `f64`. It is evaluated at every accepted solution whatever
    /// control flow surrounds the `ddt` (§14 rule 9), so it reads nothing a condition set.
    pub state: ExpressionId,
    /// `ddt(x, abstol)`: the absolute tolerance of the state, an `f64` that reads no probe,
    /// carrier or clock (a constant or a param expression).
    pub abstol: Option<ExpressionId>,
    /// Source location of the derivative site.
    pub origin: IrOrigin,
}

/// A `delay(x, td, max)` (§14.6): its output is the private continuous pin `delay<k>.value`, an
/// unknown that is `x` in an equilibrium solve, `x(t - td)` read from history in a transient step
/// and `exp(-jω·td)·x` in a sweep; `Expression::Delay(k)` reads it. Its index in the body's list is its
/// identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DelaySite {
    /// Name of the delay site.
    pub name: String,
    /// The delayed quantity, an `f64`, evaluated at every accepted solution (§14 rule 9).
    pub input: ExpressionId,
    /// The delay time, an `f64` in seconds.
    pub time: ExpressionId,
    /// `delay(x, td, max)`: the longest delay the history keeps, an `f64` on the parameter cone.
    /// `None` bounds the history by `time` itself.
    pub maximum: Option<ExpressionId>,
    /// The locals the input, time and maximum bind (a closure's parameters, an `Option` method's bindings, their
    /// `let`s): a `Local` read in them indexes this list, not the body's, as a convolution site's closures do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locals: Vec<Local>,
    /// `delay(x, td, max, order)`: how the history is read between accepted points, folded at elaboration; `Linear` when the
    /// order is left out (§14.6).
    #[serde(default)]
    pub interpolation: HistoryInterpolation,
    /// Source location of the delay site.
    pub origin: IrOrigin,
}

/// How a `delay` reads its history between two accepted points: the variant of `std::core::DelayInterpolation` its `order`
/// names (§14.6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryInterpolation {
    /// The line through the two neighbouring points.
    #[default]
    Linear,
    /// The quadratic through the two neighbouring points and the point before them.
    Quadratic,
    /// The quadratic, or the line where the quadratic value leaves the range of the three points.
    Mixed,
}

/// A `convolve(x, K, steady, response, reltol, abstol)` (§14.14): its output is the private continuous
/// pin `convolution<k>.value`, an unknown that is `steady·x` in an equilibrium solve, the convolution of
/// the accepted history of `x` with the kernel in a transient step and `response(freq)·x` in a sweep;
/// `Expression::Convolution(k)` reads it. Its index in the body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvolutionSite {
    /// Name of the convolution site.
    pub name: String,
    /// The convolved quantity, an `f64`, evaluated at every accepted solution (§14 rule 9).
    pub input: ExpressionId,
    /// The kernel's second integral: a closure `Fn(f64) -> f64` of the lag, constant during an analysis.
    pub second_integral: ExpressionId,
    /// The kernel's integral, the gain for a constant signal: an `f64` constant during an analysis.
    pub steady: ExpressionId,
    /// The kernel's frequency response: a closure `Fn(f64) -> (f64, f64)` of the frequency in hertz.
    pub response: ExpressionId,
    /// The compaction tolerance relative to a sample's magnitude, an `f64` on the parameter cone;
    /// `None` takes the run's.
    pub relative_tolerance: Option<ExpressionId>,
    /// The absolute compaction tolerance, an `f64` on the parameter cone; `None` takes the run's.
    pub absolute_tolerance: Option<ExpressionId>,
    /// The locals the input, the steady gain and the two closures bind, their parameters, `let`s and bindings: a
    /// `Local` read in them indexes this list, not the body's, as a reaction's reads its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locals: Vec<Local>,
    /// Source location of the convolution site.
    pub origin: IrOrigin,
}

/// A `last_accepted(x)` (§14.15): its output is the private continuous pin `last_accepted<k>.value`, an unknown
/// that is the value `x` had at the last accepted solution (ABI §6.1.2); `Expression::LastAccepted(k)` reads it.
/// Its index in the body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastAcceptedSite {
    /// Name of the last-accepted site.
    pub name: String,
    /// The remembered quantity, an `f64`, evaluated at every accepted solution (§14 rule 9).
    pub input: ExpressionId,
    /// Source location of the last-accepted site.
    pub origin: IrOrigin,
}

/// A `noise(psd, name)` (§14.8): the `NOISE` input `noise:<k>`. Its value is 0 in every solve; a
/// noise sweep injects the partials against it with the power density `density`. Its index in
/// the body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoiseSource {
    /// Name of the noise source.
    pub name: String,
    /// The group the library reports the source's density under: the literal `name` argument
    /// found after inlining, `None` for an unnamed source (reported by instance path).
    pub group: Option<String>,
    /// The power spectral density, an `f64` evaluated only by a noise sweep (at its frequency).
    pub density: ExpressionId,
    /// Source location of the noise source.
    pub origin: IrOrigin,
}

/// A session parameter a body reads (`simparam`, §14.4): the `GLOBAL NAMED` pin `name`, one per
/// name in a body. Its index in the body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionParameter {
    /// Name of the session parameter.
    pub name: String,
    /// Source location of the session parameter read.
    pub origin: IrOrigin,
}

/// An `emit` in the `analog` block (§19 rule 4): one `TRACE` watch, written at every Newton
/// evaluation that executes the statement. Its index in the body's list is its identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceSite {
    /// The record stream the site writes (its index in `Body::streams`).
    pub stream: u32,
    /// Source location of the `emit` statement.
    pub origin: IrOrigin,
}

/// A `ddx` the elaborator differentiated (§14.2): the expression it stands for is already the
/// derivative, built by `Differentiation`; this records where it was written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartialDerivative {
    /// The probe or flow `ddx` differentiated against, as the source spells it.
    pub name: String,
    /// Source location of the `ddx`.
    pub origin: IrOrigin,
}

/// A `ddt` that is a whole addend of a contribution (an `Operator::Ddt` addend): the addend's
/// value and where its `ddt` was written, so a report names the `ddt` itself rather than its
/// argument (§17.2, `E0512`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WholeDerivative {
    /// The value of the addend: the `ddt`'s argument, as lowered.
    pub value: ExpressionId,
    /// The tolerance of the state in the truncation test, the `ABSTOL` of the nature of the carrier (§14.5.2); `None` for the
    /// session's `chgtol`.
    pub abstol: Option<IrReal>,
    /// Source location of the `ddt`.
    pub origin: IrOrigin,
}

/// A module placed in an expression whose node or `analog` statements joined this body (Appendix
/// C.1.1): `name` is the placement's name in the body (`lag`, `Lag$1`), `module` the placed
/// module. The IR keeps the walkable record so a reader sees what was placed where.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hoisted {
    /// Name of the placement in the body.
    pub name: String,
    /// Name of the placed module.
    pub module: String,
    /// Source location of the placement.
    pub origin: IrOrigin,
}
