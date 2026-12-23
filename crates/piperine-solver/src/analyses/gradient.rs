//! Forward sensitivities of an operating point and of a transient (§23): what a host asks for ([`GradientRequest`]) and the run's
//! own copy of the derivatives ([`ForwardSensitivity`]).
//!
//! The derivatives follow the accepted steps as they were computed. They are solved after a step is accepted, on state of
//! their own, so no value, step size or iteration count of the run reads them.

use piperine_analog_solver::error::{AnalogError, SolverDomain};

use crate::circuit::result::{FlowTerm, Result};
use crate::protocol::{EventMotion, GradientView, NetId};

/// How one real of a param of an instance moves with a requested param.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamTangent {
    /// The path of the instance.
    pub label: String,
    /// The name of its param.
    pub param: String,
    /// Where the real is in the param's bytes.
    pub leaf: u32,
    /// Its derivative with respect to the requested param.
    pub value: f64,
}

/// One param a host asks the derivatives of.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientParam {
    /// Its name as the user wrote it: what an error names.
    pub name: String,
    /// Its value: what the step of a difference is relative to.
    pub value: f64,
    /// Every real that moves with it: itself, by 1, and each param derived from it, in any instance. The host has them, because
    /// only it knows how a design's params derive.
    pub moves: Vec<ParamTangent>,
}

/// A real a host prints that is no unknown.
#[derive(Clone, Debug, PartialEq)]
pub enum ObservedReal {
    /// The flow of a term.
    Flow(FlowTerm),
    /// A real of an operating-point variable.
    Variable {
        /// The path of the instance.
        instance: String,
        /// The name of the variable.
        name: String,
        /// Where the real is in the variable's bytes.
        leaf: u32,
    },
    /// A real of a discrete net.
    Net {
        /// The net.
        net: NetId,
        /// Where the real is in the net's bytes.
        leaf: u32,
    },
}

/// The derivatives a host asks a run for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GradientRequest {
    /// The params, in the order every result gives them.
    pub params: Vec<GradientParam>,
    /// The reals read beside the unknowns, in the order [`GradientView::observed`] takes them. The records of a run need no
    /// entry: each brings its own derivatives (`Sink::record_gradient`).
    pub observed: Vec<ObservedReal>,
}

/// The derivatives a run carries beside its values.
#[derive(Clone, Debug)]
pub struct ForwardSensitivity {
    /// What was asked.
    request: GradientRequest,
    /// How the time of the last accepted point moves.
    motion: EventMotion,
    /// The derivatives of the last accepted point.
    point: GradientView,
}

impl ForwardSensitivity {
    /// The derivatives `request` asks of an analysis, before its first point.
    pub fn new(request: GradientRequest) -> Result<ForwardSensitivity> {
        let sensitivity = ForwardSensitivity { motion: EventMotion::still(request.params.len()), point: GradientView::default(), request };
        Err(sensitivity.not_computed())
    }

    /// The refusal of a request nothing here computes yet: a run never leaves a derivative out in silence.
    fn not_computed(&self) -> AnalogError {
        let names = self.request.params.iter().map(|param| param.name.as_str()).collect::<Vec<_>>().join(", ");
        AnalogError::simple(SolverDomain::Sensitivity, format!("the gradients of a run with respect to {names} are not computed yet (gradients T19)"))
    }

    /// What was asked.
    pub fn request(&self) -> &GradientRequest {
        &self.request
    }

    /// The derivatives of the last accepted point.
    pub fn point(&self) -> &GradientView {
        &self.point
    }
}
