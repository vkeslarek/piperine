//! Scope: the parity of the lines of `std::spice::line` with ngspice-47 (design §6.2): the matrix of each device
//! walked against the real oracle, every cell compared under its contract.

use std::path::Path;

use piperine_parity::bench::Bench;
use piperine_parity::deep_stack::DeepStack;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_parity::spice::twin_trace::TwinTrace;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, TransientAnalysisOptions};

use super::family_matrix::FamilyMatrix;
use super::function_grid::FunctionGrid;

/// The matrices of the lines: `tests/spice/line/<device>`.
struct LineMatrix;

impl LineMatrix {
    /// Walks the matrix of `device` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(device: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("line", device))
    }
}

#[test]
fn the_lossless_line_matches_ngspice_in_every_cell_of_its_matrix() {
    DeepStack::run(|| {
        let (cells, comparisons) = LineMatrix::walk("lossless");
        assert!(cells >= 3 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    });
}

/// The exact answers the twin is held to where ngspice-47 is inaccurate: a ramp of the source and the Thevenin swing of a shorted end.
struct ExactLine;

impl ExactLine {
    /// The delay of the twins, seconds.
    const DELAY: f64 = 10.07e-9;

    /// The twin `case` of `tests/spice/line/analytic`.
    fn twin(case: &str) -> TwinTrace {
        TwinTrace::load(case, Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic").join(format!("{case}.msl")))
    }

    /// The ramp of the source of `step_matched`: 0 until 5 ns, 1 from 15 ns, linear between.
    fn ramp(time: f64) -> f64 {
        ((time - 5e-9) / 10e-9).clamp(0.0, 1.0)
    }

    /// Holds `actual` to `wanted` at `time` under the contract of transients.
    fn hold(case: &str, quantity: &str, time: f64, wanted: f64, actual: f64) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(case, quantity, Coordinate::Time(time)), wanted, actual);
    }
}

#[test]
fn the_line_step_and_short_equal_their_exact_answers() {
    DeepStack::run(|| {
        let step = ExactLine::twin("step_matched").waveform("b", 40e-9, 0.2e-9);
        let near = ExactLine::twin("step_matched").waveform("a", 40e-9, 0.2e-9);
        for index in 1..200 {
            let time = index as f64 * 0.2e-9;
            ExactLine::hold("step_matched", "v(a)", time, 0.5 * ExactLine::ramp(time), near.at(time).expect("inside"));
            ExactLine::hold("step_matched", "v(b)", time, 0.5 * ExactLine::ramp(time - ExactLine::DELAY), step.at(time).expect("inside"));
        }
        let short = ExactLine::twin("short_cosine").waveform("a", 38e-9, 0.02e-9);
        let (load, source_resistance, impedance) = (0.001, 50.0, 50.0);
        let rest = load / (source_resistance + load);
        let reflection = (load - impedance) / (load + impedance);
        let cosine = |time: f64| (2.0 * std::f64::consts::PI * 20e6 * time).cos();
        // the wave in the line at time 0 returns from the short as `rest - 1/2`, until the first reflection of the source comes back
        let initial_backward = (rest - impedance * (1.0 / (source_resistance + load))) / 2.0;
        for index in 1..190 {
            let time = index as f64 * 0.2e-9;
            let returned = if time < 2.0 * ExactLine::DELAY { initial_backward } else { reflection * cosine(time - 2.0 * ExactLine::DELAY) / 2.0 };
            ExactLine::hold("short_cosine", "v(a)", time, cosine(time) / 2.0 + returned, short.at(time).expect("inside"));
        }
    });
}

#[test]
fn the_lossy_line_keeps_the_history_its_tail_reads() {
    DeepStack::run(|| {
        // the numerical inversion of the Laplace transform of the circuit (the telegrapher's equations of the line with
        // r = 12.45 ohm/m, l = 8.972 nH/m, c = 0.468 pF/m over 16 m), by its Fourier series on a Bromwich line; a history that
        // drops the samples `compactrel` 1e-3 allows is 2.8 mV off at 4.6 ns
        let exact = [(1.6e-9, 4.701375524, 5.0), (2.6e-9, 4.597649632, 4.683262309), (3.6e-9, 4.359898703, 4.526415582), (4.6e-9, 4.192596941, 4.317836714)];
        let ends = ExactLine::twin("lossy_fall").waveforms(&["a".to_string(), "b".to_string()], 5e-9, 5e-12);
        for (time, near, far) in exact {
            for (quantity, wanted, end) in [("v(a)", near, &ends[0]), ("v(b)", far, &ends[1])] {
                let found = end.at(time).expect("inside");
                ExactLine::hold("lossy_fall", quantity, time, wanted, found);
                assert!((found - wanted).abs() < 1e-4, "{quantity} at {time}: {found}, exactly {wanted}");
            }
        }
    });
}

#[test]
fn the_uniform_rc_line_matches_ngspice_in_every_cell_of_its_matrix() {
    DeepStack::run(|| {
        let (cells, comparisons) = LineMatrix::walk("uniform_rc");
        assert!(cells >= 15 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    });
}

#[test]
fn the_single_lossy_line_matches_ngspice_in_every_cell_of_its_matrix() {
    DeepStack::run(|| {
        let (cells, comparisons) = LineMatrix::walk("single_lossy");
        assert!(cells >= 1 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    });
}

#[test]
fn the_poles_and_residues_of_the_single_lossy_line_equal_the_setup_of_ngspice() {
    DeepStack::run(|| {
        let grid = FunctionGrid::read("line/single_lossy", "std::spice::line::single_lossy");
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let values = grid.evaluate(scratch.path());
        let differences = grid.differences(&values);
        assert!(differences.is_empty(), "{} of {} rows differ:\n{}", differences.len(), grid.rows.len(), differences.join("\n"));
        let lines: Vec<&[f64]> = grid.rows.iter().filter(|row| row.function == "single_lossy_delay").map(|row| row.arguments.as_slice()).collect();
        assert_eq!(lines.len(), 4, "the grid holds four lines, the last with a complex pole pair");
    });
}

#[test]
fn the_coupled_lines_match_ngspice_in_every_cell_of_their_matrix() {
    DeepStack::run(|| {
        let (cells, comparisons) = LineMatrix::walk("coupled");
        assert!(cells >= 3 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    });
}

#[test]
fn one_coupled_line_equals_the_single_lossy_line() {
    DeepStack::run(|| {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line");
        let coupled = TwinTrace::load("one_line", directory.join("coupled/one_line.msl")).waveform("b", 40e-9, 0.05e-9);
        let single = TwinTrace::load("step_matched", directory.join("single_lossy/step_matched.msl")).waveform("b", 40e-9, 0.05e-9);
        for index in 1..800 {
            let time = index as f64 * 0.05e-9;
            let point = Point::new("one_line", "v(b)", Coordinate::Time(time));
            ToleranceContract::TRAN_VOLTAGE.assert(&point, single.at(time).expect("inside"), coupled.at(time).expect("inside"));
        }
    });
}

#[test]
fn a_symmetric_lossy_pair_equals_its_even_and_odd_lines() {
    DeepStack::run(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic/cpl_pair_even_odd.msl");
        let nodes: Vec<String> = ["ae1", "ae2", "be1", "be2", "ao1", "ao2", "bo1", "bo2", "ae", "be", "ao", "bo"].iter().map(|node| node.to_string()).collect();
        let traces = TwinTrace::load("cpl_pair_even_odd", path).waveforms(&nodes, 20e-9, 0.05e-9);
        let trace = |node: &str| &traces[nodes.iter().position(|name| name == node).expect("a node of the twin")];
        // line 1 and line 2 of each pair against the single line of its mode: the even mode drives both lines alike, the odd mode oppositely
        let pairs = [("ae1", "ae", 1.0), ("ae2", "ae", 1.0), ("be1", "be", 1.0), ("be2", "be", 1.0), ("ao1", "ao", 1.0), ("ao2", "ao", -1.0), ("bo1", "bo", 1.0), ("bo2", "bo", -1.0)];
        for index in 1..400 {
            let time = index as f64 * 0.05e-9;
            for (coupled, single, sign) in pairs {
                let quantity = format!("v({coupled})");
                let point = Point::new("cpl_pair_even_odd", &quantity, Coordinate::Time(time));
                ToleranceContract::TRAN_VOLTAGE.assert(&point, sign * trace(single).at(time).expect("inside"), trace(coupled).at(time).expect("inside"));
            }
        }
        // the loss is held, not only the skeleton: a lossless pair settles at half the source, these at 0.482 (even) and 0.496
        // (odd), outside TRAN_VOLTAGE of it; dropping r12 alone moves them by 9 bounds, g12 alone by 4.6, both by 13.5
        let lossless = 0.5;
        for single in ["be", "bo"] {
            let settled = trace(single).at(10e-9).expect("inside");
            assert!(!ToleranceContract::TRAN_VOLTAGE.holds(lossless, settled), "the far end of the {single} line settles at {settled}, the value of a lossless line");
        }
    });
}

#[test]
fn the_lossy_line_matches_ngspice_in_every_cell_of_its_matrix() {
    DeepStack::run(|| {
        let (cells, comparisons) = LineMatrix::walk("lossy");
        assert!(cells >= 6 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    });
}

#[test]
fn every_kernel_of_the_lossy_line_equals_ltramisc_on_a_grid_of_lags() {
    DeepStack::run(|| {
        let grid = FunctionGrid::read("line/lossy", "std::spice::line::lossy");
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let values = grid.evaluate(scratch.path());
        let differences = grid.differences(&values);
        assert!(differences.is_empty(), "{} of {} rows differ:\n{}", differences.len(), grid.rows.len(), differences.join("\n"));
        let declared: Vec<String> = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/std/spice/line/lossy.msl"))
            .expect("lossy.msl")
            .lines()
            .filter_map(|line| line.strip_prefix("pub fn ").and_then(|rest| rest.split('(').next()).map(str::to_string))
            .collect();
        let missing: Vec<&String> = declared.iter().filter(|name| !grid.functions().contains(&name.as_str())).collect();
        assert!(missing.is_empty(), "no grid row for {missing:?}");
    });
}

#[test]
fn a_lossless_ltra_line_equals_the_lossless_line() {
    DeepStack::run(|| {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line");
        let mut lossless = TwinTrace::load("lc_lossless", directory.join("analytic/lc_lossless.msl"));
        let mut ltra = TwinTrace::load("lc_step", directory.join("lossy/lc_step.msl"));
        for node in ["a", "b"] {
            let wanted = lossless.waveform(node, 30e-9, 0.05e-9);
            let actual = ltra.waveform(node, 30e-9, 0.05e-9);
            let quantity = format!("v({node})");
            for index in 1..600 {
                let time = index as f64 * 0.05e-9;
                let point = Point::new("lc_step", &quantity, Coordinate::Time(time));
                ToleranceContract::TRAN_VOLTAGE.assert(&point, wanted.at(time).expect("inside"), actual.at(time).expect("inside"));
            }
        }
    });
}

/// The first instant of `lossy/rlc_initial_conditions`: an RLC line (`R` = 5 ohm/m, `L` = 250 nH/m, `C` = 100 pF/m, 1 m,
/// `Z0` = 50 ohm, `T` = 5 ns, `alpha = R / 2L`) between a 1 V source through 50 ohm and a 50 ohm load, seeded with `v1`,
/// `i1`, `v2`, `i2`. Before one delay each end draws `Y0 (v - v0) - (1 - e^(-alpha T)) i0' + Y0 e^(-alpha T) v0' -
/// e^(-alpha T) (Y0 v_ic' + i_ic')`: the own convolution's weight is still `alpha t` small, every other convolution is its
/// `steady` times its baseline, `convolve`'s solved start `v0`, `i0` (the series-resistance operating point), and the far
/// wave is the seeded one (a recorded deviation).
struct SeededLine;

impl SeededLine {
    /// Resistance per length [ohm/m].
    const R: f64 = 5.0;
    /// Inductance per length [H/m].
    const L: f64 = 2.5e-7;
    /// Capacitance per length [F/m].
    const C: f64 = 1e-10;
    /// The source and load resistance [ohm].
    const ENDS: f64 = 50.0;
    /// The seeds `(v1, i1, v2, i2)`.
    const SEEDS: (f64, f64, f64, f64) = (0.2, 0.002, 0.3, -0.001);

    /// `v(a)` and `v(b)` just after the start.
    fn first_instant() -> (f64, f64) {
        let admittance = (Self::C / Self::L).sqrt();
        let delay = (Self::L * Self::C).sqrt();
        let attenuation = (-Self::R / (2.0 * Self::L) * delay).exp();
        let current_one = 1.0 / (2.0 * Self::ENDS + Self::R);
        let voltage_two = Self::ENDS * current_one;
        let voltage_one = voltage_two + Self::R * current_one;
        let current_two = -current_one;
        let (seed_voltage_one, seed_current_one, seed_voltage_two, seed_current_two) = Self::SEEDS;
        let constant_one = -(1.0 - attenuation) * current_two + admittance * attenuation * voltage_two - attenuation * (admittance * seed_voltage_two + seed_current_two);
        let constant_two = -(1.0 - attenuation) * current_one + admittance * attenuation * voltage_one - attenuation * (admittance * seed_voltage_one + seed_current_one);
        // (1 - v(a)) / ENDS = Y0 (v(a) - v0) + K1 and -v(b) / ENDS = Y0 (v(b) - v0') + K2, with Y0 = 1 / ENDS
        ((1.0 + voltage_one - Self::ENDS * constant_one) / 2.0, (voltage_two - Self::ENDS * constant_two) / 2.0)
    }
}

#[test]
fn a_seeded_rlc_line_starts_from_its_solved_baseline() {
    DeepStack::run(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/lossy/rlc_initial_conditions.msl");
        let (near, far) = SeededLine::first_instant();
        let mut twin = TwinTrace::load("rlc_initial_conditions", path);
        let traces = twin.waveforms(&["a".to_string(), "b".to_string()], 2e-10, 1e-11);
        let time = 1e-11;
        for (node, wanted, trace) in [("v(a)", near, &traces[0]), ("v(b)", far, &traces[1])] {
            let point = Point::new("rlc_initial_conditions", node, Coordinate::Time(time));
            ToleranceContract::TRAN_VOLTAGE.assert(&point, wanted, trace.at(time).expect("inside"));
        }
    });
}

#[test]
fn each_case_of_the_lossy_line_runs_a_step_response() {
    DeepStack::run(|| {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/lossy");
        // a level each far end passes once the step has arrived (below what it settles at, far above zero): a smoke check that
        // the case runs a step, not a tolerance; the values are held by the matrix cells
        for (case, stop, far_end) in [("rlc_step", 47e-9, 0.1), ("lc_step", 30e-9, 0.4), ("rc_step", 3e-9, 0.5), ("rg_step", 20e-9, 0.5)] {
            let trace = TwinTrace::load(case, directory.join(format!("{case}.msl"))).waveform("b", stop, stop / 400.0);
            let reached = (1..400).map(|index| trace.at(index as f64 * stop / 400.0).expect("inside")).fold(f64::MIN, f64::max);
            assert!(reached > far_end, "{case}: the far end reaches {reached} V, below {far_end} V");
        }
    });
}

/// The closed form of a lossless line between matched ends in a small-signal sweep: half the source, delayed by `T`.
struct MatchedLine;

impl MatchedLine {
    /// The delay of the twins `analytic/txl_ac_matched` and `analytic/cpl_ac_matched`, seconds.
    const DELAY: f64 = 4e-9;

    /// The phase of `v(b)` at `frequency`, radians: `-2 pi f T`, inside `(-pi, pi]` over the sweep of the test.
    fn phase(frequency: f64) -> f64 {
        -2.0 * std::f64::consts::PI * frequency * Self::DELAY
    }
}

#[test]
fn the_small_signal_lines_equal_the_matched_line_in_closed_form() {
    DeepStack::run(|| {
        // ngspice-47 gives no reference here: the AC of `txl` is its transient load (`txlinit.c` 48) and the AC of `cpl` has no
        // load at all (`cplinit.c` 43); the library's AC is held to the closed form instead (deviations TXL-1, CPL-2)
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic");
        for twin in ["txl_ac_matched", "cpl_ac_matched"] {
            let response = TwinTrace::load(twin, directory.join(format!("{twin}.msl"))).response("b", 1e6, 1e8, 5);
            for (frequency, magnitude, phase) in response {
                let magnitude_point = Point::new(twin, "|v(b)|", Coordinate::Frequency(frequency));
                ToleranceContract::AC_MAGNITUDE.assert(&magnitude_point, 0.5, magnitude);
                let phase_point = Point::new(twin, "arg v(b)", Coordinate::Frequency(frequency));
                ToleranceContract::AC_PHASE.assert(&phase_point, MatchedLine::phase(frequency), phase);
            }
        }
    });
}

/// A complex number of the closed form of a lossy line.
#[derive(Clone, Copy)]
struct Phasor {
    /// The real part.
    real: f64,
    /// The imaginary part.
    imaginary: f64,
}

impl Phasor {
    /// The number `real + j imaginary`.
    fn new(real: f64, imaginary: f64) -> Phasor {
        Phasor { real, imaginary }
    }

    /// The sum.
    fn plus(self, other: Phasor) -> Phasor {
        Phasor::new(self.real + other.real, self.imaginary + other.imaginary)
    }

    /// The product.
    fn times(self, other: Phasor) -> Phasor {
        Phasor::new(self.real * other.real - self.imaginary * other.imaginary, self.real * other.imaginary + self.imaginary * other.real)
    }

    /// The quotient.
    fn over(self, other: Phasor) -> Phasor {
        let modulus = other.real * other.real + other.imaginary * other.imaginary;
        Phasor::new((self.real * other.real + self.imaginary * other.imaginary) / modulus, (self.imaginary * other.real - self.real * other.imaginary) / modulus)
    }

    /// The principal square root.
    fn root(self) -> Phasor {
        let magnitude = self.magnitude().sqrt();
        let half = self.phase() / 2.0;
        Phasor::new(magnitude * half.cos(), magnitude * half.sin())
    }

    /// `e` to this power.
    fn exponential(self) -> Phasor {
        let scale = self.real.exp();
        Phasor::new(scale * self.imaginary.cos(), scale * self.imaginary.sin())
    }

    /// The modulus.
    fn magnitude(self) -> f64 {
        self.real.hypot(self.imaginary)
    }

    /// The argument, radians, in `(-pi, pi]`.
    fn phase(self) -> f64 {
        self.imaginary.atan2(self.real)
    }
}

/// The exact far end of a lossy line between a 1 V source through `ends` ohms and a load of `ends` ohms: the two-port
/// `[cosh(g l), Z0 sinh(g l); sinh(g l) / Z0, cosh(g l)]` with `g = sqrt((R + sL)(G + sC))` and `Z0 = sqrt((R + sL) / (G + sC))`.
struct ExactLossyLine {
    /// Resistance per length [ohm/m].
    r: f64,
    /// Inductance per length [H/m].
    l: f64,
    /// Conductance per length [S/m].
    g: f64,
    /// Capacitance per length [F/m].
    c: f64,
    /// Length [m].
    length: f64,
    /// The source and load resistance [ohm].
    ends: f64,
}

impl ExactLossyLine {
    /// The line of `analytic/lossy_ac`.
    const LINE: ExactLossyLine = ExactLossyLine { r: 12.45, l: 8.972e-9, g: 0.0, c: 0.468e-12, length: 16.0, ends: 50.0 };

    /// The line of `analytic/near_distortionless_ac`.
    const NEAR_DISTORTIONLESS: ExactLossyLine = ExactLossyLine { r: 10.0, l: 2.5e-7, g: 3.96e-3, c: 1e-10, length: 0.5, ends: 50.0 };

    /// Holds the far ends `b` (`txl`) and `d` (a one-line `cpl`) of `analytic/<twin>` to this line at five frequencies a
    /// decade from `low` to `high` hertz.
    fn hold_far_ends(&self, twin: &str, low: f64, high: f64) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/spice/line/analytic/{twin}.msl"));
        for node in ["b", "d"] {
            for (frequency, magnitude, phase) in TwinTrace::load(twin, &path).response(node, low, high, 5) {
                let exact = self.far_end(frequency);
                let magnitude_point = Point::new(twin, node, Coordinate::Frequency(frequency));
                ToleranceContract::AC_MAGNITUDE.assert(&magnitude_point, exact.magnitude(), magnitude);
                let phase_point = Point::new(twin, node, Coordinate::Frequency(frequency));
                ToleranceContract::AC_PHASE.assert(&phase_point, Self::nearest_turn(exact.phase(), phase), phase);
            }
        }
    }

    /// The far-end voltage at `frequency` hertz.
    fn far_end(&self, frequency: f64) -> Phasor {
        let omega = 2.0 * std::f64::consts::PI * frequency;
        let series = Phasor::new(self.r, omega * self.l);
        let shunt = Phasor::new(self.g, omega * self.c);
        let gamma_length = series.times(shunt).root().times(Phasor::new(self.length, 0.0));
        let impedance = series.over(shunt).root();
        let forward = gamma_length.exponential();
        let backward = Phasor::new(1.0, 0.0).over(forward);
        let half = Phasor::new(0.5, 0.0);
        let cosh = forward.plus(backward).times(half);
        let sinh = forward.plus(backward.times(Phasor::new(-1.0, 0.0))).times(half);
        let load = Phasor::new(1.0 / self.ends, 0.0);
        let source = Phasor::new(self.ends, 0.0);
        // v1 = A v2 + B v2 / ends, i1 = C v2 + A v2 / ends, 1 = v1 + ends i1
        let first = cosh.plus(impedance.times(sinh).times(load));
        let second = sinh.over(impedance).plus(cosh.times(load)).times(source);
        Phasor::new(1.0, 0.0).over(first.plus(second))
    }

    /// `expected` moved by whole turns to the turn of `actual`, so that two arguments near `pi` compare.
    fn nearest_turn(expected: f64, actual: f64) -> f64 {
        let turn = 2.0 * std::f64::consts::PI;
        actual + (expected - actual + std::f64::consts::PI).rem_euclid(turn) - std::f64::consts::PI
    }
}

#[test]
fn the_small_signal_lossy_lines_equal_the_exact_line() {
    DeepStack::run(|| {
        // ngspice-47 gives no reference (deviations TXL-1, CPL-2); the band is where the three-pole forms of txlsetup.c are
        // within 1.6e-5 of the exact line in magnitude and phase, and the pole terms are 11 to 35 % of the admittance and 4 to 12 % of the propagation
        ExactLossyLine::LINE.hold_far_ends("lossy_ac", 3e8, 1e9);
    });
}

#[test]
fn the_near_distortionless_lines_equal_the_exact_line() {
    DeepStack::run(|| {
        // finding 77 (TXL-4): the Padé pole in the right half plane that a zero cancels is not part of the line; without its
        // term the form is within 1e-9 of the exact line at every frequency
        ExactLossyLine::NEAR_DISTORTIONLESS.hold_far_ends("near_distortionless_ac", 1e6, 1e9);
    });
}

/// The exact end voltages of an AC twin of `analytic/` whose loss couples its modes: `<twin>.tsv`, from
/// `.specs/features/spice-models/tools/cpl/golden.py`.
struct CoupledLossGolden {
    /// The twin.
    twin: &'static str,
    /// The rows: frequency (0 for the operating point), node, real part, imaginary part.
    rows: Vec<(f64, String, f64, f64)>,
}

impl CoupledLossGolden {
    /// The first frequency of the sweep, hertz.
    const START: f64 = 100.0;
    /// The last frequency of the sweep, hertz.
    const STOP: f64 = 3e9;
    /// The number of frequencies of the sweep, logarithmic, both ends included.
    const POINTS: usize = 31;
    /// The four ends of a twin.
    const NODES: [&'static str; 4] = ["a1", "a2", "b1", "b2"];

    /// The golden of `twin`, read.
    fn load(twin: &'static str) -> CoupledLossGolden {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/spice/line/analytic/{twin}.tsv"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let rows = text.lines().filter(|line| !line.starts_with('#')).map(Self::row).collect();
        CoupledLossGolden { twin, rows }
    }

    /// One row of the table.
    fn row(line: &str) -> (f64, String, f64, f64) {
        let fields: Vec<&str> = line.split('\t').collect();
        let number = |index: usize| fields[index].parse::<f64>().unwrap_or_else(|error| panic!("{line}: {error}"));
        (number(0), fields[1].to_string(), number(2), number(3))
    }

    /// The twin, compiled.
    fn trace(&self) -> TwinTrace {
        TwinTrace::load(self.twin, Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/spice/line/analytic/{}.msl", self.twin)))
    }

    /// The operating point of `node`.
    fn operating_point(&self, node: &str) -> f64 {
        self.rows.iter().find(|row| row.0 == 0.0 && row.1 == node).map(|row| row.2).expect("the golden has the node")
    }

    /// The frequencies and phasors of `node` over the sweep, in the order of the sweep.
    fn sweep(&self, node: &str) -> Vec<(f64, f64, f64)> {
        self.rows.iter().filter(|row| row.0 > 0.0 && row.1 == node).map(|row| (row.0, row.2, row.3)).collect()
    }

    /// Holds the twin's four end voltages over the sweep to the golden under `contract`, real and imaginary parts, each
    /// frequency of the sweep the golden's (the same logarithmic grid, computed in another order: `FUNCTION_GRID`).
    fn hold_sweep(&self, contract: ToleranceContract) {
        let mut trace = self.trace();
        for node in Self::NODES {
            let (real_quantity, imaginary_quantity) = (format!("re v({node})"), format!("im v({node})"));
            let response = trace.response(node, Self::START, Self::STOP, Self::POINTS);
            let exact = self.sweep(node);
            assert_eq!(response.len(), exact.len(), "{node}: the sweep has the golden's frequencies");
            for ((frequency, magnitude, phase), (golden_frequency, real, imaginary)) in response.into_iter().zip(exact) {
                let frequency_point = Point::new(self.twin, "frequency", Coordinate::Frequency(golden_frequency));
                ToleranceContract::FUNCTION_GRID.assert(&frequency_point, golden_frequency, frequency);
                let real_point = Point::new(self.twin, &real_quantity, Coordinate::Frequency(frequency));
                contract.assert(&real_point, real, magnitude * phase.cos());
                let imaginary_point = Point::new(self.twin, &imaginary_quantity, Coordinate::Frequency(frequency));
                contract.assert(&imaginary_point, imaginary, magnitude * phase.sin());
            }
        }
    }

    /// Holds the twin's operating point to the golden's under `DC_VOLTAGE`.
    fn hold_operating_point(&self) {
        let mut trace = self.trace();
        for node in Self::NODES {
            let point = Point::new(self.twin, node, Coordinate::OperatingPoint);
            ToleranceContract::DC_VOLTAGE.assert(&point, self.operating_point(node), trace.node_voltage(node));
        }
    }
}

#[test]
fn the_coupled_loss_equals_the_exact_line() {
    DeepStack::run(|| {
        // ngspice-47 gives no reference: its AC of `cpl` stamps nothing (CPL-2) and its equilibrium drops the mutual
        // resistance (CPL-4). The fitted terms are held over the whole band, low, mid and high, to the twin's own measured
        // error (CPL-1), which the same setup with its residues zeroed misses ten times over; the operating point to the
        // series resistance with its mutual entry.
        let golden = CoupledLossGolden::load("cpl_mixed_ac");
        golden.hold_sweep(ToleranceContract::COUPLED_LINE_ASYMMETRIC);
        golden.hold_operating_point();
    });
}

#[test]
fn the_lossy_coupled_loss_equals_the_exact_line() {
    DeepStack::run(|| {
        // ten times the resistance of the asymmetric pair, held to its own measured error (CPL-1)
        CoupledLossGolden::load("cpl_lossy_ac").hold_sweep(ToleranceContract::COUPLED_LINE_LOSSY);
    });
}

#[test]
fn the_leaky_coupled_loss_equals_the_exact_line() {
    DeepStack::run(|| {
        // `g > 0` on the fitted path, held to its own measured error (CPL-1); its operating point keeps `g` (CPL-4): the exact
        // two-port at s = 0, 7.4 mV from the series resistance alone on line 1
        let golden = CoupledLossGolden::load("cpl_leaky_ac");
        golden.hold_sweep(ToleranceContract::COUPLED_LINE_LEAKY);
        golden.hold_operating_point();
    });
}

#[test]
fn the_shared_return_coupled_loss_equals_the_exact_line() {
    DeepStack::run(|| {
        // a singular R runs where the line has no shunt conductance: the equilibrium takes no root of R (CPL-6)
        let golden = CoupledLossGolden::load("cpl_shared_return");
        golden.hold_sweep(ToleranceContract::COUPLED_LINE_SHARED_RETURN);
        golden.hold_operating_point();
    });
}

#[test]
fn the_leaky_coupled_loss_over_a_shared_return_equals_the_exact_line() {
    DeepStack::run(|| {
        // finding 64: a singular R with a leak, whose characteristic admittance is infinite at s = 0, runs through its even
        // admittance and odd impedance (CPL-1, CPL-6); the exact two-port gives a1 = 0.503559, b1 = 0.488997 at equilibrium
        let golden = CoupledLossGolden::load("cpl_leaky_shared_return");
        for (node, volts) in [("a1", 0.503559), ("b1", 0.488997)] {
            assert_eq!((golden.operating_point(node) * 1e6).round() / 1e6, volts, "{node} of the exact two-port at s = 0");
        }
        golden.hold_operating_point();
        golden.hold_sweep(ToleranceContract::COUPLED_LINE_LEAKY_SHARED_RETURN);
    });
}

#[test]
fn a_distortionless_mode_inside_a_coupled_loss_equals_the_exact_line() {
    DeepStack::run(|| {
        // finding 64: mode 1 has no Padé form, so the fit takes its substitute poles (0.6, 1 and 1.6 times its loss rate, CPL-6)
        let golden = CoupledLossGolden::load("cpl_distortionless_mode");
        golden.hold_sweep(ToleranceContract::COUPLED_LINE_DISTORTIONLESS_MODE);
        golden.hold_operating_point();
    });
}

#[test]
fn the_coupled_loss_with_open_far_ends_equals_the_exact_line() {
    DeepStack::run(|| {
        // finding 59: the termination a self-check in the 50 ohm circuit alone did not see (CPL-5)
        let golden = CoupledLossGolden::load("cpl_open_ends");
        golden.hold_sweep(ToleranceContract::COUPLED_LINE_OPEN_ENDS);
        golden.hold_operating_point();
    });
}

#[test]
fn the_distortionless_coupled_line_equals_the_exact_line() {
    DeepStack::run(|| {
        // every mode distortionless: its closed form is the exact line, so the voltage contract holds it over the sweep; the
        // operating point is the per-mode path's series resistance with G dropped (CPL-4), not the exact line's
        CoupledLossGolden::load("cpl_distortionless").hold_sweep(ToleranceContract::DC_VOLTAGE);
    });
}

#[test]
fn the_floor_of_a_coupled_loss_keeps_a_negative_mutual_resistance() {
    DeepStack::run(|| {
        // CPL-3: the diagonal alone is raised to 1e-4 ohm/m; the mutual -1 ohm/m kept gives a2 = -1.443 mV at the operating
        // point, raised to 1e-4 as ReadCpL raises it +0.14 uV, so DC_VOLTAGE tells the two apart ten thousand times over
        CoupledLossGolden::load("cpl_negative_mutual").hold_operating_point();
    });
}

/// A design that places one line between terminated nodes, run to its refusal.
struct LineRefusal;

impl LineRefusal {
    /// The text of the refusal of `Top` placing `placement` (a `let` of a line between `a1`, `a2`, `a3` and `b1`, `b2`, `b3`).
    fn of(placement: &str) -> String {
        Self::outcome(placement).expect_err("the line is refused")
    }

    /// The operating point of `Top` placing `placement`: nothing, or the text of its refusal. A line computes its setup, and
    /// refuses what it cannot model, when it is run and not when it is elaborated.
    fn outcome(placement: &str) -> Result<(), String> {
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let path = scratch.path().join("refusal.msl");
        let signals: String = (1..=8).map(|line| format!("signal a{line}: Electrical; signal b{line}: Electrical; let ra{line} = Resistor {{ r: 50.0 }}(a{line}, gnd); let rb{line} = Resistor {{ r: 50.0 }}(b{line}, gnd); ")).collect();
        let text = format!("use std::spice::line::{{CoupledTransmissionLines, SingleLossyTransmissionLine}};\nuse std::spice::passive::Resistor;\nmodule Top() {{ {signals}{placement} }}\n");
        std::fs::write(&path, text).expect("the design is written");
        ParityProject::new(&path).operating_point("Top")
    }

    /// A coupled pair of the asymmetric `L` and `C` of the twins with `r`, `g` and `length`.
    fn pair(r: &str, g: &str, length: &str) -> String {
        format!("let p1 = CoupledTransmissionLines::<2> {{ r: {r}, l: [[3e-7, 6e-8], [6e-8, 2.5e-7]], g: {g}, c: [[1e-10, -1e-11], [-1e-11, 1.2e-10]], length: {length} }}([a1, a2], [b1, b2]);")
    }

    /// A `txl` line of 250 nH/m and 100 pF/m with `r`, `g` and `length`.
    fn single(r: &str, g: &str, length: &str) -> String {
        format!("let y1 = SingleLossyTransmissionLine {{ r: {r}, l: 2.5e-7, g: {g}, c: 1e-10, length: {length} }}(a1, b1);")
    }

    /// Three coupled lines of `r`, `l`, `c` and `length`, without a shunt conductance.
    fn three(r: &str, l: &str, c: &str, length: &str) -> String {
        format!("let p1 = CoupledTransmissionLines::<3> {{ r: {r}, l: {l}, g: [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]], c: {c}, length: {length} }}([a1, a2, a3], [b1, b2, b3]);")
    }

    /// Holds that the line of `placement` is set up and has an operating point.
    fn runs(placement: &str) {
        let outcome = Self::outcome(placement);
        assert!(outcome.is_ok(), "{placement}\nrefused with:\n{}", outcome.unwrap_err());
    }
}

#[test]
fn the_refusals_of_the_coupled_and_the_single_lossy_line_name_their_cause() {
    DeepStack::run(|| {
        // deviations CPL-6, TXL-2 and TXL-4, each refusal reached and named: the cpl ones and the negative loss of a txl ngspice does not
        // make (it runs, or stops in the transient), the distortionless txl ngspice also refuses, by the step that fails
        let cases = [
            (LineRefusal::pair("[[5.0, 5.0], [5.0, 5.0]]", "[[1e-3, -1e-3], [-1e-3, 1e-3]]", "0.3"), "cpl: a leaky line needs a positive definite resistance or conductance matrix"),
            (LineRefusal::pair("[[5.0, 8.0], [8.0, 5.0]]", "[[0.0, 0.0], [0.0, 0.0]]", "0.3"), "cpl: the resistance matrix of the multiconductor system is not positive semidefinite"),
            (LineRefusal::pair("[[5.0, 1.0], [1.0, 8.0]]", "[[1e-3, 5e-3], [5e-3, 1e-3]]", "0.3"), "cpl: the conductance matrix of the multiconductor system is not positive semidefinite"),
            (LineRefusal::pair("[[5.0, 1.0], [1.0, 8.0]]", "[[1e-3, 2e-4], [2e-4, 1e-3]]", "300.0"), "cpl: the equilibrium of the leaky lines attenuates beyond the accuracy of its chain matrix"),
            ("let y1 = SingleLossyTransmissionLine { r: 4.0, l: 2.0, g: 2.0, c: 1.0, length: 1.0 }(a1, b1);".to_string(), "txl: a distortionless lossy line (G/C = R/L)"),
            // ngspice's own two refusals of the modes (finding 68), the same messages measured on ngspice-47's cpl
            (
                "let p1 = CoupledTransmissionLines::<2> { r: [[1e-4, 0.0], [0.0, 1e-4]], l: [[3e-7, 6e-8], [6e-8, 3e-7]], g: [[0.0, 0.0], [0.0, 0.0]], c: [[1e-10, 2e-10], [2e-10, 1e-10]], length: 0.3 }([a1, a2], [b1, b2]);".to_string(),
                "cpl: (Error) The capacitance matrix of the multiconductor system is not positive definite.",
            ),
            (
                "let p1 = CoupledTransmissionLines::<2> { r: [[1e-4, 0.0], [0.0, 1e-4]], l: [[3e-7, 6e-7], [6e-7, 3e-7]], g: [[0.0, 0.0], [0.0, 0.0]], c: [[1e-10, -1e-11], [-1e-11, 1e-10]], length: 0.3 }([a1, a2], [b1, b2]);".to_string(),
                "cpl: A mode frequency is not positive.  Abort!",
            ),
            ("let y1 = SingleLossyTransmissionLine { r: 4.0, l: 2e-6, g: 0.0, c: 1e-10, length: -1.0 }(a1, b1);".to_string(), "length` is false for"),
            (
                "let p1 = CoupledTransmissionLines::<1> { r: [[4.0]], l: [[2e-6]], g: [[-2e-3]], c: [[1e-10]], length: 1.0 }([a1], [b1]);".to_string(),
                "cpl: a lossy mode with a negative R or G",
            ),
            ("let y1 = SingleLossyTransmissionLine { r: 4.0, l: 2e-6, g: -2e-3, c: 1e-10, length: 1.0 }(a1, b1);".to_string(), "txl: a lossy line with a negative R or G"),
            // finding 73: lossy by `g` alone, ngspice stops at the initial timepoint
            ("let y1 = SingleLossyTransmissionLine { r: 0.0, l: 2e-6, g: 0.02, c: 1e-10, length: 1.0 }(a1, b1);".to_string(), "txl: a line lossy by its conductance alone (R = 0)"),
            // finding 75: the Padé form is the model and has poles at +3.02e9 and +2.54e8 1/s, where ngspice runs to 6.3e69 V
            ("let y1 = SingleLossyTransmissionLine { r: 1.6667, l: 2.5e-7, g: 0.46667, c: 1e-10, length: 0.3 }(a1, b1);".to_string(), "txl: the Pade form of the line has a pole in the right half plane"),
            (
                "let p1 = CoupledTransmissionLines::<1> { r: [[1.6667]], l: [[2.5e-7]], g: [[0.46667]], c: [[1e-10]], length: 0.3 }([a1], [b1]);".to_string(),
                "cpl: the Pade form of a mode has a pole in the right half plane",
            ),
        ];
        for (placement, message) in cases {
            let refused = LineRefusal::of(&placement);
            assert!(refused.contains(message), "{placement}\nrefused with:\n{refused}");
        }
    });
}

#[test]
fn a_leak_one_mode_does_not_see_runs() {
    DeepStack::run(|| {
        // the first mode draws nothing through this G: the modal transform rounds its conductance to -2.1e-17 of the largest
        // entry, which is a zero, not a negative loss (CPL-6, `rounding_cleared`)
        let g = "[[0.000909090909091, 0.000995859195464], [0.000995859195464, 0.0010909090909091168]]";
        LineRefusal::runs(&LineRefusal::pair("[[5.0, 1.0], [1.0, 8.0]]", g, "0.3"));
    });
}

#[test]
fn a_line_whose_growing_pade_pole_a_zero_cancels_runs() {
    DeepStack::run(|| {
        // finding 77 (TXL-4), at both signs of `G/C - R/L` and at a heavy loss: the pole leaves by infinity at R = 1716 to 1717
        // ohm/m, its residue 1.6e-13 to 1.6e-16 of it, and at 1714 ohm/m, 2.8e-11, it is part of the form and grows
        for (r, g, length) in [("10.0", "3.96e-3", "0.5"), ("10.0", "4.024e-3", "0.5"), ("100.0", "3.976e-2", "0.5"), ("1716.0", "0.0", "0.3"), ("1717.0", "0.0", "0.3")] {
            LineRefusal::runs(&LineRefusal::single(r, g, length));
        }
        let refused = LineRefusal::of(&LineRefusal::single("1714.0", "0.0", "0.3"));
        assert!(refused.contains("txl: the Pade form of the line has a pole in the right half plane"), "{refused}");
    });
}

#[test]
fn a_heavy_leak_below_the_growing_pade_form_runs() {
    DeepStack::run(|| {
        // the line of the TXL-4 refusal at G = 0.2 S/m, whose Padé poles are all in the left half plane
        LineRefusal::runs("let y1 = SingleLossyTransmissionLine { r: 1.6667, l: 2.5e-7, g: 0.2, c: 1e-10, length: 0.3 }(a1, b1);");
    });
}

#[test]
fn a_coupled_loss_whose_pade_poles_grow_runs_at_their_mirror_images() {
    DeepStack::run(|| {
        // finding 69: the Padé propagation of the first mode has a pole at +2.385e8 1/s, which the fit takes at its mirror image
        // (kept where it was, the end voltages reach 5.8e36 V in 400 ns; mirrored, they decay, `tools/cpl/stability.py --run`)
        LineRefusal::runs(
            "let p1 = CoupledTransmissionLines::<2> { r: [[10.083, 2.414], [2.414, 3.098]], l: [[4.83e-7, 1.409e-7], [1.409e-7, 3.915e-7]], g: [[93.86e-3, -24.8e-3], [-24.8e-3, 208.5e-3]], c: [[50.71e-12, -14.58e-12], [-14.58e-12, 62.95e-12]], length: 0.7947 }([a1, a2], [b1, b2]);",
        );
    });
}

#[test]
fn a_lossless_mode_among_coupled_lossy_ones_runs() {
    DeepStack::run(|| {
        // finding 72: the odd mode of the first two lines carries no series loss, so it has no Padé form of its own
        let l = "[[3e-7, 6e-8, 3e-8], [6e-8, 3e-7, 3e-8], [3e-8, 3e-8, 2.8e-7]]";
        let c = "[[1e-10, -1e-11, -5e-12], [-1e-11, 1e-10, -5e-12], [-5e-12, -5e-12, 1.1e-10]]";
        for r in ["[[5.0, 5.0, 5.0], [5.0, 5.0, 5.0], [5.0, 5.0, 13.0]]", "[[5.0, 5.0, 0.0], [5.0, 5.0, 0.0], [0.0, 0.0, 8.0]]"] {
            LineRefusal::runs(&LineRefusal::three(r, l, c, "0.3"));
        }
    });
}

#[test]
fn the_square_root_of_a_shared_return_settles_at_the_lowest_samples() {
    DeepStack::run(|| {
        // finding 72: over this singular `R` the change of the iteration for `sqrt(Z Y)` stops falling above 1e-14 of the root
        let r = "[[1.139, 1.139, 1.139], [1.139, 1.139, 1.139], [1.139, 1.139, 1.139]]";
        let l = "[[2.363e-7, 5.936e-8, 8.191e-9], [5.936e-8, 1.663e-7, 2.749e-8], [8.191e-9, 2.749e-8, 2.684e-7]]";
        let c = "[[1.107e-10, -3.806e-11, -3.713e-12], [-3.806e-11, 1.563e-10, -3.156e-11], [-3.713e-12, -3.156e-11, 1.013e-10]]";
        LineRefusal::runs(&LineRefusal::three(r, l, c, "0.4206"));
    });
}

/// A bundle of eight coupled lines, the most the module admits: finding 74.
struct EightLines;

impl EightLines {
    /// The matrix whose entry `(i, j)` is `entry(i, j)`, in MSL.
    fn matrix(entry: impl Fn(usize, usize) -> f64) -> String {
        let row = |i: usize| (0..8).map(|j| format!("{:e}", entry(i, j))).collect::<Vec<_>>().join(", ");
        format!("[{}]", (0..8).map(|i| format!("[{}]", row(i))).collect::<Vec<_>>().join(", "))
    }

    /// The bundle, 0.3 m long, its resistances `scale` times 5 to 12 ohm/m on the diagonal and 1 ohm/m between lines.
    fn scaled(scale: f64) -> String {
        let r = Self::matrix(|i, j| scale * if i == j { 5.0 + i as f64 } else { 1.0 });
        let l = Self::matrix(|i, j| if i == j { 3e-7 } else { 6e-8 / i.abs_diff(j) as f64 });
        let c = Self::matrix(|i, j| match i.abs_diff(j) {
            0 => 1.2e-10,
            1 => -1e-11,
            _ => -1e-12,
        });
        let g = Self::matrix(|_, _| 0.0);
        let ends = |side: &str| (1..=8).map(|line| format!("{side}{line}")).collect::<Vec<_>>().join(", ");
        format!("let p1 = CoupledTransmissionLines::<8> {{ r: {r}, l: {l}, g: {g}, c: {c}, length: 0.3 }}([{}], [{}]);", ends("a"), ends("b"))
    }
}

#[test]
fn eight_lines_with_a_coupled_loss_are_set_up_within_the_step_limit() {
    DeepStack::run(|| {
        // finding 74: the setup of a coupled loss of eight lines, ten times the resistance of a cable, ends within Appendix C.2
        LineRefusal::runs(&EightLines::scaled(10.0));
    });
}

#[test]
fn four_lines_whose_stability_check_is_long_run() {
    DeepStack::run(|| {
        // finding 79: the check of this line ends at 401 frequencies, of the 1120 four lines may take
        let r = "[[1160.0, 78.3, -164.0, -531.0], [78.3, 296.0, -164.0, 21.4], [-164.0, -164.0, 889.0, -470.0], [-531.0, 21.4, -470.0, 3370.0]]";
        let l = "[[2.24e-07, 6.98e-08, 3.38e-08, 2.69e-08], [6.98e-08, 2.99e-07, 8.08e-08, 2.78e-08], [3.38e-08, 8.08e-08, 2.36e-07, 8.45e-08], [2.69e-08, 2.78e-08, 8.45e-08, 2.02e-07]]";
        let g = "[[0.00361, 0.00111, -0.000603, 0.000136], [0.00111, 0.0149, -0.00123, -0.000608], [-0.000603, -0.00123, 0.00839, -0.000431], [0.000136, -0.000608, -0.000431, 0.00395]]";
        let c = "[[8.24e-11, -1.2e-11, -1.22e-11, -1.29e-12], [-1.2e-11, 9.59e-11, -1.16e-11, -1.72e-12], [-1.22e-11, -1.16e-11, 8.25e-11, -2.2e-11], [-1.29e-12, -1.72e-12, -2.2e-11, 8.88e-11]]";
        LineRefusal::runs(&format!("let p1 = CoupledTransmissionLines::<4> {{ r: {r}, l: {l}, g: {g}, c: {c}, length: 0.293 }}([a1, a2, a3, a4], [b1, b2, b3, b4]);"));
    });
}

/// The stability check of the fitted line (`stability_doubt` of coupled.msl) on a fit moved away from the one the setup
/// keeps: a copy of coupled.msl with two functions that change the fit of the `cpl_mixed_ac` line and ask the check. No line of
/// the measured domain fails it by itself.
struct MovedFit;

impl MovedFit {
    /// The least eigenvalue of the fitted admittance at `s = 0` of the line, siemens (`tools/cpl/stability.py`): moved
    /// down by more, the fit has a natural frequency with a positive real part in every reference circuit.
    const LEAST_ADMITTANCE: f64 = 1.0893665726231666e-4;

    /// The functions appended to the copy: each is 1 when the check passes.
    const PROBE: &'static str = "
/// The modes of the asymmetric pair.
fn probe_modes() -> [[f64; 2]; 2] {
    voltage_modes([[3e-7, 6e-8], [6e-8, 2.5e-7]], [[1e-10, -1e-11], [-1e-11, 1.2e-10]])
}

/// The asymmetric pair in the coordinates of its modes.
fn probe_line() -> ModalLine<2> {
    let modes = probe_modes();
    let inverse = matrix_inverse(modes);
    let resistance = matrix_product(inverse, matrix_product([[5.0, 1.0], [1.0, 8.0]], transposed(inverse)));
    let inductance = matrix_product(inverse, matrix_product([[3e-7, 6e-8], [6e-8, 2.5e-7]], transposed(inverse)));
    let capacitance = matrix_product(transposed(modes), matrix_product([[1e-10, -1e-11], [-1e-11, 1.2e-10]], modes));
    ModalLine {
        resistance: resistance,
        conductance: [[0.0, 0.0], [0.0, 0.0]],
        inductance: [inductance[0][0], inductance[1][1]],
        capacitance: [capacitance[0][0], capacitance[1][1]],
        length: 0.3,
        delays: [(inductance[0][0] * capacitance[0][0]).sqrt() * 0.3, (inductance[1][1] * capacitance[1][1]).sqrt() * 0.3],
    }
}

/// The fit of the pair the setup keeps.
fn probe_fit(line: ModalLine<2>) -> FittedTerms<2> {
    fitted_terms_at(sampled_line(line), fit_poles(line, ExtraPoles::Equilibrium), equilibrium_terms(line))
}

/// 1 when `terms` is shown stable, refused as the setup refuses it otherwise.
fn probe_outcome(terms: FittedTerms<2>, line: ModalLine<2>) -> f64 {
    match stability_doubt(line_terms(probe_modes(), terms), line) {
        Some(doubt) => return panic(doubt.message()),
        None => {}
    }
    1.0
}

/// The stability check of the pair with its equilibrium admittance moved down by `amount`.
pub fn checked_with_admittance_moved(amount: f64) -> f64 {
    let line = probe_line();
    let moved = probe_fit(line);
    for j in 0..2 {
        let slow = moved.admittance.extra[0][j][j];
        moved.admittance.extra[0][j][j] = PoleTerm { constant: 0.0, residues: [slow.residues[0], slow.residues[1], slow.residues[2] + amount * slow.poles[2]], poles: slow.poles, complex: false };
    }
    probe_outcome(moved, line)
}

/// The stability check of the pair with the fastest extra pole of the first mode's propagation moved to `scale` times
/// itself.
pub fn checked_with_a_pole_moved(scale: f64) -> f64 {
    let line = probe_line();
    let moved = probe_fit(line);
    for j in 0..2 {
        for k in 0..2 {
            let term = moved.propagation.extra[0][j][k];
            moved.propagation.extra[0][j][k] = PoleTerm { constant: 0.0, residues: term.residues, poles: [scale * term.poles[0], term.poles[1], term.poles[2]], complex: false };
        }
    }
    probe_outcome(moved, line)
}
";

    /// The outcome of the check with the admittance moved down by `share` of its least eigenvalue.
    fn with_admittance_moved(share: f64) -> Result<(), String> {
        Self::checked("checked_with_admittance_moved", share * Self::LEAST_ADMITTANCE)
    }

    /// The elaboration of a design that asks `function` of the copy with `argument`: nothing, or the text of its refusal.
    fn checked(function: &str, argument: f64) -> Result<(), String> {
        Self::checked_in(&Self::source(), function, argument)
    }

    /// The text of coupled.msl.
    fn source() -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/std/spice/line/coupled.msl")).expect("coupled.msl")
    }

    /// `checked` on a copy of the text `text`.
    fn checked_in(text: &str, function: &str, argument: f64) -> Result<(), String> {
        let scratch = tempfile::tempdir().expect("a scratch directory");
        std::fs::write(scratch.path().join("coupled.msl"), format!("{text}{}", Self::PROBE)).expect("the copy is written");
        let path = scratch.path().join("moved.msl");
        let design = format!(
            "mod coupled;\nuse coupled::{function};\npub module Held(p: Electrical, n: Electrical) {{ value: f64 where value == 1.0; }}\nanalog for Held {{ i(p, n) +> v(p, n) * value; }}\nmodule Top() {{ signal a: Electrical; let held = Held {{ value: {function}({argument:e}) }}(a, gnd); }}\n"
        );
        std::fs::write(&path, design).expect("the design is written");
        ParityProject::new(&path).operating_point("Top")
    }
}

#[test]
fn the_stability_check_refuses_a_fit_with_an_unstable_pole() {
    DeepStack::run(|| {
        // CPL-9: on the prototype the reference circuits of the fit moved by 0.9 decay for 2 ms and those moved by 1.1 grow
        // (`tools/cpl/stability.py --run 2e-3 asymmetric:0.9 asymmetric:1.1`); the check tells the two apart
        let stable = MovedFit::with_admittance_moved(0.9);
        assert!(stable.is_ok(), "refused with:\n{}", stable.unwrap_err());
        let refused = MovedFit::with_admittance_moved(1.1).expect_err("a fit with an unstable pole is refused");
        assert!(refused.contains("cpl: the fitted line is not shown stable in the reference circuit with 50 ohm far ends"), "{refused}");
    });
}

#[test]
fn the_stability_check_refuses_a_term_with_a_pole_in_the_right_half_plane() {
    DeepStack::run(|| {
        // finding 69: the count of unstable natural frequencies rests on every pole of the fit being in the left half plane
        let kept = MovedFit::checked("checked_with_a_pole_moved", 1.0);
        assert!(kept.is_ok(), "refused with:\n{}", kept.unwrap_err());
        let refused = MovedFit::checked("checked_with_a_pole_moved", -1.0).expect_err("a growing term is refused");
        assert!(refused.contains("cpl: a pole of the fitted line is not in the left half plane during setup of CPL"), "{refused}");
    });
}

#[test]
fn a_stability_check_that_runs_out_of_frequencies_says_so() {
    DeepStack::run(|| {
        // finding 79: a stable fit whose check may take 10 frequencies is refused for that, not as unstable
        let budget = "const STABILITY_BUDGET: usize = 17920;";
        let source = MovedFit::source();
        assert!(source.contains(budget), "coupled.msl declares the budget of the check");
        let shortened = source.replace(budget, "const STABILITY_BUDGET: usize = 40;");
        let refused = MovedFit::checked_in(&shortened, "checked_with_a_pole_moved", 1.0).expect_err("an unfinished check is refused");
        assert!(refused.contains("cpl: the stability check of the fitted line ran out of frequencies before it ended"), "{refused}");
    });
}

#[test]
fn the_contract_of_a_coupled_loss_is_the_bound_the_setup_refuses_above() {
    DeepStack::run(|| {
        // the setup refuses a fit whose reference error is above `FIT_BOUND`; the contract states that bound
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/std/spice/line/coupled.msl")).expect("coupled.msl");
        let bound: f64 = text
            .lines()
            .find_map(|line| line.strip_prefix("const FIT_BOUND: f64 = ").and_then(|rest| rest.strip_suffix(';')))
            .expect("coupled.msl declares FIT_BOUND")
            .parse()
            .expect("FIT_BOUND is a number");
        assert_eq!(bound, ToleranceContract::COUPLED_LINE_FIT.abstol(), "FIT_BOUND of coupled.msl is COUPLED_LINE_FIT");
        assert_eq!(ToleranceContract::COUPLED_LINE_FIT.reltol(), 0.0);
    });
}

#[test]
fn a_coupled_loss_beyond_the_stated_accuracy_is_refused() {
    DeepStack::run(|| {
        // `cpl_lossy_ac` at 3 m misses by 2.023e-2 V in the reference circuits (measure.py lossy_3m), at the edge of two bands:
        // refused by name, the band either of the two it borders, which one a rounding may move (finding 66)
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic/cpl_refused.msl");
        let text = ParityProject::new(&path).operating_point("CplRefused").expect_err("a coupled loss beyond the stated accuracy is refused");
        let bands = ["1e-2 to 2e-2 V", "2e-2 to 5e-2 V"];
        assert!(text.contains("cpl: the fitted line misses the exact line by "), "{text}");
        assert!(bands.iter().any(|band| text.contains(&format!("by {band} in the reference circuit"))), "{text}");
    });
}

/// The exact end voltages of the twin `coupled/pair_coupled_loss` in time, at the instants off the arrivals of the edges:
/// `analytic/cpl_mixed_tran.tsv`, by Fourier synthesis of the exact line (`.specs/features/spice-models/tools/cpl/golden.py
/// transient`).
struct CoupledLossTransient;

impl CoupledLossTransient {
    /// The step cap of the run, seconds: the step of ngspice's deck.
    const STEP: f64 = 0.02e-9;
    /// The end of the run, seconds: past the last row of the golden.
    const STOP: f64 = 20.5e-9;

    /// The rows of the golden: time, node, voltage.
    fn golden() -> Vec<(f64, String, f64)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic/cpl_mixed_tran.tsv");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        text.lines().filter(|line| !line.starts_with('#')).map(Self::row).collect()
    }

    /// One row of the table.
    fn row(line: &str) -> (f64, String, f64) {
        let fields: Vec<&str> = line.split('\t').collect();
        let number = |index: usize| fields[index].parse::<f64>().unwrap_or_else(|error| panic!("{line}: {error}"));
        (number(0), fields[1].to_string(), number(2))
    }
}

#[test]
fn the_coupled_loss_transient_equals_the_exact_line() {
    DeepStack::run(|| {
        // ngspice-47 is off at this loss (CPL-1, the reason cell of pair_coupled_loss); the fitted terms, their delays and the
        // currents held at zero before each mode's delay are held to the exact line off the edges, by a bound zeroed residues miss
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/coupled/pair_coupled_loss.msl");
        let nodes: Vec<String> = ["a1", "a2", "b1", "b2"].iter().map(|node| node.to_string()).collect();
        let waveforms = TwinTrace::load("pair_coupled_loss", &path).waveforms(&nodes, CoupledLossTransient::STOP, CoupledLossTransient::STEP);
        let golden = CoupledLossTransient::golden();
        assert_eq!(golden.len(), 140, "the golden has the 35 instants off the edges, of four nodes");
        for (time, node, voltage) in golden {
            let index = nodes.iter().position(|name| *name == node).expect("a node of the twin");
            let quantity = format!("v({node})");
            let point = Point::new("pair_coupled_loss", &quantity, Coordinate::Time(time));
            ToleranceContract::COUPLED_LINE_TRANSIENT.assert(&point, voltage, waveforms[index].at(time).expect("inside the run"));
        }
    });
}

/// The exact end voltages of a sine twin that starts from a nonzero operating point (fix round 4, finding 61): ngspice's
/// `txl` and `cpl` do not start from it (two recorded deviations), so the twin is held to the line itself, by Fourier
/// synthesis (`.specs/features/spice-models/tools/cpl/sine.py`), at every 0.1 ns of its run.
struct SineGolden;

impl SineGolden {
    /// The step cap of the run, seconds: a thousandth of the 0.1 ns rows, so the integrator's error is not the line's.
    const STEP: f64 = 1e-12;

    /// The rows of `analytic/<file>`: time, node, voltage.
    fn golden(file: &str) -> Vec<(f64, String, f64)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic").join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        text.lines().filter(|line| !line.starts_with('#')).map(CoupledLossTransient::row).collect()
    }

    /// Holds the twin `<directory>/<case>` on `nodes` to the rows of `file` under `TRAN_VOLTAGE`, a run to `stop`.
    fn hold(directory: &str, case: &str, nodes: &[&str], file: &str, stop: f64) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line").join(directory).join(format!("{case}.msl"));
        let nodes: Vec<String> = nodes.iter().map(|node| node.to_string()).collect();
        let waveforms = TwinTrace::load(case, &path).waveforms(&nodes, stop, SineGolden::STEP);
        let golden = SineGolden::golden(file);
        assert_eq!(golden.len(), nodes.len() * (stop / 1e-10).round() as usize, "a row per node every 0.1 ns");
        for (time, node, voltage) in golden {
            let index = nodes.iter().position(|name| *name == node).expect("a node of the twin");
            let quantity = format!("v({node})");
            let point = Point::new(case, &quantity, Coordinate::Time(time));
            ToleranceContract::TRAN_VOLTAGE.assert(&point, voltage, waveforms[index].at(time).expect("inside the run"));
        }
    }
}

#[test]
fn the_coupled_sine_starts_from_its_operating_point_and_follows_the_exact_line() {
    DeepStack::run(|| {
        // pair_sine: a cosine, so the run starts at a1 = b1 = 0.5 V; the exact line from that state (ngspice jumps, CPL-8)
        SineGolden::hold("coupled", "pair_sine", &["a1", "a2", "b1", "b2"], "pair_sine_tran.tsv", 20e-9);
    });
}

#[test]
fn the_lossy_sine_starts_from_its_operating_point_and_follows_its_pade_line() {
    DeepStack::run(|| {
        // single_lossy/sine: the run starts at a = 0.8329 V; the Padé two-port of txlsetup.c from that state (ngspice jumps
        // to 0.9557 V, TXL-3); that two-port is 21.7 mV from the exact line here, the model's own error (`sine.py txl_gap`),
        // 18 mV of it an offset: its series resistance is 235.29 ohm where R length is 199.2, so the run settles about another
        // mean than it starts from
        SineGolden::hold("single_lossy", "sine", &["a", "b"], "txl_sine_tran.tsv", 60e-9);
    });
}

/// One term as `analytic/pole_steps` runs it: its poles and residues, the second and third a complex pair for `complex`.
struct PoleTermValues {
    /// The poles [1/s], or the real pole and the two parts of the pair.
    poles: [f64; 3],
    /// The residues, or the real pole's and the two parts of the pair's.
    residues: [f64; 3],
    /// Whether the second and third entries are a complex pair.
    complex: bool,
}

impl PoleTermValues {
    /// Three real poles.
    const REAL: PoleTermValues = PoleTermValues { poles: [-1.0e9, -3.0e8, -2.0e9], residues: [2.0e8, -1.0e8, 3.0e8], complex: false };
    /// A real pole and a complex pair.
    const PAIR: PoleTermValues = PoleTermValues { poles: [-5.0e8, -4.0e8, 1.5e9], residues: [1.0e8, 3.0e8, -2.0e8], complex: true };
    /// Three poles that coincide.
    const EQUAL: PoleTermValues = PoleTermValues { poles: [-7.0e8, -7.0e8, -7.0e8], residues: [2.0e8, 3.0e8, -1.0e8], complex: false };

    /// The partial fractions `residue / (s - pole)` the term is the sum of, a complex pair as its two conjugates.
    fn fractions(&self) -> Vec<(Phasor, Phasor)> {
        let real = |k: usize| (Phasor::new(self.poles[k], 0.0), Phasor::new(self.residues[k], 0.0));
        if !self.complex {
            return vec![real(0), real(1), real(2)];
        }
        let (pole, residue) = ((self.poles[1], self.poles[2]), (self.residues[1], self.residues[2]));
        vec![real(0), (Phasor::new(pole.0, pole.1), Phasor::new(residue.0, residue.1)), (Phasor::new(pole.0, -pole.1), Phasor::new(residue.0, -residue.1))]
    }

    /// The exact value at `time` of the term of the input through `corners` (constant after the last), from the equilibrium
    /// of the first: on each piece `u = a + b s` the filter `dw/dt = p (w - u)` of a pole is `a + b s + b / p +
    /// (w(0) - a - b / p) e^(p s)`.
    fn exact(&self, corners: &[(f64, f64)], time: f64) -> f64 {
        let mut value = 0.0;
        for (pole, residue) in self.fractions() {
            let mut state = Phasor::new(corners[0].1, 0.0);
            for (index, &(start, from)) in corners.iter().enumerate() {
                if time <= start {
                    break;
                }
                let (end, to) = corners.get(index + 1).copied().unwrap_or((f64::INFINITY, from));
                let slope = if end.is_finite() && end > start { (to - from) / (end - start) } else { 0.0 };
                let span = time.min(end) - start;
                let lead = Phasor::new(slope, 0.0).over(pole);
                let free = state.plus(Phasor::new(-from, 0.0)).plus(lead.times(Phasor::new(-1.0, 0.0)));
                let decayed = free.times(pole.times(Phasor::new(span, 0.0)).exponential());
                state = Phasor::new(from + slope * span, 0.0).plus(lead).plus(decayed);
            }
            // the term's value of a unit-gain state: `-residue / pole` of it
            value -= residue.over(pole).times(state).real;
        }
        value
    }

    /// The exact response at `frequency` hertz.
    fn response(&self, frequency: f64) -> Phasor {
        let s = Phasor::new(0.0, 2.0 * std::f64::consts::PI * frequency);
        self.fractions().into_iter().fold(Phasor::new(0.0, 0.0), |sum, (pole, residue)| sum.plus(residue.over(s.plus(pole.times(Phasor::new(-1.0, 0.0))))))
    }
}

/// The twin `analytic/pole_steps`.
struct PoleSteps;

impl PoleSteps {
    /// The corners of the source of the nodes `real`, `pair` and `equal`.
    const CORNERS: [(f64, f64); 5] = [(0.0, 0.3), (2e-9, 0.3), (2.1e-9, 1.0), (6e-9, 1.0), (6.5e-9, -0.5)];
    /// The time of the event that sets the source of `jumped`.
    const JUMP: f64 = 5e-9;
    /// The end of the run, seconds.
    const STOP: f64 = 20e-9;
    /// The largest step, seconds: long against the poles' time constants, so that the step's exactness shows.
    const STEP: f64 = 1e-9;
    /// The largest difference between an exact step and its exact answer: rounding.
    const ROUNDING: f64 = 1e-12;

    /// The twin, compiled and bound.
    fn bench() -> Bench {
        Bench::load_file("pole_steps", Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic/pole_steps.msl"))
    }
}

#[test]
fn the_pole_filters_step_exactly_through_changing_rejected_and_restarted_steps() {
    DeepStack::run(|| {
        let mut bench = PoleSteps::bench();
        let mut options = TransientAnalysisOptions::new(PoleSteps::STOP, PoleSteps::STEP / 100.0);
        options.max_time_step = PoleSteps::STEP;
        let result = bench.circuit().transient(options, AnalysisContext::default()).expect("transient").solve().expect("the transient solves");
        assert!(result.stats.steps_rejected > 0, "the run rejected no step, so a rejected step was not tried: {:?}", result.stats);
        let times: Vec<f64> = result.iter().map(|moment| moment.time()).collect();
        let steps: Vec<f64> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let (shortest, longest) = steps.iter().fold((f64::INFINITY, 0.0_f64), |(low, high), &step| (low.min(step), high.max(step)));
        assert!(longest > 10.0 * shortest, "the steps are all of one size: {shortest} to {longest}");
        let cases = [("real", &PoleTermValues::REAL), ("pair", &PoleTermValues::PAIR), ("equal", &PoleTermValues::EQUAL)];
        for (node, term) in cases {
            let identifier = bench.node(node);
            for moment in result.iter() {
                let found = moment.get_node(&identifier).expect("the node has a value");
                let exact = term.exact(&PoleSteps::CORNERS, moment.time());
                assert!((found - exact).abs() < PoleSteps::ROUNDING, "v({node}) at {}: {found}, exactly {exact}", moment.time());
            }
        }
        // the first step after the event reads the new value and takes the input as a line over it: exact for that input
        let first = times.iter().copied().find(|&time| time > PoleSteps::JUMP).expect("a step after the event");
        let ramped = [(0.0, 0.3), (PoleSteps::JUMP, 0.3), (first, 1.0)];
        let identifier = bench.node("jumped");
        for moment in result.iter() {
            let found = moment.get_node(&identifier).expect("the node has a value");
            let exact = PoleTermValues::REAL.exact(&ramped, moment.time());
            assert!((found - exact).abs() < PoleSteps::ROUNDING, "v(jumped) at {}: {found}, exactly {exact}", moment.time());
        }
        // and that line is within `0.7 h sum |r| / 2` of the jump the event makes, `h` the first step after it
        let jumped = [(0.0, 0.3), (PoleSteps::JUMP, 0.3), (PoleSteps::JUMP * (1.0 + 1e-12), 1.0)];
        let bound = 0.5 * 0.7 * (first - PoleSteps::JUMP) * PoleTermValues::REAL.residues.iter().map(|residue| residue.abs()).sum::<f64>();
        let worst = result.iter().map(|moment| (moment.get_node(&identifier).expect("a value") - PoleTermValues::REAL.exact(&jumped, moment.time())).abs()).fold(0.0, f64::max);
        eprintln!("pole_steps: first step after the event {:e} s, largest error against the jump {worst:e} V (bound {bound:e})", first - PoleSteps::JUMP);
        assert!(worst <= bound, "after the event the filters are {worst} V from the jump, bound {bound}");
    });
}

#[test]
fn the_pole_filters_answer_a_sweep_exactly() {
    DeepStack::run(|| {
        let mut bench = PoleSteps::bench();
        let options = AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e10, steps: 5, logarithmic: true };
        let sweep = bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).expect("the sweep solves");
        for (node, term) in [("real", &PoleTermValues::REAL), ("pair", &PoleTermValues::PAIR), ("equal", &PoleTermValues::EQUAL)] {
            let identifier = bench.node(node);
            for step in sweep.iter() {
                let found = step.get_node(&identifier).expect("a value at every frequency");
                let exact = term.response(step.frequency);
                let apart = Phasor::new(found.re - exact.real, found.im - exact.imaginary).magnitude();
                assert!(apart < PoleSteps::ROUNDING, "v({node}) at {} Hz: {found}, exactly {} + j {}", step.frequency, exact.real, exact.imaginary);
            }
        }
    });
}

/// The size of the system a twin of the lines solves.
struct LineSystem;

impl LineSystem {
    /// The unknowns of `tests/spice/line/<twin>.msl` and the matrix positions its devices can stamp.
    fn size(twin: &str) -> (usize, usize) {
        let mut bench = Bench::load_file(twin, Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/spice/line/{twin}.msl")));
        let circuit = bench.circuit();
        let unknowns: std::collections::BTreeSet<usize> = circuit.netlist().all_references().into_iter().filter_map(|reference| reference.index()).collect();
        (unknowns.len(), circuit.bound().analog.plan().pattern().len())
    }
}

impl LineSystem {
    /// Holds the size of each twin of `pinned` to its pin.
    fn hold(pinned: &[(&str, (usize, usize))]) {
        let found: Vec<(&str, (usize, usize))> = pinned.iter().map(|&(twin, _)| (twin, Self::size(twin))).collect();
        eprintln!("GATE unknowns and matrix positions: {found:?}");
        assert_eq!(found, pinned.to_vec());
    }
}

#[test]
fn the_lines_of_one_and_two_conductors_solve_the_unknowns_their_filters_leave() {
    DeepStack::run(|| LineSystem::hold(&[("single_lossy/step_matched", (120, 472)), ("coupled/pair_crosstalk", (639, 3240))]));
}

#[test]
fn four_coupled_lines_solve_the_unknowns_their_filters_leave() {
    DeepStack::run(|| LineSystem::hold(&[("coupled/four_lines", (2489, 16550))]));
}
