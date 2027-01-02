//! The DC small-signal analyses between a source and a node: the transfer function and the
//! poles and zeros.

use piperine_solver::prelude::{AnalogVariable, PoleZeroOptions, PoleZeroResult, Solver, TransferFunctionAnalysisOptions};

use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::table::Table;

/// Runs a `tf` or a `pz` request.
pub(super) struct SmallSignalRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> SmallSignalRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        SmallSignalRunner { run }
    }

    /// The DC transfer function from the input source to the output node.
    pub(super) fn transfer_function(self) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let transfer = session.transfer()?;
        let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(transfer.output.clone()), output_ref: None, input: transfer.input.clone() };
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let result = solver
            .tf(options)
            .and_then(|mut tf| tf.solve())
            .map_err(|error| Failure::from_fault("tf", error, None, &design, session.tick_resolution()))?;
        rows.give(Table::transfer(&result));
        Ok(())
    }

    /// The poles and zeros of the transfer from the input source to the output node.
    pub(super) fn poles_and_zeros(self) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let transfer = session.transfer()?;
        let options = PoleZeroOptions { input: transfer.input.clone(), output: AnalogVariable::Node(transfer.output.clone()), output_ref: None };
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let roots = solver
            .pz(options)
            .and_then(|pz| Ok(PoleZeroResult { poles: pz.poles()?, zeros: pz.zeros()? }))
            .map_err(|error| Failure::from_fault("pz", error, None, &design, session.tick_resolution()))?;
        rows.give(Table::roots(&roots));
        Ok(())
    }
}
