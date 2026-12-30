//! The S-parameters of an `sp` run: the scattering matrix between the ports the run names, over its frequencies.

use piperine_solver::prelude::{NodeIdentifier, Solver, SpOptions, SpPort};

use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::probe::Probe;
use crate::request::RequestGrid;
use crate::table::Table;

/// Runs an `sp` request.
pub(super) struct ScatteringRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> ScatteringRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        ScatteringRunner { run }
    }

    /// The scattering matrix between `ports`, each with its reference impedance of `z0`, from `from` to `to` hertz on `grid`,
    /// followed by the operating-point variables `print` names.
    pub(super) fn solve(self, ports: &[String], z0: &[f64], from: f64, to: f64, grid: RequestGrid) -> Result<(), Failure> {
        let ports = self.ports(ports, z0)?;
        self.refuse_other_entries()?;
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let options = SpOptions { ports, sweep: grid.sweep(from, to) };
        let probes = &session.probes;
        let mut header = Table::scattering_columns(options.ports.len());
        header.extend_columns(Table::held_columns(probes));
        rows.give(header);
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        // an operating-point variable holds its value at the operating point the sweep is linearized at (§21 rule 6)
        let solved = solver.sp(options).and_then(|mut sp| {
            sp.solve_sweep_observed(&mut |frequency, matrix, circuit| {
                let variable = |instance: &str, name: &str| circuit.bound().analog.variable(instance, name).cloned();
                let mut row = Table::scattering_row(frequency, matrix);
                rows.push_read(Table::operating_point_cells(probes, &variable).map(|cells| {
                    row.extend(cells);
                    row
                }));
            })
        });
        rows.finish()?;
        solved.map_err(|error| Failure::from_fault("sp", error, None, &design, session.tick_resolution()))?;
        Ok(())
    }

    /// The ports `entries` name, numbered from 1 in the order given, each with its impedance of `z0`. `P0010` naming both
    /// entries when two name one node.
    fn ports(&self, entries: &[String], z0: &[f64]) -> Result<Vec<SpPort>, Failure> {
        let mut named: Vec<(&str, SpPort)> = Vec::with_capacity(entries.len());
        for (entry, &reference_impedance) in entries.iter().zip(z0) {
            let node = self.port_node(entry)?;
            if let Some((other, _)) = named.iter().find(|(_, port)| port.node == node) {
                let message = format!("`ports` names one node twice, by `{other}` and by `{entry}`: each port is a node of its own");
                return Err(Failure::Host { code: "P0010", message });
            }
            let number = named.len() + 1;
            named.push((entry, SpPort { number, node, reference_impedance }));
        }
        Ok(named.into_iter().map(|(_, port)| port).collect())
    }

    /// The node the `ports` entry `entry` names, resolved as a `print` entry is: `E0801` when it names nothing of the
    /// design, `P0010` when it names anything that is not one analog node other than `gnd`.
    fn port_node(&self, entry: &str) -> Result<NodeIdentifier, Failure> {
        let ir = &self.run.design;
        let top = ir.top().path();
        let refused = || {
            let message = format!("`{entry}` is named by `ports`, but a port is a node to `gnd`: one analog node of the design that is not `gnd`, and no node pair, flow, discrete net or param");
            Failure::Host { code: "P0010", message }
        };
        let pair = entry.starts_with("v(") || entry.contains(',');
        if pair {
            return Err(refused());
        }
        match Probe::resolve_all(ir, top, entry)?.as_slice() {
            [Probe::Node { id, .. }] if !id.is_ground() => Ok(id.clone()),
            _ => Err(refused()),
        }
    }

    /// `E0801` naming the first `print` entry that is no operating-point variable: the table of an `sp` run is the matrix.
    fn refuse_other_entries(&self) -> Result<(), Failure> {
        let ir = &self.run.design;
        for entry in &self.run.session.spec.print {
            let probes = Probe::resolve_all(ir, ir.top().path(), entry)?;
            if probes.iter().any(|probe| !probe.is_held_variable()) {
                let message = format!("`{entry}` is named by `print`, but an `sp` run prints the S-matrix and operating-point variables only");
                return Err(Failure::Host { code: "E0801", message });
            }
        }
        Ok(())
    }
}
