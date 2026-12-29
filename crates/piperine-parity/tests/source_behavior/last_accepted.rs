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
use piperine_parity::mixed_design::BuiltDesign;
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

#[test]
fn the_six_signals_of_the_meyer_charges_are_no_unknown() {
    // Part II §6 rule 19: each charge and each held capacitance is contributed once from values of the block and from `last_accepted` of
    // itself, which is no read within the solve: the body keeps the four nodes of its ports, as the transistor of the deck does
    let ir = ParityProject::new(&MeyerCharge::path("meyer_charge.msl")).elaborate(MeyerCharge::TOP).unwrap_or_else(|rejection| panic!("{rejection}"));
    let gate = ir.bodies().find(|body| body.name() == "MeyerGate").expect("the body MeyerGate");
    assert_eq!(gate.nodes().iter().map(|node| node.name.as_str()).collect::<Vec<_>>(), ["g", "d", "s", "b"]);
}

/// The design of `tests/operators/last_accepted_jump.msl`, run for 100 ns.
struct JumpRun {
    /// `(time, v(m), v(q))` at every point of the transient: the input of `last_accepted` and what `Hold` wrote from it.
    points: Vec<(f64, f64, f64)>,
    /// The jump solves the transient made.
    jump_steps: usize,
    /// What `Sample` committed on each clock edge: instant in ticks and the value.
    sampled: Vec<(i64, f64)>,
}

impl JumpRun {
    /// Runs `JumpBench`.
    fn take() -> JumpRun {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/last_accepted_jump.msl");
        let built = BuiltDesign::of(&ParityProject::new(&path), "JumpBench");
        let node = |name: &str| NodeIdentifier::Anonymous(built.ir.node_at(&format!("JumpBench.{name}")).expect("a node").id().index());
        let (seen, result) = built.run_with(100e-9, 1e-9);
        let (m, q) = (node("m"), node("q"));
        let points = result.iter().map(|step| (step.time(), step.get_node(&m).expect("v(m)"), step.get_node(&q).expect("v(q)"))).collect();
        let sampled = seen.series_of("JumpBench.s").into_iter().map(|(ticks, bytes)| (ticks, f64::from_le_bytes(bytes[..8].try_into().expect("an f64")))).collect();
        JumpRun { points, jump_steps: result.stats.jump_steps, sampled }
    }
}

#[test]
fn sm18_ac8_a_jump_solve_is_accepted_and_the_next_point_reads_its_value() {
    // §14.15.9: the zero-width solve at each clock edge is the last solution of its time point; it is accepted, so every
    // recorded point holds exactly the input of the point before it, the operating point holding the `None` default -1
    let run = JumpRun::take();
    assert!(run.jump_steps >= 5, "the clock makes jump solves: {}", run.jump_steps);
    assert_eq!(run.points[0].2, -1.0, "the operating point reads None");
    for pair in run.points.windows(2) {
        assert_eq!(pair[1].2, pair[0].1, "at {:e} s the held value is the input at {:e} s", pair[1].0, pair[0].0);
    }
}

#[test]
fn sm18_ac8_a_reaction_reads_the_value_of_the_solution_at_the_instant() {
    // §14.15.8, §14 rule 7: a reaction on a clock edge at `t` reads the named result in the solution at `t`: the value of the
    // last accepted point before `t`, which is what the analog read at `t` holds
    let run = JumpRun::take();
    let edges: Vec<&(i64, f64)> = run.sampled.iter().filter(|(ticks, _)| *ticks > 0).collect();
    assert!(edges.len() >= 5, "the reaction ran on the clock edges: {:?}", run.sampled);
    for (ticks, value) in edges {
        let time = *ticks as f64 * 1e-15;
        let before = run.points.iter().filter(|point| point.0 < time - 1e-13).last().expect("a point before the edge");
        assert_eq!(*value, before.1, "the edge at {time:e} s reads the input at {:e} s", before.0);
    }
}

/// The transients of `tests/operators/last_accepted_slope.msl`, whose loads have no value at time 0 away from an equilibrium.
struct SlopeRun;

impl SlopeRun {
    /// `(time, v(a))` along two transients of one circuit of `top`, one after the other.
    fn twice(top: &str) -> [Vec<(f64, f64)>; 2] {
        let mut running = ParityProject::new(&MeyerCharge::path("last_accepted_slope.msl")).compile(top).unwrap_or_else(|rejection| panic!("{rejection}"));
        let node = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.a")).expect("the node a").id().index());
        [(); 2].map(|()| {
            let mut options = TransientAnalysisOptions::new(10e-9, 1e-9);
            options.max_time_step = 1e-9;
            let result = running.circuit.transient(options, AnalysisContext::default()).and_then(|mut transient| transient.solve()).unwrap_or_else(|error| panic!("{top}: {error}"));
            result.iter().map(|step| (step.time(), step.get_node(&node).expect("v(a)"))).collect()
        })
    }
}

#[test]
fn a_value_no_solve_reads_stops_no_transient() {
    // the matrix takes its pattern from an assembly at time 0 that is no solve: `v / now()` is `0 / 0` there in every run, and the
    // slope since the last accepted point in the second, where `analysis(Transient)` still holds from the first
    for top in ["AverageBench", "SlopeBench"] {
        let [first, second] = SlopeRun::twice(top);
        assert!(first.last().is_some_and(|(_, voltage)| *voltage > 1.0), "{top}: {first:?}");
        assert_eq!(first, second, "{top}: the second run differs from the first");
    }
}
