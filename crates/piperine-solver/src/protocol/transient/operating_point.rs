//! The operating point of ABI Annex D over the two sides: start the discrete
//! side, settle its definitions, solve the equilibrium, run the instant; while the instant changed a
//! value the analog side reads, deliver it and solve again (a round, bounded:
//! `E0506` names the nets still changing); then fire `SETTLE` once.

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use super::super::sides::{AnalogSide, SideAnalysisKind, DigitalSide, SideHorizon, InstantMode, Restart, Tick};
use super::retake::JumpRetake;
use super::{Ended, Protocol};


impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// The `E0506` error: the rounds of an operating point exceeded `max`;
    /// `nets` names the nets still changing.
    fn too_many_rounds(max: u32, nets: &[String]) -> AnalogError {
        AnalogError::simple(
            SolverDomain::Dc,
            format!("E0506: the operating point did not settle in {max} rounds; nets still changing: {}", nets.join(", ")),
        )
    }

    /// Solves the operating point at the current time (ABI Annex D).
    /// A reaction that returns `FINISH` there ends the run: the result is
    /// `Ended::Finish` and a later `transient` does nothing. In a run a host pauses, what it waits for is judged once,
    /// after the last round, and reported by the first `advance_until` after it: between two rounds a node voltage, and
    /// a net made from one, is an iterate, not a value.
    pub fn operating_point(&mut self) -> Result<Ended> {
        let at = self.now_tick;
        let analysis = SideAnalysisKind::OperatingPoint;
        let unknowns = self.analog.has_unknowns();
        self.start_discrete(at)?;
        self.act_at_start(at)?;
        self.land_previous_point_settle_commits(at);
        self.started = true;
        self.collect(analysis);
        let mut rounds = 0u32;
        let mut finish = false;
        self.samples.clear();
        let quiet = InstantMode { is_static: true, settle: false };
        // Time does not advance in an operating point.
        let bound = SideHorizon { stop: at, crossing: at };
        if unknowns {
            self.settle_before_first_solve(at, bound)?;
        }
        loop {
            if unknowns {
                rounds += 1;
                self.delivery.revoke_warnings();
                let accepted = self.analog.equilibrium()?;
                self.keep_analog_warnings(analysis);
                let analog = &mut self.analog;
                self.delivery.keep_traces(analysis, |out| analog.drain_traces(out));
                for net in &accepted.fired {
                    self.discrete.fire(*net, at)?;
                }
                self.samples = accepted.samples;
            }
            let outcome = self.run_whole_instant(at, bound, quiet)?;
            finish |= outcome.finish;
            self.collect(analysis);
            if !unknowns || outcome.boundary.is_empty() || finish {
                break;
            }
            if rounds >= self.options.max_rounds {
                let nets: Vec<String> = outcome.boundary.iter().map(|b| self.discrete.net_name(b.slot)).collect();
                self.delivery.flush_all();
                return Err(Self::too_many_rounds(self.options.max_rounds, &nets));
            }
            self.analog.deliver(&outcome.boundary, Restart::None);
        }
        let settled = self.run_whole_instant(at, bound, InstantMode { is_static: true, settle: true })?;
        if unknowns && !settled.boundary.is_empty() {
            // A settle commit is read by the solve that arrives next (ABI Annex D).
            self.analog.deliver(&settled.boundary, Restart::None);
        }
        self.deliver_settle_boundary(unknowns, &settled);
        self.jump = JumpRetake::new(self.settle_delivered);
        if let Some(host) = &mut self.host {
            let discrete = &self.discrete;
            host.settled(at, |place, bytes| discrete.holds(place, bytes));
        }
        finish |= settled.finish;
        self.collect(analysis);
        self.delivery.flush_all();
        if finish {
            self.finished = Some(self.now);
            return Ok(Ended::Finish(self.now));
        }
        Ok(Ended::StopTime)
    }

    /// The discrete side starts once per sweep (§16.1 rule 2): a later point goes on from the state the last left.
    fn start_discrete(&mut self, at: Tick) -> Result<()> {
        if self.started { self.discrete.continue_point(at) } else { self.discrete.start(at) }
    }

    /// §16 step 2: the definitions settle before the first solve, so it reads the settled state.
    fn settle_before_first_solve(&mut self, at: Tick, bound: SideHorizon) -> Result<()> {
        let settled = self.discrete.settle_definitions(at, bound)?;
        if !settled.is_empty() {
            self.analog.deliver(&settled, Restart::None);
        }
        Ok(())
    }

    /// This protocol's operating point is the next point of a sweep whose discrete side already started.
    pub fn continue_sweep(mut self) -> Self {
        self.started = true;
        self
    }

    /// §15 S6: where time does not advance the next time point is the next sweep point, so the
    /// settle commits the previous point of a sweep held land at microstep 0 of this point's first
    /// instant. A transient's operating point holds none from before; the ones it makes land at the
    /// transient's first time point (§16 O4, through `Protocol::transient`).
    fn land_previous_point_settle_commits(&mut self, at: Tick) {
        self.discrete.land_settle_commits(at);
    }

    /// §15 S6: the settle commits of the last point of a sweep (or of an analysis that is not
    /// followed by another point or a transient) are dropped.
    pub fn end_sweep(&mut self) {
        self.discrete.drop_settle_commits();
        self.settle_delivered = false;
    }
}
