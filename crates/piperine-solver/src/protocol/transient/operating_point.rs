//! The operating point of ABI Annex D over the two sides: start the discrete
//! side, settle its definitions, solve the equilibrium, run the instant; while the instant changed a
//! value the analog side reads, deliver it and solve again (a round, bounded:
//! `E0506` names the nets still changing); then fire `SETTLE` once.
//!
//! The rounds and the settle phase are one instant: each goes on at the microstep after the last (§16 O2), and the settle
//! phase at the last itself (§19 rule 1). What the settle phase changed stays out of the analog side until a time point
//! follows: a small-signal analysis linearizes the state the last round was solved with (§16.1 rule 4).

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use super::super::gradient::TangentSolve;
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
    /// `Ended::Finish` and a later `transient` does nothing. The time point completes first (§19 rule 5): its rounds
    /// go on until nothing `analog` reads changes, and its settle phase runs. In a run a host pauses, what it waits for is
    /// judged once, after the last round, and reported by the first `advance_until` after it: between two rounds a node
    /// voltage, and a net made from one, is an iterate, not a value.
    pub fn operating_point(&mut self) -> Result<Ended> {
        self.deliver_held_settle()?;
        let at = self.now_tick;
        let analysis = SideAnalysisKind::OperatingPoint;
        let unknowns = self.analog.has_unknowns();
        self.differentiate(TangentSolve::Start, None)?;
        self.start_discrete(at)?;
        self.act_at_start(at)?;
        self.land_previous_point_settle_commits(at);
        self.started = true;
        self.collect(analysis);
        self.samples.clear();
        let bound = SideHorizon { stop: at, crossing: at };
        if unknowns {
            self.settle_before_first_solve(at, bound)?;
        }
        let mut finish = self.solve_until_the_sides_agree(at, bound, unknowns)?;
        if unknowns && self.observe_variables()? {
            self.analog.refresh_variables()?;
        }
        // the settle phase follows the instant's last microstep: its records are stamped `(t, last)`
        self.discrete.reopen(at, false);
        let settled = self.run_whole_instant(at, bound, InstantMode { is_static: true, settle: true })?;
        if let Some(host) = &mut self.host {
            let discrete = &self.discrete;
            host.settled(at, |place, bytes| discrete.holds(place, bytes));
        }
        finish |= settled.finish;
        self.held_settle = Some(settled);
        self.view_point()?;
        self.collect(analysis);
        self.delivery.flush_all();
        if finish {
            self.finished = Some(self.now);
            return Ok(Ended::Finish(self.now));
        }
        Ok(Ended::StopTime)
    }

    /// Solves the continuous side and runs the instant `at` in turns until the discrete side hands the continuous one
    /// nothing new, within the bound of rounds; whether an instant finished the run.
    fn solve_until_the_sides_agree(&mut self, at: Tick, bound: SideHorizon, unknowns: bool) -> Result<bool> {
        let analysis = SideAnalysisKind::OperatingPoint;
        let mut rounds = 0u32;
        let mut finish = false;
        let quiet = InstantMode { is_static: true, settle: false };
        // Time does not advance in an operating point.
        loop {
            if unknowns {
                rounds += 1;
                self.delivery.revoke_warnings();
                self.observe_variables()?;
                let accepted = self.analog.equilibrium()?;
                self.keep_analog_warnings(analysis);
                let analog = &mut self.analog;
                self.delivery.keep_traces(analysis, |out| analog.drain_traces(out));
                self.differentiate(TangentSolve::Equilibrium, None)?;
                if rounds > 1 {
                    // §16 O2: a crossing between two rounds fires at the microstep after the one that caused the second
                    self.discrete.reopen(at, true);
                }
                for net in &accepted.fired {
                    self.discrete.fire(*net, at)?;
                }
                self.samples = accepted.samples;
            }
            let outcome = self.run_whole_instant(at, bound, quiet)?;
            finish |= outcome.finish;
            self.collect(analysis);
            if !unknowns || outcome.boundary.is_empty() {
                break;
            }
            if rounds >= self.options.max_rounds {
                let nets: Vec<String> = outcome.boundary.iter().map(|b| self.discrete.net_name(b.slot)).collect();
                self.delivery.flush_all();
                return Err(Self::too_many_rounds(self.options.max_rounds, &nets));
            }
            self.deliver(&outcome.boundary, Restart::None)?;
        }
        // what only a variable of the host reads makes no round: the variables are read again where the rounds ended
        Ok(finish)
    }

    /// The discrete side starts once per sweep (§16.1 rule 2): a later point goes on from the state the last left.
    fn start_discrete(&mut self, at: Tick) -> Result<()> {
        if self.started { self.discrete.continue_point(at) } else { self.discrete.start(at) }
    }

    /// §16 step 2: the definitions settle before the first solve, so it reads the settled state.
    fn settle_before_first_solve(&mut self, at: Tick, bound: SideHorizon) -> Result<()> {
        self.give_motion()?;
        let settled = self.discrete.settle_definitions(at, bound)?;
        if !settled.is_empty() {
            self.deliver(&settled, Restart::None)?;
        }
        self.move_slots(&[], false)
    }

    /// Delivers what the settle phase of the last operating point changed and committed: a time point follows it, whose
    /// solve reads both (§15 S2, S3; §16 O4), and the commits as a jump.
    pub(super) fn deliver_held_settle(&mut self) -> Result<()> {
        let Some(settled) = self.held_settle.take() else { return Ok(()) };
        let unknowns = self.analog.has_unknowns();
        if unknowns && !settled.boundary.is_empty() {
            self.deliver(&settled.boundary, Restart::None)?;
        }
        self.deliver_settle_boundary(unknowns, &settled)?;
        self.move_slots(&[], false)?;
        self.jump = JumpRetake::new(self.settle_delivered);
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
    /// followed by another point or a transient) are dropped: neither side reads them.
    pub fn end_sweep(&mut self) {
        self.discrete.drop_settle_commits();
        self.held_settle = None;
        self.settle_delivered = false;
    }
}
