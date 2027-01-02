//! The periodic steady state.

use piperine_solver::prelude::{PssAnalysisOptions, Solver};

use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::fourier::Fourier;
use crate::probe::Probe;
use crate::table::Table;

/// Runs a `pss` request.
pub(super) struct PeriodicRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> PeriodicRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        PeriodicRunner { run }
    }

    /// The orbit of a circuit driven with period `period`, after a transient of `tstab`.
    pub(super) fn solve(self, period: f64, tstab: f64, max_step: Option<f64>, print_step: Option<f64>) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, held, mut rows } = self.run;
        let mut options = PssAnalysisOptions::new(period).with_tstab(tstab);
        options.time_step = max_step;
        options.max_time_step = max_step;
        options.max_steps = session.spec.options.max_steps.map(|budget| budget as usize);
        options.ttol = session.spec.options.ttol;
        options.min_time_step = session.spec.options.dt_min;
        // a kept step of the orbit holds the operating-point variables a probe names (§21 rule 6)
        options.record_operating_point_variables = session.probes.iter().any(|probe| matches!(probe, Probe::OperatingPointVariable { .. }));
        // and the flow of each term of a printed branch that is no potential branch
        let flows = session.probes.iter().map(|probe| probe.flow_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        options.record_terms = flows.concat();
        // the orbit repeats every `period`: a fundamental that is no whole multiple of its frequency has no whole part of it
        if let Some(request) = &session.spec.fourier {
            Fourier::refuse_beside_orbit(request, period, session.context.tolerances.reltol)?;
        }
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let orbit = solver
            .pss(options)
            .and_then(|pss| pss.solve())
            .map_err(|error| Failure::from_fault("pss", error, None, &design, session.tick_resolution()))?;
        // the orbit starts at `tstab` and holds one period
        let table = Table::transient_with(&session.probes, &orbit.trace, &held, &flows)?;
        // the Fourier tables are of the orbit's own steps, whatever grid the run prints on
        if let Some(request) = &session.spec.fourier {
            let analog = session.probes.iter().filter(|probe| probe.is_analog_signal());
            let reltol = session.context.tolerances.reltol;
            session.outcome.fourier = analog.map(|probe| Fourier::of_orbit(&table, &probe.label(), request, period, reltol)).collect::<Result<Vec<_>, Failure>>()?;
        }
        // the orbit is whole once it is found: its rows are handed together
        rows.give(match print_step {
            Some(step) => table.on_grid(step, tstab, tstab + period)?,
            None => table,
        });
        Ok(())
    }
}
