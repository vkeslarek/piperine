//! Scope: the parity of the BSIM transistors of `std::spice::bsim` with ngspice-47 (design §6.2): the matrices of the
//! family walked against the real oracle, and the channel and flicker noise, which ngspice-47 computes from a state index
//! (deviation BSIM-1), held to their closed forms.

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::twin_trace::{NoiseProbe, TwinTrace};
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the BSIM family: `tests/spice/bsim/<matrix>`.
pub(super) struct BsimMatrix;

impl BsimMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_bsim1_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim1");
    assert!(cells >= 30 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim2");
    assert!(cells >= 30 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The closed forms of `b1noi.c` and `b2noi.c` with the device's own `gm` and `cd`: the channel noise `8/3 k T |gm| m` and
/// the flicker noise `kf m |cd|^af / (f weff leff cox^2)`, both currents across the channel, read at the drain node of the
/// twin `analytic/bsim<level>_noise.msl` through its impedance `1 / (1 / R + gds)`.
struct NoiseClosedForm {
    /// The twin's file name in `tests/spice/bsim/analytic`.
    twin: &'static str,
    /// The card's `tox` [µm].
    oxide_thickness: f64,
    /// The card's `dl` [µm].
    length_reduction: f64,
    /// The card's `dw` [µm].
    width_reduction: f64,
}

impl NoiseClosedForm {
    /// `BOLTZMANN` of `std::spice::constants` [J/K].
    const BOLTZMANN: f64 = 1.38064852e-23;
    /// The run's temperature, 27 C [K].
    const KELVIN: f64 = 300.15;
    /// `OXIDE_PERMITTIVITY` of the BSIM modules [F/cm].
    const OXIDE_PERMITTIVITY: f64 = 3.453e-13;
    /// The twin's `kf` and `af`.
    const FLICKER: (f64, f64) = (1e-26, 1.2);
    /// The twin's drawn length and width [m].
    const SIZE: (f64, f64) = (1e-5, 5e-5);
    /// The drain load of the twin [ohm].
    const LOAD: f64 = 1.0;
    /// The step of the central differences [V].
    const STEP: f64 = 1e-3;

    /// The operating point of `m0`: the drain current, `gm` and `gds` from the supply currents of `m0` to `m4`. With the
    /// load `R`, a supply current `I` moves as `dI = gm dvg / (1 + gds R)` and `dI = gds dvs / (1 + gds R)`.
    fn operating_point(trace: &mut TwinTrace) -> (f64, f64, f64) {
        let currents = trace.source_currents(&["vs0", "vs1", "vs2", "vs3", "vs4"]);
        let measured_output = (currents[4] - currents[3]).abs() / (2.0 * Self::STEP);
        let output = measured_output / (1.0 - measured_output * Self::LOAD);
        let transconductance = (currents[2] - currents[1]).abs() / (2.0 * Self::STEP) * (1.0 + output * Self::LOAD);
        (currents[0].abs(), transconductance, output)
    }

    /// Holds the densities of the sources `id` and `1overf` of `m0` at `d0` to the closed forms, over 1 kHz to 1 MHz.
    fn check(&self) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim/analytic").join(self.twin);
        let mut trace = TwinTrace::load(self.twin, &path);
        let (current, transconductance, output) = Self::operating_point(&mut trace);
        let impedance = 1.0 / (1.0 / Self::LOAD + output);
        let oxide = Self::OXIDE_PERMITTIVITY / (self.oxide_thickness * 1.0e-4);
        let area = (Self::SIZE.0 - self.length_reduction * 1e-6) * (Self::SIZE.1 - self.width_reduction * 1e-6);
        let channel = 8.0 / 3.0 * Self::BOLTZMANN * Self::KELVIN * transconductance;
        for (frequency, density) in trace.noise_density(&NoiseProbe { output: "d0", input: "vg0", instance: "m0", source: "id", sweep: (1e3, 1e6, 4) }) {
            ToleranceContract::NOISE.assert(&Point::new(self.twin, "onoise(m0.id)", Coordinate::Frequency(frequency)), (channel * impedance * impedance).sqrt(), density.sqrt());
        }
        let (coefficient, exponent) = Self::FLICKER;
        for (frequency, density) in trace.noise_density(&NoiseProbe { output: "d0", input: "vg0", instance: "m0", source: "1overf", sweep: (1e3, 1e6, 4) }) {
            let flicker = coefficient * current.powf(exponent) / (frequency * area * oxide * oxide);
            ToleranceContract::NOISE.assert(&Point::new(self.twin, "onoise(m0.1overf)", Coordinate::Frequency(frequency)), (flicker * impedance * impedance).sqrt(), density.sqrt());
        }
    }
}

#[test]
fn the_bsim1_channel_and_flicker_noise_equal_their_closed_forms() {
    NoiseClosedForm { twin: "bsim1_noise.msl", oxide_thickness: 0.03, length_reduction: 0.797991, width_reduction: 0.477402 }.check();
}

#[test]
fn the_bsim2_channel_and_flicker_noise_equal_their_closed_forms() {
    NoiseClosedForm { twin: "bsim2_noise.msl", oxide_thickness: 0.015, length_reduction: 0.1553, width_reduction: 0.0 }.check();
}

/// The small-signal gain of a twin against the slope of its own operating point, where ngspice-47's hand derivatives are
/// not those of its current (deviations BSIM-4, BSIM-5).
struct GainAgainstSlope;

impl GainAgainstSlope {
    /// The gate bias of the twins [V] and the half step of the central difference [V]: 10 mV, so that Newton's error
    /// is far below the difference, while the curvature moves the slope by under 6e-5 (measured on ngspice-47's
    /// curves of the three twins, steps of 1 mV and 10 mV).
    const BIAS: (f64, f64) = (2.0, 1e-2);

    /// Holds the gain `v(d) / v(vin)` at 10 Hz of the twin `twin` to `dv(d) / dv1.dc`, the real part, the
    /// imaginary part under the floor of the contract.
    fn check(twin: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim/analytic").join(twin);
        let mut trace = TwinTrace::load(twin, &path);
        let (_, magnitude, phase) = trace.response("d", 10.0, 10.0, 1)[0];
        let (bias, step) = Self::BIAS;
        trace.set("v1", "dc", bias + step);
        let above = trace.node_voltage("d");
        trace.set("v1", "dc", bias - step);
        let below = trace.node_voltage("d");
        let slope = (above - below) / (2.0 * step);
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new(twin, "Re v(d) at 10 Hz", Coordinate::Frequency(10.0)), slope, magnitude * phase.cos());
    }
}

#[test]
fn the_reverse_bsim_ac_gain_is_the_slope_of_its_dc() {
    GainAgainstSlope::check("bsim1_reverse.msl");
    GainAgainstSlope::check("bsim2_reverse.msl");
}

#[test]
fn the_forward_body_biased_bsim2_ac_gain_is_the_slope_of_its_dc() {
    GainAgainstSlope::check("bsim2_body_bias.msl");
}
