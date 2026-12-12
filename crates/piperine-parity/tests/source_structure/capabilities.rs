//! The capabilities the first `std::spice` families assume (design §8 N11, N14, N16 and the value inputs): a
//! `pub` node of an instance connected to a sibling, a `laplace_nd` filter whose coefficients are body `let`s over params, a
//! function returning a template through an alias under `Fn(P)`, a result module with a param block placed inside a value
//! input, and an `at` whose argument is a param of a result module. The models are in `tests/capabilities/`; every expected
//! value is computed here from the closed form. The backend is the compiled one only (MD-92 of interpreter-removal).
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::probe::OutputProbe;
use piperine_parity::source::run::SourceRun;

/// The model files of `tests/capabilities/`.
const RUN: SourceRun = SourceRun::in_directory("tests/capabilities");

/// The closed forms of the models.
struct ClosedForms;

impl ClosedForms {
    /// A current pushed into a node through a conductance: the node settles at `amps / conductance`.
    fn node(amps: f64, conductance: f64) -> f64 {
        amps / conductance
    }

    /// The middle of a divider of the conductances `upper` and `lower` driven at `drive`.
    fn divider(drive: f64, upper: f64, lower: f64) -> f64 {
        drive * upper / (upper + lower)
    }
}

#[test]
fn a_pub_node_of_an_instance_connects_to_a_sibling() {
    // N16 (§8.2.8): `source.tap` takes 1 mA and the sibling `load` of 0.5 mS is connected to it, so the node sits at 2 V
    let seen = RUN.operating_point("sibling_node.msl", "Rig", &["source.tap"]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("sibling", "v(source.tap)", Coordinate::OperatingPoint), ClosedForms::node(1e-3, 0.5e-3), seen[0]);
}

#[test]
fn a_laplace_filter_with_coefficients_over_params_is_its_rc_low_pass() {
    // N11 (§22.2.14), SM-04 AC 1: the denominator `[1, r * c]`, a body `let` over params, is a param value of an inlined placement
    // read in place (GAPS L101 closed): with r = 1 kOhm and c = 1 uF, |v(o)| = 1 / sqrt(1 + (2 pi f r c)^2), 1 / sqrt 2 at the pole
    let pole = 1.0 / (2.0 * std::f64::consts::PI * 1e3 * 1e-6);
    let magnitudes = OutputProbe::new(RUN.project("laplace_coefficients.msl")).ac_magnitudes("Rig", pole / 10.0, pole * 10.0, 3);
    assert_eq!(magnitudes.len(), 3, "{magnitudes:?}");
    for (frequency, magnitude) in magnitudes {
        let wanted = 1.0 / (1.0 + (frequency / pole).powi(2)).sqrt();
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("laplace over params", "|v(o)|", Coordinate::Frequency(frequency)), wanted, magnitude);
    }
}

#[test]
fn a_function_returns_a_template_through_an_alias_under_fn() {
    // N14 (§8.4): `pick(true, 2)` is `Strong` (g = 4) with m = 2, so the lower leg is 8 against the upper 1; `pick(false, 3)` is
    // `Weak` (g = 1) with m = 3, so the lower leg is 3
    let strong = RUN.operating_point("template_function.msl", "Rig", &["mid"]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("strong", "v(mid)", Coordinate::OperatingPoint), ClosedForms::divider(1.0, 1.0, 8.0), strong[0]);
    let weak = RUN.operating_point("template_function.msl", "RigWeak", &["mid"]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("weak", "v(mid)", Coordinate::OperatingPoint), ClosedForms::divider(1.0, 1.0, 3.0), weak[0]);
}

#[test]
fn a_result_module_with_a_param_block_sits_inside_a_value_input_and_its_at_reads_a_param() {
    // `Source(o, Pulse { delay: 2u, high: 5.0 }())`: 0 V until the `at(delay)` of the result module's own param, 5 V after
    let waveform = OutputProbe::new(RUN.project("value_input_result.msl")).transient("Rig", 4e-6, 0.05e-6);
    for (time, wanted) in [(1.0e-6, 0.0), (1.9e-6, 0.0), (2.1e-6, 5.0), (3.0e-6, 5.0), (4.0e-6, 5.0)] {
        let actual = waveform.at(time).unwrap_or_else(|| panic!("no point at {time} s"));
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("pulse", "v(o)", Coordinate::Time(time)), wanted, actual);
    }
}
