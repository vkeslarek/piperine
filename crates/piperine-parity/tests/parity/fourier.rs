//! Scope: Fourier parity: `Fourier::of` on the samples ngspice solved agrees with the table ngspice's `fourier` prints of
//! the same run under `AC_MAGNITUDE` and `AC_PHASE`.

use piperine_api::{Fourier, FourierRequest, FourierTable, Table, TableCell};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::golden::Golden;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::spice::harmonics::HarmonicTable;

/// The rows ngspice prints: the DC component and nine harmonics.
const ROWS: usize = 10;

/// A Fourier table of this library held to one ngspice printed.
struct FourierComparison<'a> {
    fixture: &'a str,
    version: &'a str,
}

impl FourierComparison<'_> {
    /// Holds `actual` to `wanted` under `contract`, the quantity named `quantity`.
    fn holds(&self, contract: ToleranceContract, quantity: &str, wanted: f64, actual: f64) {
        contract.assert(&Point::new(self.fixture, quantity, Coordinate::OperatingPoint).with_ngspice(self.version), wanted, actual);
    }

    /// Holds every magnitude of `actual`, the phases where the magnitude clears the floor of phases (both in radians and
    /// compared by their difference around the circle), and the total distortion.
    fn every_row(&self, printed: &HarmonicTable, actual: &FourierTable) {
        assert_eq!((printed.len(), actual.harmonics.len()), (ROWS, ROWS), "{}: the rows of the two tables", self.fixture);
        for (index, harmonic) in actual.harmonics.iter().enumerate() {
            let magnitude = printed.magnitude(index).expect("ngspice's table holds the harmonic");
            self.holds(ToleranceContract::AC_MAGNITUDE, &format!("harmonic {index}"), magnitude, harmonic.magnitude);
            if ToleranceContract::phase_applies(magnitude) {
                let wanted = printed.phase(index).expect("ngspice's table holds the phase").to_radians();
                let difference = harmonic.phase.to_radians() - wanted;
                let turn = 2.0 * std::f64::consts::PI;
                let shortest = difference - turn * (difference / turn).round();
                self.holds(ToleranceContract::AC_PHASE, &format!("phase of harmonic {index}"), wanted, wanted + shortest);
            }
        }
        let distortion = printed.distortion().expect("ngspice printed the distortion");
        self.holds(ToleranceContract::AC_MAGNITUDE, "thd", distortion, actual.thd);
    }
}

/// The samples ngspice exported for `four_grid` as the table of a run: `time` and `out`.
struct SampledRun;

impl SampledRun {
    /// The export `export` of `golden`.
    fn table(golden: &Golden, export: &str) -> Table {
        Table {
            columns: vec!["time".into(), "out".into()],
            rows: golden.real(export).into_iter().map(|(time, value)| vec![TableCell::Real(time), TableCell::Real(value)]).collect(),
        }
    }
}

#[test]
fn four_grid_agrees_with_ngspice_on_ngspice_samples() {
    let NgspiceReference::Golden(golden) = Ngspice::from_environment().run("four_grid") else { return };
    let table = SampledRun::table(&golden, "four_grid_tran");
    let actual = Fourier::of(&table, "out", &FourierRequest::new(1e3)).unwrap_or_else(|failure| panic!("four_grid: {failure}"));
    let printed = HarmonicTable::printed(golden.stdout(), "v(out)").unwrap_or_else(|error| panic!("four_grid: {error}"));
    FourierComparison { fixture: "four_grid", version: golden.version() }.every_row(&printed, &actual);
}
