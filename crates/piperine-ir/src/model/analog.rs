//! The sites of the analog block: the places a body's code asks the engine for a limit, a stimulus, a noise source or a trace.

use serde::{Deserialize, Serialize};

use crate::ids::ExpressionId;
use crate::model::IrOrigin;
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
    /// and the held value stays (ABI §6.2; specification §14.7.4). `None` for a `limit` at the top of the
    /// `analog` block and for every `ac_stim` site, which needs none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<ExpressionId>,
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

/// An `emit` in the `analog` block (§19 rule 4): one record at every
/// execution of the statement, at every Newton evaluation. Its index in the body's list is its identity.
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
