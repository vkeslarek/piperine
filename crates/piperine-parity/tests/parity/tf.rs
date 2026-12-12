//! Scope: transfer-function parity: the gain, the output resistance and the
//! input resistance of the twin `tf_divider` (`.tf v(out) v1`) agree with the values ngspice
//! prints under `TF_RATIO`, the input named by its design path; and of the twin `tf_current`, whose input is a current source
//! (`.tf v(y) i1`: the unit excitation is a current at the source's two nodes).

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_solver::prelude::{AnalogVariable, AnalysisContext, TransferFunctionAnalysisOptions, TransferInput};

/// A transfer-function twin compared with the reference.
struct TfComparison;

impl TfComparison {
    fn compare(reference: &NgspiceReference) {
        let mut bench = Bench::load("tf_divider");
        let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(bench.node("vout")), output_ref: None, input: TransferInput::Voltage(bench.source("v1")) };
        let result = bench
            .circuit()
            .transfer_function(options, AnalysisContext::default())
            .and_then(|mut solver| solver.solve())
            .unwrap_or_else(|error| panic!("tf_divider: the transfer does not solve: {error}"));
        let NgspiceReference::Golden(golden) = reference else { return };
        let rows = [
            ("transfer_function", "gain", result.gain),
            ("output_impedance_at_v(out)", "output_resistance", result.output_resistance),
            ("v1#input_impedance", "input_resistance", result.input_resistance),
        ];
        for (printed, quantity, actual) in rows {
            let wanted = golden.printed(printed);
            eprintln!("tf_divider {quantity}: ngspice {wanted:e}, piperine {actual:e}, deviation {:e}", (wanted - actual).abs());
            let at = Point::new("tf_divider", quantity, Coordinate::OperatingPoint).with_ngspice(golden.version());
            ToleranceContract::TF_RATIO.assert(&at, wanted, actual);
        }
    }
}

#[test]
fn tf_divider() {
    let reference = Ngspice::from_environment().run("tf_divider");
    TfComparison::compare(&reference);
}

#[test]
fn tf_divider_through_a_session() {
    // HII-04 AC 2: the run keys `input = "v1"` and `output = "vout"`, the three rows of the table
    // against what ngspice prints
    let reference = Ngspice::from_environment().run("tf_divider");
    let NgspiceReference::Golden(golden) = &reference else { return };
    let table = HostRun::new("tf_divider", "tf")
        .keys(|keys| {
            keys.input = Some("v1".into());
            keys.output = Some("vout".into());
        })
        .table();
    for (printed, quantity) in [("transfer_function", "gain"), ("output_impedance_at_v(out)", "output_impedance"), ("v1#input_impedance", "input_impedance")] {
        let actual = HostRun::real(&HostRun::row(&table, quantity)[1]);
        let label = format!("{quantity} through a session");
        let at = Point::new("tf_divider", &label, Coordinate::OperatingPoint).with_ngspice(golden.version());
        ToleranceContract::TF_RATIO.assert(&at, golden.printed(printed), actual);
    }
}

/// The rows ngspice prints for a transfer, by the quantity the table of a session names.
struct TransferRows;

impl TransferRows {
    /// The ngspice names of gain, output and input impedance of the twin `tf_current`.
    const CURRENT: [(&'static str, &'static str); 3] = [("transfer_function", "gain"), ("output_impedance_at_v(y)", "output_resistance"), ("i1#input_impedance", "input_resistance")];
}

#[test]
fn tf_current() {
    // the input is the current source `i1` (`I1 0 y`: ground to `y`), named by its two nodes: 750 ohm for the three rows
    let reference = Ngspice::from_environment().run("tf_current");
    let NgspiceReference::Golden(golden) = &reference else { return };
    let mut bench = Bench::load("tf_current");
    let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(bench.node("y")), output_ref: None, input: TransferInput::Current { plus: piperine_solver::prelude::NodeIdentifier::Gnd, minus: bench.node("y") } };
    let result = bench.circuit().transfer_function(options, AnalysisContext::default()).and_then(|mut solver| solver.solve()).unwrap_or_else(|error| panic!("tf_current: the transfer does not solve: {error}"));
    for ((printed, quantity), actual) in TransferRows::CURRENT.into_iter().zip([result.gain, result.output_resistance, result.input_resistance]) {
        let at = Point::new("tf_current", quantity, Coordinate::OperatingPoint).with_ngspice(golden.version());
        ToleranceContract::TF_RATIO.assert(&at, golden.printed(printed), actual);
    }
}

#[test]
fn tf_current_through_a_session() {
    // the run keys `input = "i1"` (a flow contribution, no unknown of its own) and `output = "y"`: the three rows of the table
    let reference = Ngspice::from_environment().run("tf_current");
    let NgspiceReference::Golden(golden) = &reference else { return };
    let table = HostRun::new("tf_current", "tf")
        .keys(|keys| {
            keys.input = Some("i1".into());
            keys.output = Some("y".into());
        })
        .table();
    for (printed, quantity) in [("transfer_function", "gain"), ("output_impedance_at_v(y)", "output_impedance"), ("i1#input_impedance", "input_impedance")] {
        let actual = HostRun::real(&HostRun::row(&table, quantity)[1]);
        let label = format!("{quantity} through a session");
        let at = Point::new("tf_current", &label, Coordinate::OperatingPoint).with_ngspice(golden.version());
        ToleranceContract::TF_RATIO.assert(&at, golden.printed(printed), actual);
    }
}
