//! Law modules with a result over an array port of nodes, run from MSL source (Part III §8.1.10, §8.4.5): a law reads
//! `c[k]` as the node its placer connects at `k`, placed by a device's call through `F: Fn([Electrical; V]) -> f64` or in an
//! `analog` block. `tests/templates/array_port_law.msl` holds the benches; every expected value is the closed form of its
//! circuit, never read back from the model, and the AC gain holds the partials of the law against each element.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::probe::OutputProbe;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, ParamValue};

/// The benches of `tests/templates/array_port_law.msl`.
struct ArrayPortLaws;

impl ArrayPortLaws {
    /// The project of the model file.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/templates/array_port_law.msl");
        ParityProject::new(&path)
    }

    /// The node `name` of the bench `top` at its operating point, with each `(instance, param, value)` of `set` given first.
    fn operating_point(top: &str, name: &str, set: &[(&str, &str, f64)]) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|report| panic!("{top}: {report}"));
        for (instance, param, value) in set {
            running.circuit.set(&format!("{top}.{instance}"), param, ParamValue::Real(*value)).unwrap_or_else(|e| panic!("`{param}` of {instance}: {e}"));
        }
        let node = OutputProbe::node(&running.ir, top, name);
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        solved.get_node(&node).expect("the node's voltage")
    }

    /// The root of `v(o)^2 + v(o) = held`, the square-law load of `SquareBench`.
    fn square_root_of(held: f64) -> f64 {
        (-1.0 + (1.0 + 4.0 * held).sqrt()) / 2.0
    }
}

#[test]
fn an_array_port_law_called_by_a_device_gives_the_closed_form() {
    // op and dc: `product` over `[o, o]` sinks 1m * v(o)^2 from `o`, fed from `a` over 1 kOhm, so v(o)^2 + v(o) = v(a): 1 V at 2 V,
    // and at every point of a sweep of the held level
    let at_two = ArrayPortLaws::operating_point("SquareBench", "o", &[]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("square law", "v(o)", Coordinate::Sweep(2.0)), 1.0, at_two);
    for held in [0.0, 0.75, 6.0, 12.0] {
        let actual = ArrayPortLaws::operating_point("SquareBench", "o", &[("held", "volts", held)]);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("square law", "v(o)", Coordinate::Sweep(held)), ArrayPortLaws::square_root_of(held), actual);
    }
    // ac: `product` over `[c, o]` with c = 3 V: (4 - v(o)) / 1k = 1m * 3 * v(o) puts `o` at 1 V; a unit stimulus at `c` gives
    // -vo / 1k = 1m * (v(c) * vo + v(o) * vc) = 1m * (3 vo + vc), so |vo| = 1/4 at every frequency (the partials swapped would give 3/2)
    let at_rest = ArrayPortLaws::operating_point("ProductAcBench", "o", &[]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("product", "v(o)", Coordinate::Sweep(0.0)), 1.0, at_rest);
    let mut running = ArrayPortLaws::project().compile("ProductAcBench").unwrap_or_else(|report| panic!("{report}"));
    let o = OutputProbe::node(&running.ir, "ProductAcBench", "o");
    let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e5, steps: 3, logarithmic: true }).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
    assert_eq!(sweep.iter().count(), 3, "three frequencies");
    for step in sweep.iter() {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("product ac", "|v(o)|", Coordinate::Frequency(step.frequency)), 0.25, step.get_node(&o).expect("v(o)").norm());
    }
    // tran: `charging` over `[a]` on a 1 kV/s ramp drives 1 uF * 1 kV/s = 1 mA into 1 kOhm: v(o) = 1 V at every step after the
    // first (the operating point has no derivative)
    let built = BuiltDesign::of(&ArrayPortLaws::project(), "ChargingBench");
    let charged = OutputProbe::node(&built.ir, "ChargingBench", "o");
    let (_, result) = built.run_with(1e-3, 0.1e-3);
    let points: Vec<_> = result.iter().skip(1).collect();
    assert!(points.len() > 2, "the transient takes steps");
    for point in points {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("charging", "v(o)", Coordinate::Time(point.time())), 1.0, point.get_node(&charged).expect("v(o)"));
    }
}

#[test]
fn an_array_port_law_in_an_analog_block_reads_potentials_and_flows_through_its_elements() {
    // `sensed([vin, mid])` holds `vin` and `mid` at one potential and reads 1 V over 1 kOhm, 1 mA, as 2 V; `product(w)` over
    // w = [1.5 V, 2 V] is 3 mA, read as 3 V; `doubled(w)` passes `w` whole to `product`: 6 V
    for (name, wanted) in [("y", 2.0), ("z", 3.0), ("twice", 6.0)] {
        let actual = ArrayPortLaws::operating_point("AnalogBlockBench", name, &[]);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("analog block", name, Coordinate::Sweep(0.0)), wanted, actual);
    }
}
