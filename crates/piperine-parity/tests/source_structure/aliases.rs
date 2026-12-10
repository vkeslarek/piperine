//! `alias` on the compiled backend: the same circuit placed through aliases and written out
//! in full gives the same operating point, the same AC magnitudes and the same transient, point for point, and the numbers
//! are the closed forms of the circuit. The designs are the benches of `tests/aliases/lowpass.msl`. The backend is the
//! compiled one only: a design is always compiled (MD-92 of interpreter-removal), so no interpreter run is written.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::probe::OutputProbe;
use piperine_parity::project::ParityProject;

/// The model file `tests/aliases/lowpass.msl`, loaded as a project.
struct AliasModels;

impl AliasModels {
    /// The project of `tests/aliases/lowpass.msl`.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/aliases/lowpass.msl");
        ParityProject::new(&path)
    }

    /// The probe over the benches of the file.
    fn probe() -> OutputProbe {
        OutputProbe::new(AliasModels::project())
    }
}

#[test]
fn the_operating_point_through_an_alias_is_the_one_written_out() {
    // SPM-48: the source is 0 V at time zero and no current flows at DC, so the output is 0 V
    let probe = AliasModels::probe();
    for (aliased, written) in [("AliasedBench", "WrittenBench"), ("AliasedSlowBench", "WrittenSlowBench"), ("AliasedLadderBench", "WrittenLadderBench")] {
        let (through, out) = (probe.operating_point(aliased), probe.operating_point(written));
        assert_eq!(through, out, "{aliased} against {written}");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(aliased, "v(o)", Coordinate::OperatingPoint), 0.0, through);
    }
}

#[test]
fn the_ac_response_through_an_alias_is_the_one_written_out() {
    // SPM-48: |v(o)| = 1 / sqrt(1 + (f / fc)^2) with fc = 1 / (2 pi R C): 1 kOhm and 1 uF, and 2 kOhm and 1 uF for the
    // alias of an alias that replaces the resistance
    let probe = AliasModels::probe();
    for (aliased, written, resistance) in [("AliasedBench", "WrittenBench", 1e3_f64), ("AliasedSlowBench", "WrittenSlowBench", 2e3)] {
        let through = probe.ac_magnitudes(aliased, 1e1, 1e4, 5);
        let out = probe.ac_magnitudes(written, 1e1, 1e4, 5);
        assert_eq!(through, out, "{aliased} against {written}");
        let corner = 1.0 / (2.0 * std::f64::consts::PI * resistance * 1e-6);
        for (frequency, magnitude) in through {
            let wanted = 1.0 / (1.0 + (frequency / corner).powi(2)).sqrt();
            ToleranceContract::AC_MAGNITUDE.assert(&Point::new(aliased, "|v(o)|", Coordinate::Frequency(frequency)), wanted, magnitude);
        }
    }
    assert_eq!(probe.ac_magnitudes("AliasedLadderBench", 1e1, 1e4, 5), probe.ac_magnitudes("WrittenLadderBench", 1e1, 1e4, 5));
}

#[test]
fn the_transient_through_an_alias_is_the_one_written_out() {
    // SPM-48: the ramp of 1 us is a delay of 0.5 us of a step, so v(o) = 1 - exp(-(t - 0.5 us) / tau) with tau = R C: 1 ms, and
    // 2 ms where the alias of an alias replaces the resistance; the ladder is the written one, point for point
    let probe = AliasModels::probe();
    for (aliased, written, tau) in [("AliasedBench", "WrittenBench", 1e-3_f64), ("AliasedSlowBench", "WrittenSlowBench", 2e-3)] {
        let (through, out) = (probe.transient(aliased, 4e-3, 20e-6), probe.transient(written, 4e-3, 20e-6));
        for time in [0.5e-3, 1e-3, 2e-3, 3e-3, 4e-3] {
            let (a, b) = (through.at(time).expect("a point"), out.at(time).expect("a point"));
            assert_eq!(a, b, "{aliased} at {time} s");
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(aliased, "v(o)", Coordinate::Time(time)), 1.0 - (-(time - 0.5e-6) / tau).exp(), a);
        }
    }
    let (through, out) = (probe.transient("AliasedLadderBench", 4e-3, 20e-6), probe.transient("WrittenLadderBench", 4e-3, 20e-6));
    for time in [0.5e-3, 1e-3, 2e-3, 4e-3] {
        assert_eq!(through.at(time), out.at(time), "the ladder at {time} s");
    }
}
