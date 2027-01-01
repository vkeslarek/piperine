//! The DC sweep: one operating point per value of a param.

use std::sync::Arc;

use piperine_solver::prelude::Solver;

use super::{HostWrite, Session};
use super::gradients::PointGradients;
use super::run::AnalysisRun;
use crate::cancel::CancelToken;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::record::SweptPoint;
use crate::request::PointLimit;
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
    /// solved, stamped with the point (§19 rule 1). A `finish` ends the sweep at its point (§19 rule 5).
    pub(super) fn solve(self, from: f64, to: f64, step: f64) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let swept = session.swept.clone().ok_or_else(|| Failure::Backend("a dc run resolved no param to sweep".into()))?;
        // a request the host wrote itself has not passed by the request rules
        let count = PointLimit::sweep(from, to, step).map_err(|fault| fault.of_a_host())?;
        let (label, at, finished) = (Arc::<str>::from(swept.label()), delivery.point.clone(), delivery.finished.clone());
        // the terms of each printed branch that is no potential branch: a resistive one, a charge one or both
        let flows = session.probes.iter().map(|probe| probe.flow_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        let gradients = session.gradient_columns(&circuit)?;
        if let Some(columns) = &gradients {
            session.begin_gradients(columns.names().to_vec(), columns.column_params());
        }
        let mut header = Table::sweep_columns(&label, &session.probes);
        if let Some(columns) = &gradients {
            header = header.beside(columns.names().to_vec(), Vec::new());
        }
        rows.give(header);
        // one solver for the sweep, so that every point's records go to the run's one sink
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        for k in 0..count {
            // a design with no continuous unknown solves nothing, so the solver sees no cancel
            if session.spec.options.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                return Err(Failure::Cancelled);
            }
            let value = from + k as f64 * step;
            *at.borrow_mut() = Some(SweptPoint { name: label.clone(), value });
            HostWrite::one(&mut session.params, session.design.compiled(), solver.circuit_mut(), |write| Session::give_value(write, &design, &swept, &HostValue::Real(value)))?;
            // the values of this point, the swept one among them, are in the table by now
            let request = gradients.as_ref().map(|columns| session.gradient_request(columns, solver.circuit())).transpose()?;
            let (result, view) = solver
                .dc()
                // the settle commits of a point land at the next one (§15 S6)
                .and_then(|dc| PointGradients::solve(dc.as_a_sweep_point().followed_by_another_point(k + 1 < count).after_another_point(k > 0), request))
                .map_err(|error| Failure::from_fault("dc", error, None, &design, session.tick_resolution()))?;
            let circuit = solver.circuit();
            let held = session.held_params(circuit.bound().digital.plan(), &[])?;
            let net = |path: &str, range| Session::point_bytes(circuit, &held, path, range);
            // what a term adds to its branch at an equilibrium: its flow, and 0 for a charge, whose time derivative is zero there
            let term = |instance: &str, name: &str| circuit.bound().analog.accepted_flow(instance, name, true);
            let variable = |instance: &str, name: &str| circuit.bound().analog.variable(instance, name).cloned();
            let cells = Table::point(&session.probes, &result, &flows, &net, &term, &variable)?;
            let derivatives = gradients.as_ref().map(|columns| PointGradients::solved(view).map(|view| columns.beside(&cells, &view))).transpose()?;
            let mut row = Table::sweep_row(value, cells);
            row.extend(derivatives.into_iter().flatten());
            rows.push(row);
            if finished.borrow().is_some() {
                break;
            }
        }
        Ok(())
    }
}
