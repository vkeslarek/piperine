//! `LIMIT` inputs: a reader of a
//! limit is linearized at the held iterate with Jacobian `g·p` and right side
//! `g·(x − x̂)` (C6); a limit beyond `1e-6 + 1e-4·|x|` vetoes convergence
//! (C7); `OWNS_CORRECTION` gets no correction and keeps the veto (C8); the
//! diode with limiting (the Book chapter "Writing a device") reaches the unlimited operating point from a 5 V
//! start; `LAST` and `AGE` follow the table of ABI §7.1; a limit no
//! function writes is answered `LAST` (A3).
//!
//! Numerically sensitive: stamps are computed here by hand.

use piperine_device_fixtures::analog::{RecordedCall, G_LIMIT, FixtureModules, VT};
use piperine_device_fixtures::assembly::Circuits;
use piperine_device_fixtures::assembly::{AssemblySolves};
use piperine_device_fixtures::examples::{K_B, LimitingDiode, Q};
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{SolveEnvironment, AnalogPlan, Assembly};
use piperine_analog_solver::math::linear::Stamp;

#[test]
fn a_limit_reader_is_linearized_at_the_held_iterate() {
    let (xa, xk, off) = (0.9, 0.2, -0.3);
    let mut assembly = LimitCircuits::clamp(off);
    let stamps = assembly.assemble_dc(&[xa, xk], AssemblySolves::at_rest()).expect("assemble");
    // By hand: x = 0.7, x̂ = 0.4; the reader reports G·x̂² with g = 2·G·x̂;
    // p = (1, −1). Value at x: G·x̂² + g·(x − x̂); Jacobian g·p.
    let x = xa - xk;
    let xh = x + off;
    let g = 2.0 * G_LIMIT * xh;
    let v = G_LIMIT * xh * xh + g * (x - xh);
    let rhs = -(v - (g * xa - g * xk));
    let (a, b) = AssemblySolves::dense(&stamps, 2);
    let rel = 1e-14;
    AssemblySolves::close(a[0][0], g, rel, "(a, a)");
    AssemblySolves::close(a[0][1], -g, rel, "(a, k)");
    AssemblySolves::close(a[1][0], -g, rel, "(k, a)");
    AssemblySolves::close(a[1][1], g, rel, "(k, k)");
    AssemblySolves::close(b[0], rhs, rel, "rhs(a)");
    AssemblySolves::close(b[1], -rhs, rel, "rhs(k)");
    assert_eq!(AssemblySolves::matrix_positions(&stamps).len(), 4);

    // With x̂ = x the correction vanishes: plain Norton at x.
    let mut assembly = LimitCircuits::clamp(0.0);
    let stamps = assembly.assemble_dc(&[xa, xk], AssemblySolves::at_rest()).expect("assemble");
    let g = 2.0 * G_LIMIT * x;
    let (a, b) = AssemblySolves::dense(&stamps, 2);
    AssemblySolves::close(a[0][0], g, rel, "(a, a) unlimited");
    AssemblySolves::close(b[0], -(G_LIMIT * x * x - (g * xa - g * xk)), rel, "rhs(a) unlimited");
}

#[test]
fn an_active_limit_vetoes_convergence() {
    // x = 0.7: the tolerance is 1e-6 + 1e-4·0.7 = 7.1e-5.
    for (off, vetoed) in [(0.0, false), (7.0e-5, false), (-7.0e-5, false), (7.2e-5, true), (-7.2e-5, true)] {
        let mut assembly = LimitCircuits::clamp(off);
        assembly.assemble_dc(&[0.9, 0.2], AssemblySolves::at_rest()).expect("assemble");
        let active = assembly.limiting_active();
        assert_eq!(!active.is_empty(), vetoed, "offset {off}: {active:?}");
        if vetoed {
            assert_eq!(active[0].instance, "top.lim");
            assert_eq!(active[0].input, "x");
            AssemblySolves::close(active[0].proposed, 0.7, 1e-15, "x");
            AssemblySolves::close(active[0].limited, 0.7 + off, 1e-15, "x̂");
        }
    }
}

#[test]
fn owns_correction_gets_no_correction_and_keeps_the_veto() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let (xa, xk) = (0.9, 0.2);
    for (off, vetoed) in [(0.0, false), (0.5, true)] {
        let o = Circuits::instance("own", m.owner, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![o], &net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(off));
        let stamps = assembly.assemble_dc(&[xa, xk], AssemblySolves::at_rest()).expect("assemble");
        // The function's own value and total partials, stamped as written.
        let v = G_LIMIT * (xa - xk) + 1e-3;
        let rhs = -(v - (G_LIMIT * xa - G_LIMIT * xk));
        let (a, b) = AssemblySolves::dense(&stamps, 2);
        assert_eq!(a, vec![vec![G_LIMIT, -G_LIMIT], vec![-G_LIMIT, G_LIMIT]], "offset {off}");
        AssemblySolves::close(b[0], rhs, 1e-14, "rhs(a)");
        AssemblySolves::close(b[1], -rhs, 1e-14, "rhs(k)");
        assert_eq!(!assembly.limiting_active().is_empty(), vetoed, "offset {off}");
    }
}

#[test]
fn a_limited_diode_reaches_the_unlimited_operating_point() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &["v1.f"]);
    let (vin, r, is) = (5.0, 1.0e3, 1.0e-14);
    let (top, mid, f) = (&n[0], &n[1], &n[2]);
    // n·k·T/q = VT: the limited diode and the plain one share one equation.
    let t = VT * Q / K_B;
    let solve = |limited: bool, start: f64| {
        let v = Circuits::instance("v1", m.voltage_source, vec![Circuits::at(top), Ground, Circuits::at(f)], vec![Discrete(0)]);
        let r1 = Circuits::instance("r1", m.resistor, vec![Circuits::at(top), Circuits::at(mid)], vec![Discrete(1)]);
        let d1 = if limited {
            Circuits::instance("d1", m.diode, vec![Circuits::at(mid), Ground], vec![Discrete(2), Discrete(3), Discrete(4), Discrete(5)])
        } else {
            Circuits::instance("d1", m.plain_diode, vec![Circuits::at(mid), Ground], vec![Discrete(2)])
        };
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![v, r1, d1], &net).expect("bind"));
        // The plain diode binds slots 0 to 2 only; n, cj0 and T are the limited one's.
        let slots = [(0, vin), (1, r), (2, is), (3, 1.0), (4, 0.0), (5, t)];
        for (slot, value) in slots.into_iter().take(if limited { 6 } else { 3 }) {
            assembly.set_discrete(slot, &Circuits::real_bytes(value));
        }
        let mut x0 = vec![0.0; AssemblySolves::size(&net)];
        x0[top.index().expect("top")] = vin;
        x0[mid.index().expect("mid")] = start;
        let x = AssemblySolves::solve_dc_with(&mut assembly, &net, &x0, &AssemblySolves::tight());
        assert!(assembly.limiting_active().is_empty(), "converged with no active limit");
        x[mid.index().expect("mid")]
    };
    // Both solves stop at the tight tolerances: under the defaults each stops
    // within 1e-3 relative of the root, along its own Newton path.
    let limited = solve(true, 5.0);
    let plain = solve(false, 0.0);
    assert!((limited - plain).abs() <= 1e-9, "limited vd = {limited} vs unlimited {plain}");
    let i_r = (vin - limited) / r;
    let i_d = is * ((limited / VT).exp() - 1.0);
    assert!((i_r - i_d).abs() < 1e-9, "i(r) = {i_r} vs i(d) = {i_d}");
}

#[test]
fn age_and_last_follow_the_table_of_the_abi() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let tr = Circuits::tagged("tr", m.tracker, 501, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![tr], &net).expect("bind"));
    let held = |c: &RecordedCall| (Circuits::real_of(&c.reads[2]), c.reads[3][0]);

    assembly.evaluate(&[0.75, 0.25], AssemblySolves::at_rest()).expect("evaluate");
    assembly.end_iteration();
    assembly.evaluate(&[1.0, 0.25], AssemblySolves::at_rest()).expect("evaluate");
    assembly.accept(&[1.25, 0.25], AssemblySolves::at_rest()).expect("accept");
    assembly.evaluate(&[1.25, 0.25], AssemblySolves::at_time(1e-9)).expect("evaluate");
    let c = RecordedCall::recorded(501);
    assert_eq!(c.len(), 4);
    assert_eq!(held(&c[0]), (0.0, 0), "none held before any solve");
    assert_eq!(held(&c[1]), (0.5, 2), "from the previous iteration");
    assert_eq!(held(&c[3]), (1.0, 1), "from the last accepted solution");

    // The diode's seed: STATIC with AGE = 1 starts again from vcrit; a
    // transient iteration limits against LAST.
    let t = VT * Q / K_B;
    let nvt = K_B * t / Q;
    let vcrit = nvt * (nvt / (std::f64::consts::SQRT_2 * 1e-14)).ln();
    let d = Circuits::instance("d1", m.diode, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(1), Discrete(2), Discrete(3)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![d], &net).expect("bind"));
    for (slot, value) in [(0, 1e-14), (1, 1.0), (2, 0.0), (3, t)] {
        assembly.set_discrete(slot, &Circuits::real_bytes(value));
    }
    assembly.accept(&[0.3, 0.0], AssemblySolves::at_rest()).expect("accept at 0.3 V");
    let held = |assembly: &mut Assembly, ambient: SolveEnvironment| {
        assembly.evaluate(&[1.5, 0.0], ambient).expect("evaluate");
        assembly.limiting_active()[0].limited
    };
    AssemblySolves::close(held(&mut assembly, AssemblySolves::at_rest()), LimitingDiode::limit_junction(1.5, vcrit, nvt, vcrit), 1e-15, "STATIC, AGE 1: seeded");
    AssemblySolves::close(held(&mut assembly, AssemblySolves::at_time(1e-9)), LimitingDiode::limit_junction(1.5, 0.3, nvt, vcrit), 1e-15, "AGE 1: against LAST");
}

#[test]
fn an_unevaluated_limit_answers_last() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(1, &[]);
    let r = Circuits::tagged("rd", m.reader, 601, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![r], &net).expect("bind"));
    let stamps = assembly.assemble_dc(&[0.8], AssemblySolves::at_rest()).expect("assemble");
    assert!(assembly.limiting_active().is_empty(), "LIMITED = PROPOSED: no veto");
    assembly.accept(&[0.8], AssemblySolves::at_rest()).expect("accept");
    assembly.assemble_dc(&[0.9], AssemblySolves::at_rest()).expect("assemble");
    let c = RecordedCall::recorded(601);
    assert_eq!(c.len(), 1, "VALUE stays LAST, so the reader is not called again");
    assert_eq!(Circuits::real_of(&c[0].reads[0]), 0.0, "VALUE = LAST, none held");
    let (a, b) = AssemblySolves::dense(&stamps, 1);
    assert_eq!((a, b), (vec![vec![0.0]], vec![0.0]), "2·LAST with no correction and no column");
}

#[test]
fn a_limit_that_reads_another_is_linearized_through_both() {
    let mut assembly = LimitCircuits::pair();
    let stamps = assembly.assemble_dc(&[0.5], AssemblySolves::at_rest()).expect("assemble");
    // By hand, k = 2: x = 1, x̂ = 0.9; y = k·x̂ = 1.8, ŷ = 2.1. With no limit y is k²·v = 2, so the term is k·ŷ² + 2k·ŷ·(2 − ŷ),
    // its slope 2k·ŷ·k². The function of `y` is listed before that of `x`, whose value it reads in the same iteration.
    let (value, slope) = (2.0 * 2.1 * 2.1 + 8.4 * (2.0 - 2.1), 8.4 * 4.0);
    let (a, b) = AssemblySolves::dense(&stamps, 1);
    AssemblySolves::close(a[0][0], slope, 1e-12, "the slope");
    AssemblySolves::close(b[0], -(value - slope * 0.5), 1e-12, "the right side");
}

#[test]
fn limits_that_read_each_other_are_refused() {
    let (net, n) = Circuits::netlist(1, &[]);
    let pair = Circuits::instance("top.pair", FixtureModules::all().limit_cycle, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let refused = AnalogPlan::bind(vec![pair], &net).expect_err("a cycle").to_string();
    assert!(refused.contains("top.pair") && refused.contains("written only after it"), "{refused}");
}

#[test]
fn a_param_a_limit_reads_reaches_the_term_through_it() {
    let mut assembly = LimitCircuits::pair();
    assembly.assemble_dc(&[0.5], AssemblySolves::at_rest()).expect("assemble");
    let stamps = assembly.param_stamps(0, &[(DiscretePinIndex::at(0), 1.0)], &[0.5], AssemblySolves::at_rest()).expect("stamps");
    // dx/dk = v = 0.5; dy/dk = x̂ + k·dx/dk = 1.9; dF/dk = ŷ² + 2k·ŷ·dy/dk
    let Some(Stamp::RightHandSide(_, found)) = stamps.first() else { panic!("no stamp: {stamps:?}") };
    AssemblySolves::close(*found, 2.1 * 2.1 + 8.4 * 1.9, 1e-12, "dF/dk");
}

/// The circuits the limit tests build.
pub struct LimitCircuits;

impl LimitCircuits {
    /// The two limits of `LimitPair` on unknown 0, with `k` 2.
    fn pair() -> Assembly {
        let (net, n) = Circuits::netlist(1, &[]);
        let pair = Circuits::instance("top.pair", FixtureModules::all().limit_pair, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![pair], &net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(2.0));
        assembly
    }

    /// A clamp between unknowns 0 and 1 whose held iterate is `x + off`.
    fn clamp(off: f64) -> Assembly {
        let m = FixtureModules::all();
        let (net, n) = Circuits::netlist(2, &[]);
        let c = Circuits::instance("top.lim", m.clamp, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![c], &net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(off));
        assembly
    }
}
