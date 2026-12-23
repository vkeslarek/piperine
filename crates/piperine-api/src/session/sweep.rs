//! The DC sweep: one operating point per value of a param.

use piperine_solver::prelude::Solver;

use super::Session;
use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::table::Table;

/// Runs a `dc` request.
pub(super) struct DcSweepRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> DcSweepRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        DcSweepRunner { run }
    }

    /// Sets the swept param to `from + k*step` (`Some` of it for an `Option` param) for every k while the point is not past
    /// `to`, and solves the operating point at each. The records of a point are delivered before the next point is
    /// solved, stamped with the time of an operating point, 0.
    pub(super) fn solve(self, from: f64, to: f64, step: f64) -> Result<Table, Failure> {
        let AnalysisRun { session, circuit, delivery, design, .. } = self.run;
        let swept = session.swept.as_ref().ok_or_else(|| Failure::Backend("a dc run resolved no param to sweep".into()))?;
        // the tolerance on k absorbs the rounding of `(to - from) / step` (a whole number of steps
        // that lands a hair under)
        let count = ((to - from) / step + 1e-9).floor() as usize + 1;
        let mut points = Vec::with_capacity(count);
        // the terms of each printed branch that is no potential branch: a resistive one, a charge one or both
        let flows = session.probes.iter().map(|probe| probe.flow_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        // one solver for the sweep, so that every point's records go to the run's one sink
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        for k in 0..count {
            let value = from + k as f64 * step;
            Session::set_swept(&mut session.params, session.design.compiled(), solver.circuit_mut(), &design, swept, value)?;
            let result = solver
                .dc()
                // the settle commits of a point land at the next one (§15 S6)
                .and_then(|dc| dc.followed_by_another_point(k + 1 < count).after_another_point(k > 0).solve())
                .map_err(|error| Failure::from_fault("dc", error, None, &design))?;
            let circuit = solver.circuit();
            let held = session.held_params(circuit.bound().digital.plan(), &[])?;
            let net = |path: &str| Session::discrete(circuit, path).or_else(|| Session::held_bytes(&held, path));
            // what a term adds to its branch at an equilibrium: its flow, and 0 for a charge, whose time derivative is zero there
            let term = |instance: &str, name: &str| circuit.bound().analog.accepted_flow(instance, name, true);
            let variable = |instance: &str, name: &str| circuit.bound().analog.var(instance, name).map(<[u8]>::to_vec);
            points.push((value, Table::point(&session.probes, &result, &flows, &net, &term, &variable)?));
        }
        Ok(Table::sweep(&swept.label(), &session.probes, points))
    }
}
