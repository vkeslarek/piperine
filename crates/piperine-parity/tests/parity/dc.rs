//! Scope: DC sweep parity: the current through `v1` of
//! a diode twin, solved at each sweep value of ngspice's export, agrees with ngspice's `i(v1)`
//! under `DC_CURRENT`, sign unchanged. `diode_iv` covers -1 V to 0.8 V; `diode_rev` covers
//! -1 V to -20 V, where the `gmin` shunt (1e-12 S times the bias) clears the current floor.
//!
//! Cause of the thin margin of `diode_iv`: ngspice's own Newton stop. Its worst point, 0.75 V, uses 0.369 of the bound, and the distance to the solution
//! of the diode's equation (found by bisection) is all on ngspice's side: ngspice 0.369, Piperine 0.0002. One input changed at a time in the netlist, with
//! the share of the bound that `i(v1)` then uses against the unchanged MSL twin: `reltol` 1e-6, 0.008; `abstol` 1e-15 or `vntol` 1e-9, 0.369 as before.
//! `gmin` is not the cause: at 1e-15 or 1e-11 it moves the reverse current alone and the twins part at -1 V (0.998 and 8.9), as they must when one side
//! has another shunt. Piperine's `reltol` at 1e-6 changes nothing. (ngspice 47, the twin run by the command line, 2026-12-24.)

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_solver::prelude::AnalysisContext;

/// One DC sweep comparison: the fixture, ngspice's export and the rows it prints.
struct Sweep {
    fixture: &'static str,
    export: &'static str,
    rows: usize,
}

impl Sweep {
    fn compare(&self) {
        let fixture = self.fixture;
        let reference = &Ngspice::from_environment().run(fixture);
        let mut bench = Bench::load(fixture);
        let source = bench.source("v1");
        let rows = match reference {
            NgspiceReference::Golden(golden) => {
                let rows = golden.real(self.export);
                golden.expect_rows(self.export, &rows, self.rows);
                rows
            }
            NgspiceReference::Skipped => vec![(0.8, 0.0)],
        };
        for (sweep, wanted) in rows {
            bench.set("v1", "dc", sweep);
            let result = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("{fixture}: solve at {sweep}: {error}"));
            let actual = result.get_branch(source.clone()).unwrap_or_else(|| panic!("{fixture}: no flow of v1 at {sweep}"));
            if let NgspiceReference::Golden(golden) = reference {
                let at = Point::new(fixture, "i(v1)", Coordinate::Sweep(sweep)).with_ngspice(golden.version());
                ToleranceContract::DC_CURRENT.assert(&at, wanted, actual);
            }
        }
    }
}

#[test]
fn diode_iv() {
    Sweep { fixture: "diode_iv", export: "diode_iv_sweep", rows: 37 }.compare();
}

#[test]
fn diode_rev() {
    Sweep { fixture: "diode_rev", export: "diode_rev_sweep", rows: 20 }.compare();
}
