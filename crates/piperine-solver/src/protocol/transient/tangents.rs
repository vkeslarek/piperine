//! The derivatives of a run as the owner moves them between its sides (§23.3): how an instant and its samples move goes from the
//! analog side to the discrete one before the instant runs, how the discrete values move goes back with every delivery, and
//! what a host reads of a point is put together once its instant is over. A run asked for no derivative does none of it.

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use super::super::gradient::{GradientView, InstantMotion, MissingReasons, Motion, PointMotions, TangentSolve};
use super::super::sides::{AnalogSide, DeliveredChange, DigitalSide, NetId, Restart, Tick};
use super::Protocol;

/// A real of a net among what the host reads beside the unknowns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ObservedNet {
    /// Its position in the request's list.
    pub(crate) position: usize,
    /// The net.
    pub(crate) net: NetId,
    /// Where the real is in the net's bytes.
    pub(crate) leaf: u32,
}

/// What the owner keeps of the derivatives a run carries.
#[derive(Debug)]
pub(crate) struct RunGradients {
    /// The reasons of the run, shared with both sides.
    reasons: MissingReasons,
    /// How many params the request has.
    params: usize,
    /// The nets the host reads.
    nets: Vec<ObservedNet>,
    /// How the last instant and its samples move.
    motion: InstantMotion,
    /// The derivatives of the last point.
    view: GradientView,
}

impl RunGradients {
    /// The derivatives with respect to `params` params, with the reasons `reasons`, of which the host reads the nets `nets`.
    pub(crate) fn new(params: usize, nets: Vec<ObservedNet>, reasons: MissingReasons) -> RunGradients {
        RunGradients { reasons, params, nets, motion: InstantMotion::default(), view: GradientView::default() }
    }

    /// The derivatives of the last point.
    pub(super) fn view(&self) -> &GradientView {
        &self.view
    }

    /// Puts the point together: what the analog side has of it and the nets the discrete side has.
    fn point(&mut self, mut point: PointMotions, discrete: &impl DigitalSide) -> Result<()> {
        for param in 0..self.params {
            for observed in &self.nets {
                let motion = discrete.real_motion(param, observed.net, observed.leaf);
                let place = point.observed.get_mut(param).and_then(|reals| reals.get_mut(observed.position));
                let (Some(motion), Some(place)) = (motion, place) else {
                    return Err(RunGradients::uncarried("the net of an observed real has no derivative in the discrete side"));
                };
                *place = motion;
            }
        }
        self.view = GradientView::new(point.unknowns, point.observed, self.reasons.all());
        Ok(())
    }

    /// The error of a side that does not carry what the run was asked for.
    fn uncarried(what: &str) -> AnalogError {
        AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: {what}"))
    }
}

impl<'s, D: DigitalSide, A: AnalogSide> Protocol<'s, D, A> {
    /// Carries `gradients` through the run; both sides were told of them.
    pub(crate) fn with_gradients(mut self, gradients: Option<RunGradients>) -> Protocol<'s, D, A> {
        self.gradients = gradients;
        self
    }

    /// The derivatives of the last point; `None` in a run asked for none.
    pub(crate) fn gradients(&self) -> Option<&GradientView> {
        self.gradients.as_ref().map(RunGradients::view)
    }

    /// Delivers `changed` to the analog side, and how the discrete values move from there on.
    pub(super) fn deliver(&mut self, changed: &[DeliveredChange], restart: Restart) -> Result<()> {
        self.analog.deliver(changed, restart);
        self.move_slots(changed, false)
    }

    /// Delivers the values `passed` an instant passed through, for the zero-width solve that reads them.
    pub(super) fn deliver_passed(&mut self, passed: &[DeliveredChange], restart: Restart) -> Result<()> {
        self.analog.deliver(passed, restart);
        self.move_slots(passed, true)
    }

    /// Tells the analog side how the discrete values it holds move, after `changed` was delivered: a value can move otherwise
    /// than before with its bytes as they were, so it is told after every instant.
    pub(super) fn move_slots(&mut self, changed: &[DeliveredChange], passed: bool) -> Result<()> {
        if self.gradients.is_none() || !self.analog.has_unknowns() {
            return Ok(());
        }
        let motions = self.discrete.slot_motions(passed)?;
        self.analog.take_motions(changed, &motions)
    }

    /// How the commits due at `tick` move; `None` when none is due there.
    pub(super) fn due_motion(&self, tick: Tick) -> Option<Vec<Motion>> {
        let due = self.gradients.is_some() && self.discrete.next_due() == Some(tick);
        due.then(|| self.discrete.due_motion()).flatten()
    }

    /// Has the analog side differentiate the solve it accepted last, and tells the discrete side how the instant at its end moves:
    /// before a crossing of it fires, since the firing moves with the instant.
    pub(super) fn differentiate(&mut self, solve: TangentSolve, due: Option<Vec<Motion>>) -> Result<()> {
        let Some(gradients) = &mut self.gradients else { return Ok(()) };
        gradients.motion = self.analog.differentiate(solve, due.as_deref())?;
        self.give_motion()?;
        // said once: a commit of the instant itself is certain again
        if let Some(gradients) = &mut self.gradients {
            gradients.motion.uncertain.clear();
        }
        Ok(())
    }

    /// Gives the discrete side the motion of the instant again, before each call that runs a part of it.
    pub(super) fn give_motion(&mut self) -> Result<()> {
        match &self.gradients {
            Some(gradients) => self.discrete.give_motion(&gradients.motion),
            None => Ok(()),
        }
    }

    /// Puts together what the host reads of the point whose instant is over.
    pub(crate) fn view_point(&mut self) -> Result<()> {
        let Some(gradients) = &mut self.gradients else { return Ok(()) };
        let point = self.analog.point_motions().ok_or_else(|| RunGradients::uncarried("the analog side carries no derivative"))?;
        gradients.point(point, &self.discrete)
    }
}
