//! Scope: the parity of the switches of `std::spice::switch` with ngspice-47 (design §6.2): the matrix of the two switches
//! walked against the real oracle, every cell compared under its contract, and what ngspice-47 computes open and the library
//! closed, held to its closed form: the noise of the closed switches, and the current switch given on inside its band.

use std::path::{Path, PathBuf};

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, NoiseAnalysisOptions};

use super::family_matrix::FamilyMatrix;

/// The matrices of the switches: `tests/spice/switch/<matrix>`.
struct SwitchMatrix;

impl SwitchMatrix {
    /// The directory of the matrix `matrix`.
    fn directory(matrix: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/switch").join(matrix)
    }

    /// Walks the matrix `matrix` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(matrix: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("switch", matrix))
    }
}

#[test]
fn the_switches_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = SwitchMatrix::walk("switches");
    assert!(cells >= 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The output noise of a closed switch twin of the matrix `switches`, whose cell is a recorded deviation of ngspice-47: the
/// oracle computes every switch open in a noise run (`swload.c` lines 62-64), so the twin is held to its closed form.
struct ClosedSwitchNoise;

impl ClosedSwitchNoise {
    /// ngspice's Boltzmann constant (`CONSTboltz`), the one `std::spice::constants::BOLTZMANN` holds [J/K].
    const BOLTZMANN: f64 = 1.38064852e-23;

    /// The run's temperature when no option sets it [K].
    const ROOM: f64 = 300.15;

    /// The resistance from the input to the output node `a` in the twins [Ω]: `R1`, noiseless.
    const SOURCE_RESISTANCE: f64 = 1000.0;

    /// The closed resistance of the switches of the twins [Ω].
    const ON_RESISTANCE: f64 = 1.0;

    /// The closed form: the switch's thermal noise current `4 k T / ron` into the node impedance `1k || ron`, in V/√Hz.
    fn density() -> f64 {
        let parallel = Self::SOURCE_RESISTANCE * Self::ON_RESISTANCE / (Self::SOURCE_RESISTANCE + Self::ON_RESISTANCE);
        (4.0 * Self::BOLTZMANN * Self::ROOM / Self::ON_RESISTANCE * parallel * parallel).sqrt()
    }

    /// Solves the noise of the twin `case` over 1 kHz to 10 kHz at the node `a`, input `vin`, and asserts each density.
    fn assert_case(case: &str) -> usize {
        let path = SwitchMatrix::directory("switches").join(format!("{case}.msl"));
        let mut bench = Bench::load_file(case, path);
        let sweep = AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e4, steps: 10, logarithmic: true };
        let options = NoiseAnalysisOptions { sweep_options: sweep, output_node: bench.node("a"), reference_node: NodeIdentifier::Gnd, input_source_name: Some(bench.path("vin")), output_flow: None };
        let result = bench.circuit().noise(options, AnalysisContext::default()).expect("the noise analysis starts").solve().expect("the noise sweep solves");
        let wanted = Self::density();
        for (frequency, squared) in result.frequencies.iter().zip(&result.out_noise_squared) {
            ToleranceContract::NOISE_CLOSED_FORM.assert(&Point::new(case, "onoise", Coordinate::Frequency(*frequency)), wanted, squared.sqrt());
        }
        result.frequencies.len()
    }
}

#[test]
fn the_closed_switch_has_the_thermal_noise_of_its_on_resistance() {
    assert!(ClosedSwitchNoise::assert_case("noise_closed") > 0);
}

#[test]
fn the_closed_current_switch_has_the_thermal_noise_of_its_on_resistance() {
    assert!(ClosedSwitchNoise::assert_case("noise_current") > 0);
}

#[test]
fn a_current_switch_given_on_stays_closed_inside_its_band() {
    /// The resistance of the closed switch of the twin [Ω] (`ron`), behind the 1 kΩ of `R1` from 5 V.
    const ON_RESISTANCE: f64 = 10.0;
    let path = SwitchMatrix::directory("switches").join("current_band_on.msl");
    let mut bench = Bench::load_file("current_band_on", path);
    let output = bench.node("out");
    let result = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    let wanted = 5.0 * ON_RESISTANCE / (1000.0 + ON_RESISTANCE);
    let found = result.get_node(&output).expect("the node is solved");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("current_band_on", "v(out)", Coordinate::OperatingPoint), wanted, found);
}
