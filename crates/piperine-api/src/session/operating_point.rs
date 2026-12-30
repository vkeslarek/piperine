//! The operating point.

use piperine_solver::prelude::Solver;

use super::Session;
use super::gradients::PointGradients;
use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::table::{Table, TableCell};

/// Runs an `op` request.
pub(super) struct OperatingPointRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> OperatingPointRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        OperatingPointRunner { run }
    }

    /// Solves the operating point and tabulates the probes at it.
    pub(super) fn solve(self) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, held, mut rows } = self.run;
        // the terms of each printed branch that is no potential branch: a resistive one, a charge one or both
        let flows = session.probes.iter().map(|probe| probe.flow_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        let gradients = session.gradient_columns(&circuit)?;
        let request = gradients.as_ref().map(|columns| session.gradient_request(columns, &circuit)).transpose()?;
        if let Some(columns) = &gradients {
            session.begin_gradients(columns.value_names(), columns.params().to_vec());
        }
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let (result, view) = solver
            .dc()
            .and_then(|dc| PointGradients::solve(dc, request))
            .map_err(|error| Failure::from_fault("op", error, Some(0.0), &design, session.tick_resolution()))?;
        let circuit = solver.circuit();
        let net = |path: &str, range| Session::point_bytes(circuit, &held, path, range);
        // what a term adds to its branch at an equilibrium: its flow, and 0 for a charge, whose time derivative is zero there
        let term = |instance: &str, name: &str| circuit.bound().analog.accepted_flow(instance, name, true);
        let variable = |instance: &str, name: &str| circuit.bound().analog.variable(instance, name).cloned();
        let table = Table::operating_point(&session.probes, &result, &flows, &net, &term, &variable)?;
        let table = match gradients {
            Some(columns) => {
                let values: Vec<TableCell> = table.rows.iter().map(|row| row[1].clone()).collect();
                let derivatives = columns.by_signal(&values, &PointGradients::solved(view)?);
                table.beside(columns.value_names(), derivatives)
            }
            None => table,
        };
        rows.give(table);
        Ok(())
    }
}
