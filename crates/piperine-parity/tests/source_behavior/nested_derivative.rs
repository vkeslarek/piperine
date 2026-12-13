//! A `ddt` of a `ddt`, and a `ddt` of that, run from MSL source (Part IV §14.5.1: the argument of `ddt` is any `f64`
//! expression): inline on a ramp, a parabola, a cubic and a sine, summed over a `for` of constant trip count, under and
//! around `ddx`, and on a still node, each against the closed form of its derivative, and against ngspice-47's cascade
//! of ideal differentiators where ngspice runs it. The twin is `tests/structure/nested_derivative.msl`, the decks
//! `tests/structure/nested_derivative.cir` and `tests/structure/nested_sine.cir`; the tolerance is the existing
//! `TRAN_VOLTAGE`, never a new one.
//!
//! The operating point holds every derivative at 0 (§16.2), so a derivative that another `ddt` reads steps at the start
//! of the motion. A `ddt` that reads one takes its first sample where the derivatives it reads are formed in full
//! (§17.2 Resolution "a derivative of a derivative"): its value is held at 0 until then and is first order for one step
//! after. That start, two accepted steps under a `ddt` of a `ddt` and four under a `ddt` of that, is no value of the
//! closed form; every point after it is compared. A chain carries across a restart that changes nothing it reads, and
//! differentiates a corner as a jump; a derivative whose rounding would exceed the run's tolerance, and one of a node a
//! capacitor integrates from a derivative, stop the run with `E0512`; a `ddt` of a `ddt` of an RC node keeps the companion.
#![cfg(unix)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::project::ParityProject;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{NodeIdentifier, Solver, TransientAnalysisOptions};

/// One transient of a bench of `tests/structure/nested_derivative.msl`.
#[derive(Clone, Copy)]
struct Run {
    /// The bench.
    top: &'static str,
    /// The step cap: 10 µs on the polynomials, 1 µs on the sine.
    step: f64,
    /// The accepted points before the derivative is formed: the operating point and the start of the motion.
    start: usize,
}

impl Run {
    /// The end of every transient.
    const STOP: f64 = 1e-3;
    /// The points of a `ddt` of a `ddt` before its derivative is formed: the operating point and two steps.
    const TWICE: usize = 3;
    /// The points of a `ddt` of a `ddt` of a `ddt` before its derivative is formed: the operating point and four steps.
    const THRICE: usize = 5;
    /// The angular frequency of the sine drive, 2π·1 kHz.
    const OMEGA: f64 = 2.0 * PI * 1e3;

    /// `top` of a `ddt` of a `ddt` on a polynomial drive, at the 10 µs cap.
    fn twice(top: &'static str) -> Run {
        Run { top, step: 10e-6, start: Self::TWICE }
    }

    /// `top` of a `ddt` of a `ddt` of a `ddt` on a polynomial drive, at the 10 µs cap.
    fn thrice(top: &'static str) -> Run {
        Run { top, step: 10e-6, start: Self::THRICE }
    }

    /// The same run at the 1 µs cap of the sine.
    fn on_sine(self) -> Run {
        Run { step: 1e-6, ..self }
    }

    /// The same run at the cap `step`.
    fn capped(self, step: f64) -> Run {
        Run { step, ..self }
    }

    /// The error the transient stops with; panics when it completes.
    fn refusal(&self) -> String {
        let built = BuiltDesign::of(&ParityProject::new(&Self::path("nested_derivative.msl")), self.top);
        let circuit = built.compiled.circuit().expect("the circuit binds");
        let mut options = TransientAnalysisOptions::new(Self::STOP, self.step);
        options.max_time_step = self.step;
        let mut solver = Solver::new(circuit).with_tran_opts(options).build();
        match solver.tran().expect("the transient sets up").solve() {
            Ok(_) => panic!("{}: the transient completes, it is refused", self.top),
            Err(error) => format!("{error:#}"),
        }
    }

    /// The file `name` under `tests/structure/`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure").join(name)
    }

    /// `(time, v(o))` at every accepted point of the transient, the operating point first.
    fn output(&self) -> Vec<(f64, f64)> {
        let built = BuiltDesign::of(&ParityProject::new(&Self::path("nested_derivative.msl")), self.top);
        let o = NodeIdentifier::Anonymous(built.ir.node_at(&format!("{}.o", self.top)).expect("the node o").id().index());
        let (_, result) = built.run_with(Self::STOP, self.step);
        result.iter().map(|point| (point.time(), point.get_node(&o).expect("v(o)"))).collect()
    }

    /// Asserts that every point after the start is `closed(t)` volts, and returns the points.
    fn holds(&self, closed: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        let points = self.output();
        assert!(points.len() > 50, "{}: the transient takes steps: {points:?}", self.top);
        for (time, value) in points.iter().skip(self.start) {
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(self.top, "v(o)", Coordinate::Time(*time)), closed(*time), *value);
        }
        points
    }

    /// Asserts that the transient follows the export `name` of the deck `deck` at every exported time from ten steps of
    /// the cap to the end of the run: ngspice's own start of the motion, its step growing from 10 ns to the cap and each
    /// change of step carried through the differentiators, is over by then (the twin's is over within five steps), and
    /// the deck runs past the end so that its landing on its stop stays outside.
    fn follows_ngspice(&self, deck: &str, name: &str) {
        let points = self.output();
        let twin = Waveform::new(points.iter().map(|point| point.0).collect(), points.iter().map(|point| point.1).collect());
        let reference = Ngspice::from_environment().run_file(deck, &Self::path(&format!("{deck}.cir")));
        let NgspiceReference::Golden(golden) = &reference else { panic!("ngspice is required for this comparison, it is not skipped") };
        let from = 10.0 * self.step;
        let compared: Vec<(f64, f64)> = golden.real(&format!("{deck}_{name}")).into_iter().filter(|(time, _)| *time >= from && *time <= Self::STOP).collect();
        assert!(compared.len() > 50, "{name}: the deck exports the run: {compared:?}");
        for (time, wanted) in compared {
            let actual = twin.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the twin's result"));
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(name, "v(o)", Coordinate::Time(time)).with_ngspice(golden.version()), wanted, actual);
        }
    }
}

#[test]
fn a_derivative_of_a_derivative_is_the_second_derivative_of_its_argument() {
    // §14.5.1: `ddt(ddt(1µ·v(a)²))` on `v(a) = 1 + 1000·t` is 1µ·2·1000² = 2 V; `ddt(ddt(1µ·v(a)))` on `v(a) = 1 + 1e6·t²`
    // is 1µ·2e6 = 2 V and on `v(a) = 1e9·t³` it is 1µ·6e9·t = 6000·t V; `ddt(ddt(v(a)/ω²))` on `sin(ωt)` is −sin(ωt);
    // on a node held at 1 V it is 0.
    Run::twice("RampBench").holds(|_| 2.0);
    Run::twice("ParabolaBench").holds(|_| 2.0);
    Run::twice("CubicBench").holds(|t| 6000.0 * t);
    Run::twice("SineBench").on_sine().holds(|t| -(Run::OMEGA * t).sin());
    Run::twice("StillBench").holds(|_| 0.0);
}

#[test]
fn a_derivative_of_a_derivative_of_a_derivative_is_the_third_derivative_of_its_argument() {
    // `ddt(ddt(ddt(1n·v(a)³)))` on the ramp is 1n·6·1000³ = 6 V; `ddt(ddt(ddt(1n·v(a)²)))` on the parabola is
    // 1n·24e12·t = 24000·t V; `ddt(ddt(ddt(1n·v(a))))` on the cubic is 1n·6e9 = 6 V; `ddt(ddt(ddt(v(a)/ω³)))` on the sine
    // is −cos(ωt).
    Run::thrice("RampJerkBench").holds(|_| 6.0);
    Run::thrice("ParabolaJerkBench").holds(|t| 24000.0 * t);
    Run::thrice("CubicJerkBench").holds(|_| 6.0);
    Run::thrice("SineJerkBench").on_sine().holds(|t| -(Run::OMEGA * t).cos());
}

#[test]
fn a_derivative_of_a_derivative_follows_ngspice() {
    // the cascade of two ideal differentiators of the decks gives 2 V on the ramp and the parabola, 6000·t V on the cubic
    // and −sin(ωt) on the sine; the twin follows it at every exported time from ten steps of the cap to 1 ms.
    Run::twice("RampBench").follows_ngspice("nested_derivative", "square");
    Run::twice("ParabolaBench").follows_ngspice("nested_derivative", "line");
    Run::twice("CubicBench").follows_ngspice("nested_derivative", "curve");
    Run::twice("SineBench").on_sine().follows_ngspice("nested_sine", "curvature");
}

#[test]
fn a_derivative_of_a_derivative_of_a_derivative_follows_ngspice_on_the_cubic() {
    // ngspice's cascade of three differentiators gives 6 V on the cubic, whose first two derivatives the operating point
    // holds as the drive does (0 at t = 0); the twin follows it from ten steps of the cap to 1 ms. Where the operating
    // point holds a derivative the drive does not (the ramp, the parabola, the sine), ngspice stops with "timestep too
    // small" at the start of the motion, so only the closed form holds those.
    Run::thrice("CubicJerkBench").follows_ngspice("nested_derivative", "jerk");
}

#[test]
fn a_derivative_of_a_derivative_in_an_unrolled_loop_is_the_sum_written_out() {
    // §11 rule 12: the `for` over `0..2` of `ddt(ddt(1µ·v(a)²·(j + 1)))` is unrolled, one pair of sites per iteration: on the
    // ramp it is 2 + 4 = 6 V, and the two terms written out take the same steps to the same values (the loop adds to
    // `0.0` first, so the sums may part in the last bits).
    let summed = Run::twice("SummedBench").holds(|_| 6.0);
    let written = Run::twice("WrittenBench").holds(|_| 6.0);
    let times = |points: &[(f64, f64)]| points.iter().map(|point| point.0).collect::<Vec<f64>>();
    assert_eq!(times(&summed), times(&written), "the unrolled loop takes the steps of the sum written out");
    for ((time, looped), (_, inline)) in summed.iter().zip(&written) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("SummedBench", "v(o)", Coordinate::Time(*time)), *inline, *looped);
    }
}

#[test]
fn ddx_reads_a_derivative_of_a_derivative_as_a_leaf_and_differentiates_under_one() {
    // §14.2.3: the result of an instance is a constant leaf, so `ddx(ddt(ddt(1µ·v(a)²))·v(a), v(a))` is the second
    // derivative itself, 2 V on the ramp, and 2 + 4 = 6 V summed over an unrolled `for`; `ddt(ddt(ddx(1µ·v(a)², v(a))))` is
    // d²(2µ·v(a))/dt² = 2µ·2e6 = 4 V on the parabola.
    Run::twice("PartialBench").holds(|_| 2.0);
    Run::twice("PartialLoopBench").holds(|_| 6.0);
    Run::twice("OfPartialBench").holds(|_| 4.0);
}

#[test]
fn a_derivative_that_rounding_would_swamp_is_refused_by_name() {
    // §17.2 Resolution "a derivative of a derivative" rule 3: the fourth derivative of the cubic is 0, so any rounding
    // exceeds its tolerance; the third derivative of the cubic, 6 V at the 10 µs and 1 µs caps, carries at a 0.1 µs cap a
    // rounding bound above `reltol` of 6 V. Both stop with `E0512`, naming the term the chain ends in.
    let fourth = Run::thrice("CubicFourthBench").refusal();
    assert!(fourth.contains("E0512") && fourth.contains("`CubicFourthBench.m`") && fourth.contains("cannot be formed to the run's tolerance"), "{fourth}");
    Run::thrice("CubicJerkBench").capped(1e-6).holds(|_| 6.0);
    let third = Run::thrice("CubicJerkBench").capped(1e-7).refusal();
    assert!(third.contains("E0512") && third.contains("`CubicJerkBench.m`") && third.contains("its rounding bound"), "{third}");
}

#[test]
fn a_derivative_of_a_node_a_capacitor_integrates_from_a_derivative_is_refused_by_name() {
    // rule 5: the capacitor from the differentiator's output integrates `n` from the derivative of a derivative, so the
    // differentiator of `n` cannot be formed; the transient stops with `E0512` before its first step, naming it.
    let refusal = Run::twice("MixedBench").refusal();
    assert!(refusal.contains("E0512") && refusal.contains("term `b0.charge` of `MixedBench.d2`") && refusal.contains("at t = 0"), "{refusal}");
}

#[test]
fn a_derivative_of_a_derivative_of_an_integrated_node_keeps_the_companion() {
    // the `ddt` of a `ddt` of an RC node reads a value the capacitor integrates, so both keep TR-BDF2's companion; at the
    // 1 µs cap the result follows `10·e^(−t/τ)` from the first step on.
    Run { top: "RcSecondBench", step: 1e-6, start: 1 }.holds(|t| 10.0 * (-t / 1e-4).exp());
}

#[test]
fn a_restart_that_changes_nothing_a_chain_reads_carries_it() {
    // rule 2: every 100 µs the toggle restarts the analog side through the switched load, which the chain on the ramp
    // does not read; the chain carries across each restart and reads 2 V at every point after its start.
    let points = Run::twice("RestartBench").holds(|_| 2.0);
    assert!(points.iter().filter(|(time, _)| *time > 0.0 && (*time % 1e-4).abs() < 1e-12).count() >= 5, "the run lands on the toggles: {points:?}");
}

#[test]
fn a_derivative_of_a_corner_is_a_jump_and_zero_away_from_it() {
    // rule 2: at each corner of the pulse the derivative of `1µ·v(a)` jumps by 50 mV/µs, so its derivative is that jump
    // over the step that reads it; 5 µs from every corner the second derivative of the straight segments is 0 V.
    let points = Run { top: "PulseBench", step: 1e-6, start: 1 }.output();
    let corners: Vec<f64> = (0..11).flat_map(|k| [k as f64 * 1e-4, k as f64 * 1e-4 + 2e-5]).collect();
    let far: Vec<&(f64, f64)> = points.iter().filter(|(time, _)| corners.iter().all(|corner| (time - corner).abs() > 5e-6)).collect();
    assert!(far.len() > 500, "the run steps between the corners: {}", far.len());
    for (time, value) in far {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("PulseBench", "v(o)", Coordinate::Time(*time)), 0.0, *value);
    }
}
