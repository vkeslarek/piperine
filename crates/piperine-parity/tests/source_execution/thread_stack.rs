//! The stack an analysis of a large transistor needs.

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_solver::prelude::AnalysisContext;

/// A HiSIM2 transistor in conduction, its drain behind 1 kOhm.
struct LargeTransistor;

impl LargeTransistor {
    /// The stack of a thread by default, in bytes: 2 MiB.
    const THREAD_STACK: usize = 2 << 20;

    /// The design.
    const TEXT: &'static str = "use std::spice::hisim::Hisim2;
        use std::spice::passive::Resistor;
        use std::spice::source::VoltageSource;
        module Top() {
            signal supply: Electrical;
            signal d: Electrical;
            signal g: Electrical;
            let v1 = VoltageSource { dc: Some(1.0) }(supply, gnd);
            let v2 = VoltageSource { dc: Some(1.0) }(g, gnd);
            let r1 = Resistor { r: 1000.0 }(supply, d);
            let m1 = Hisim2(d, g, gnd, gnd) { l: 1e-7, w: 1e-5 };
        }";

    /// The voltages of the supply and of the drain at the operating point.
    fn operating_point() -> (f64, f64) {
        let mut bench = Bench::load_sources("large_transistor", vec![("top.msl".to_string(), Self::TEXT.to_string())], &[]);
        let (supply, drain) = (bench.node("supply"), bench.node("d"));
        let solved = bench.circuit().dc(AnalysisContext::default()).and_then(|mut dc| dc.solve()).unwrap_or_else(|error| panic!("{error}"));
        (solved.get_node(&supply).expect("v(supply)"), solved.get_node(&drain).expect("v(d)"))
    }
}

#[test]
fn an_operating_point_of_a_large_transistor_fits_the_stack_of_a_thread() {
    // a thread whose stack overflows ends the process: the stack is stated here, whatever the one of the test threads is
    let run = std::thread::Builder::new().stack_size(LargeTransistor::THREAD_STACK).spawn(LargeTransistor::operating_point).expect("the system starts a thread");
    let (supply, drain) = run.join().expect("the operating point solves");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("a large transistor", "v(supply)", Coordinate::OperatingPoint), 1.0, supply);
    assert!(drain > 0.0 && drain < 0.5, "the transistor conducts: v(d) = {drain:e}");
}
