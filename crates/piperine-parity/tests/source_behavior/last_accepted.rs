//! `last_accepted` from MSL source against ngspice (Part IV §14.15): the Meyer gate charge of a level 1 MOS transistor
//! written `q = q₋ + (v − v₋)(c + c₋)/2` with `last_accepted` of the charge, of the branch voltage and of the capacitance,
//! starting at `c · v` where it is `None`, follows ngspice-47's `mos1load.c` (lines 778-822) on the gate charging cell of
//! the SPICE models. The twin is `tests/operators/meyer_charge.msl`, the deck `tests/operators/meyer_charge.cir`, whose
//! options make ngspice's trajectory the converged one (the deck's header says why); the tolerance is the existing
//! `TRAN_VOLTAGE`, never a new one.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::project::ParityProject;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier, TransientAnalysisOptions};

/// The Meyer charge twin and its deck, under `tests/operators/`.
struct MeyerCharge;

impl MeyerCharge {
    /// The top module of the twin.
    const TOP: &'static str = "MeyerChargeBench";
    /// The name the deck's run and its export are reported under.
    const FIXTURE: &'static str = "meyer_charge";
    /// The rows the deck's export holds: every 1 ns from 0 to 400 ns (`tran 1n 400n 0 0.1n` printed by `interp`).
    const ROWS: usize = 401;
    /// The end of the deck's transient.
    const STOP: f64 = 400e-9;

    /// The file `name` under `tests/operators/`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators").join(name)
    }

    /// `(time, v(g))` of ngspice-47's run of the deck, at its exported times.
    fn reference() -> (Vec<(f64, f64)>, String) {
        let reference = Ngspice::from_environment().run_file(Self::FIXTURE, &Self::path("meyer_charge.cir"));
        let NgspiceReference::Golden(golden) = &reference else { panic!("ngspice is required for this comparison, it is not skipped") };
        let export = format!("{}_tran", Self::FIXTURE);
        let rows = golden.real(&export);
        golden.expect_rows(&export, &rows, Self::ROWS);
        (rows, golden.version().to_string())
    }

    /// `v(g)` along the twin's transient to [`STOP`](Self::STOP), its step capped at a tenth of the deck's 1 ns print step,
    /// which keeps the interpolation onto ngspice's times a decade under the contract (as the transient twins do).
    fn gate_voltage() -> Waveform {
        let mut running = ParityProject::new(&Self::path("meyer_charge.msl")).compile(Self::TOP).unwrap_or_else(|rejection| panic!("{rejection}"));
        let gate = running.ir.node_at(&format!("{}.g", Self::TOP)).expect("the node g").id().index();
        let gate = NodeIdentifier::Anonymous(gate);
        let mut options = TransientAnalysisOptions::new(Self::STOP, 0.1e-9);
        options.max_time_step = 0.1e-9;
        let result = running.circuit.transient(options, AnalysisContext::default()).expect("transient").solve().unwrap_or_else(|error| panic!("the transient does not solve: {error}"));
        let steps: Vec<_> = result.iter().collect();
        Waveform::new(steps.iter().map(|step| step.time()).collect(), steps.iter().map(|step| step.get_node(&gate).expect("v(g)")).collect())
    }
}

#[test]
fn sm18_ac8_mos1_s_meyer_charge_written_q_q() {
    // each of the three gate charges steps by the average of the capacitance at the present and the last accepted
    // point times the voltage step, from `c · v` at the operating point, as `mos1load.c` does; `v(g)` follows ngspice at every
    // exported time of the deck, from 0 to 400 ns, under `TRAN_VOLTAGE`.
    let (rows, version) = MeyerCharge::reference();
    let twin = MeyerCharge::gate_voltage();
    for (time, wanted) in rows {
        let actual = twin.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the twin's result"));
        let at = Point::new(MeyerCharge::FIXTURE, "v(g)", Coordinate::Time(time)).with_ngspice(&version);
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
    }
}
