//! The exact answers of the lines that are held in time: the tables of `tests/spice/line/analytic`, and a sine twin held
//! to one of them. Shared by the gate's line tests and the measurements.

use std::path::Path;

use crate::contract::{Coordinate, Point, ToleranceContract};
use crate::spice::twin_trace::TwinTrace;

/// A table of `tests/spice/line/analytic`: time, node, voltage.
pub struct ExactRows;

impl ExactRows {
    /// The rows of `analytic/<file>`.
    pub fn read(file: &str) -> Vec<(f64, String, f64)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic").join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        text.lines().filter(|line| !line.starts_with('#')).map(Self::row).collect()
    }

    /// One row of a table.
    fn row(line: &str) -> (f64, String, f64) {
        let fields: Vec<&str> = line.split('\t').collect();
        let number = |index: usize| fields[index].parse::<f64>().unwrap_or_else(|error| panic!("{line}: {error}"));
        (number(0), fields[1].to_string(), number(2))
    }
}

/// The exact end voltages of a sine twin that starts from a nonzero operating point (fix round 4, finding 61): ngspice's
/// `txl` and `cpl` do not start from it (two recorded deviations), so the twin is held to the line itself, by Fourier
/// synthesis (`.specs/features/spice-models/tools/cpl/sine.py`), at every 0.1 ns of its run.
pub struct SineGolden;

impl SineGolden {
    /// The step cap of the run, seconds: a thousandth of the 0.1 ns rows, so the integrator's error is not the line's.
    const STEP: f64 = 1e-12;

    /// Holds the twin `<directory>/<case>` on `nodes` to the rows of `file` under `TRAN_VOLTAGE`, a run to `stop`.
    pub fn hold(directory: &str, case: &str, nodes: &[&str], file: &str, stop: f64) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line").join(directory).join(format!("{case}.msl"));
        let nodes: Vec<String> = nodes.iter().map(|node| node.to_string()).collect();
        let waveforms = TwinTrace::load(case, &path).waveforms(&nodes, stop, Self::STEP);
        let golden = ExactRows::read(file);
        assert_eq!(golden.len(), nodes.len() * (stop / 1e-10).round() as usize, "a row per node every 0.1 ns");
        for (time, node, voltage) in golden {
            let index = nodes.iter().position(|name| *name == node).expect("a node of the twin");
            let quantity = format!("v({node})");
            let point = Point::new(case, &quantity, Coordinate::Time(time));
            ToleranceContract::TRAN_VOLTAGE.assert(&point, voltage, waveforms[index].at(time).expect("inside the run"));
        }
    }
}
