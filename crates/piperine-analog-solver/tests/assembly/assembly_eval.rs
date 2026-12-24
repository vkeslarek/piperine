//! Evaluating analog functions: a function whose read bytes did not change is
//! not called (F3, C11); setting a discrete slot makes its readers run again
//! (C21); a non-finite value or seeded partial fails the solve naming
//! instance, cell and origin (A4, C12); ambient inputs carry the solve's
//! coordinates (C20); partials against params are not seeded in a Newton
//! solve; a device fault reaches the caller with its code and the instance.

use piperine_device_fixtures::analog::{RecordedCall, FixtureModules};
use piperine_device_fixtures::assembly::{AssemblySolves, Circuits};
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{SolveEnvironment, AnalogPlan, Assembly, DdtStage, JumpPosition};
use piperine_analog_solver::math::integration::TrBdf2Phase;

#[test]
fn a_clean_function_is_not_called() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 101, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(0)]);
    let res = Circuits::tagged("r1", m.counted, 102, vec![Circuits::at(&n[0]), Ground], vec![Discrete(1), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res], &net).expect("bind"));
    assembly.set_discrete(1, &Circuits::real_bytes(1e-3));
    assembly.set_discrete(2, &Circuits::real_bytes(1e3));

    let mut x = vec![0.5];
    for _ in 0..10 {
        assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    }
    assert_eq!(RecordedCall::recorded(101).len(), 1, "the source reads only its param: one call across ten iterations");
    assert_eq!(RecordedCall::recorded(102).len(), 1, "the resistor's pins did not move");

    x[0] = 0.75;
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(101).len(), 1, "the source does not read the pin that moved");
    let r = RecordedCall::recorded(102);
    assert_eq!(r.len(), 2, "the resistor runs again when a pin it reads moves");
    assert_eq!(Circuits::real_of(&r[1].reads[0]), 0.75);
}

#[test]
fn setting_a_discrete_slot_makes_its_readers_dirty() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 201, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(0)]);
    let res = Circuits::tagged("r1", m.counted, 202, vec![Circuits::at(&n[0]), Ground], vec![Discrete(1), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res], &net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(1e-3));
    assembly.set_discrete(2, &Circuits::real_bytes(1e3));
    let x = [0.5];
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(201).len(), 1);

    assembly.set_discrete(0, &Circuits::real_bytes(1e-3));
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(201).len(), 1, "the same bytes are no change (P2)");

    assembly.set_discrete(0, &Circuits::real_bytes(2e-3));
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    let s = RecordedCall::recorded(201);
    assert_eq!(s.len(), 2, "a reader of the slot runs again in the next solve");
    assert_eq!(Circuits::real_of(&s[1].reads[0]), 2e-3, "and reads the new bytes");
    assert_eq!(RecordedCall::recorded(202).len(), 1, "a function that does not read the slot stays clean");
}

#[test]
fn a_non_finite_value_names_instance_cell_and_origin() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let run = |mode: f64| {
        let f = Circuits::instance("top.x1", m.faulty, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![f], &net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(mode));
        assembly.evaluate(&[0.3, 0.1], EvalCircuits::dc()).map_err(|e| e.to_string())
    };
    assert!(run(0.0).is_ok());

    let err = run(1.0).expect_err("a NaN value");
    for part in ["top.x1", "term `i`", "fixture:faulty:T0", "NaN"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
    let err = run(2.0).expect_err("an infinite seeded partial");
    for part in ["top.x1", "partial 0 of term `i`", "fixture:faulty:T0", "inf"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
    assert!(run(3.0).is_ok(), "a partial against a param is not seeded, hence not read, in a Newton solve");
}

#[test]
fn the_matrix_pattern_judges_no_value_and_the_next_solve_does() {
    // Part VII §17.1 rule 4 is of a contribution or stamp of a solve. The pattern solves nothing: a NaN value (mode 1) and an
    // infinite partial (mode 2) give the positions a finite device (mode 0) stamps in an equilibrium and in a transient stage,
    // and the solve after it still fails naming the term
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let x = [0.3, 0.1];
    let circuit = |mode: f64| {
        let f = Circuits::instance("top.x1", m.faulty, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![f], &net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(mode));
        assembly
    };
    let mut finite = circuit(0.0);
    let wanted = AssemblySolves::matrix_positions(&finite.assemble_dc(&x, EvalCircuits::dc()).expect("an equilibrium"));
    assert!(!wanted.is_empty(), "the device stamps the matrix");
    let stage = DdtStage { phase: TrBdf2Phase::Trapezoidal, time_step: 1e-6, prev_time_step: 0.0, jump: JumpPosition::None };
    let moving = finite.assemble_tran(&x, AssemblySolves::at_time(1e-6), stage).expect("a stage");
    assert_eq!(AssemblySolves::matrix_positions(&moving), wanted, "a stage stamps the positions of an equilibrium");
    for mode in [0.0, 1.0, 2.0] {
        let mut assembly = circuit(mode);
        let pattern = assembly.pattern(&x, EvalCircuits::dc()).unwrap_or_else(|e| panic!("mode {mode}: {e}"));
        assert_eq!(AssemblySolves::matrix_positions(&pattern), wanted, "mode {mode}: every position, whatever the value there");
        let solved = assembly.assemble_dc(&x, EvalCircuits::dc()).map_err(|e| e.to_string());
        if mode == 0.0 {
            assert!(solved.is_ok(), "{solved:?}");
        } else {
            let error = solved.expect_err("a solve judges the value");
            assert!(error.contains("E0507") && error.contains("top.x1") && error.contains("term `i`"), "mode {mode}: {error}");
        }
    }
}

#[test]
fn a_device_fault_names_the_instance() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let f = Circuits::instance("top.x2", m.faulty, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![f], &net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(4.0));
    let err = assembly.evaluate(&[0.3, 0.1], EvalCircuits::dc()).expect_err("a fault").to_string();
    for part in ["top.x2", "function `i`", "code 7", "mode four"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
}

#[test]
fn ambient_inputs_carry_the_solve_coordinates() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(1, &[]);
    let p = Circuits::tagged("p1", m.probe, 301, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![p], &net).expect("bind"));
    let x = [0.2];

    let stepping = SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: 1e-6, source_scale: 0.25 };
    let at_rest = SolveEnvironment { gmin: 1e-12, source_scale: 1.0, ..stepping };
    let tran = SolveEnvironment { time: 2.5e-6, frequency: 0.0, is_static: false, equilibrium: false, gmin: 1e-12, source_scale: 1.0 };
    let sweep = SolveEnvironment { time: 0.0, frequency: 1.0e3, is_static: false, equilibrium: false, gmin: 1e-12, source_scale: 1.0 };
    for ambient in [stepping, at_rest, tran, sweep] {
        assembly.evaluate(&x, ambient).expect("evaluate");
    }
    let c = RecordedCall::recorded(301);
    assert_eq!(c.len(), 4, "each new coordinate is a changed input");
    let read = |i: usize| {
        let r = &c[i].reads;
        (Circuits::real_of(&r[1]), Circuits::real_of(&r[2]), r[3].clone(), Circuits::real_of(&r[4]), Circuits::real_of(&r[5]))
    };
    assert_eq!(read(0), (0.0, 0.0, vec![1], 1e-6, 0.25), "TIME 0 and STATIC 1 in an equilibrium solve");
    assert_eq!(read(1), (0.0, 0.0, vec![1], 1e-12, 1.0), "GMIN and SOURCE_SCALE at rest");
    assert_eq!(read(2), (2.5e-6, 0.0, vec![0], 1e-12, 1.0), "TIME is the solve's time");
    assert_eq!(read(3), (0.0, 1.0e3, vec![0], 1e-12, 1.0), "FREQ is the sweep point's frequency");
}

#[test]
fn params_are_not_seeded_in_a_newton_solve() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 401, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(1)]);
    let res = Circuits::tagged("r1", m.counted, 402, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res], &net).expect("bind"));
    assembly.set_discrete(2, &Circuits::real_bytes(1e3));
    assembly.evaluate(&[0.5], EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(401)[0].seed, vec![false], "d(i)/d(idc) is against a param");
    assert_eq!(RecordedCall::recorded(402)[0].seed, vec![true, true, false], "seeded against p and n, not against r");
}

/// The circuits the eval tests build.
pub struct EvalCircuits;

impl EvalCircuits {
    /// The dc helper `dc`.
    fn dc() -> SolveEnvironment {
        SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: 1e-12, source_scale: 1.0 }
    }
}
