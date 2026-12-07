//! The six worked examples of abi.md §11 on the authoring surface against the present fixtures of the same
//! name: each lowers to a raw shape equal, entry by entry, to the present one's, and answers the same bytes, the
//! same partials and the same commits to the same reads. The diode is the one pair whose shapes differ, and the
//! test of it names where: the authoring surface orders parameters by name, the present fixture by declaration.

use std::sync::OnceLock;

use piperine_abi::caller::{CallerCommit, Handle};
use piperine_abi::device::Access;
use piperine_abi::layout::{HIGH, LOW};
use piperine_abi::raw::{CallModule, status};
use piperine_device_fixtures::authored::{
    AuthoredCapacitor, AuthoredComparator, AuthoredDataFlipFlop, AuthoredDiode, AuthoredDigitalToAnalog, AuthoredResistor,
};
use piperine_device_fixtures::circuit::{Capacitor, Resistor};
use piperine_device_fixtures::digital::DataFlipFlop;
use piperine_device_fixtures::examples::{DigitalToAnalog, LimitingDiode, ShapeParts};
use piperine_device_fixtures::mixed_design::Comparator;
use piperine_device_fixtures::shape_comparison::ShapeComparison;

/// A present device type and its twin on the authoring surface.
struct ExampleTwins {
    present: &'static CallModule,
    authored: &'static CallModule,
}

/// What a reaction committed: (statement, offset, bytes, after).
type Commits = Vec<(u32, u32, Vec<u8>, f64)>;

impl ExampleTwins {
    /// The resistor and its twin.
    fn resistor() -> ExampleTwins {
        ExampleTwins { present: Resistor::module(), authored: AuthoredResistor::device_type() }
    }

    /// The capacitor and its twin.
    fn capacitor() -> ExampleTwins {
        ExampleTwins { present: Capacitor::module(), authored: AuthoredCapacitor::device_type() }
    }

    /// The diode and its twin.
    fn diode() -> ExampleTwins {
        static PRESENT: OnceLock<CallModule> = OnceLock::new();
        ExampleTwins { present: ShapeParts::module_of::<LimitingDiode>(&PRESENT, "Diode"), authored: AuthoredDiode::device_type() }
    }

    /// The flip-flop and its twin.
    fn flip_flop() -> ExampleTwins {
        ExampleTwins { present: DataFlipFlop::module(), authored: AuthoredDataFlipFlop::device_type() }
    }

    /// The comparator and its twin.
    fn comparator() -> ExampleTwins {
        ExampleTwins { present: Comparator::module(), authored: AuthoredComparator::device_type() }
    }

    /// The DAC and its twin.
    fn dac() -> ExampleTwins {
        static PRESENT: OnceLock<CallModule> = OnceLock::new();
        ExampleTwins { present: ShapeParts::module_of::<DigitalToAnalog>(&PRESENT, "Dac"), authored: AuthoredDigitalToAnalog::device_type() }
    }

    /// The first entry in which the shape of the twin differs from the present one's.
    fn shape_difference(&self) -> Option<String> {
        ShapeComparison::first_difference(self.present.prototype(), self.authored.prototype())
    }

    /// Function `function` at `reads`: each write's bytes and the partials, from one device type.
    fn evaluate(module: &'static CallModule, function: u32, reads: &[Vec<u8>]) -> (Vec<Vec<u8>>, Vec<f64>) {
        let handle = Handle::create(module, &[]).expect("the device is created");
        let entry = *handle.shape().functions.get(function as usize).expect("the function exists");
        let lengths = handle.shape().cell_lens(&entry.writes, Access::FunctionWrite).expect("the writes are valid");
        let mut written: Vec<Vec<u8>> = lengths.iter().map(|length| vec![0u8; *length]).collect();
        let mut partials = vec![0.0; entry.partials.len()];
        let input: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let mut output: Vec<&mut [u8]> = written.iter_mut().map(Vec::as_mut_slice).collect();
        handle.eval(function, &input, &mut output, &vec![1; partials.len()], &mut partials).expect("the function evaluates");
        (written, partials)
    }

    /// Reaction `reaction` at `reads`: what it committed.
    fn react(module: &'static CallModule, reaction: u32, reads: &[Vec<u8>]) -> Commits {
        let mut handle = Handle::create(module, &[]).expect("the device is created");
        let mut seen = Vec::new();
        let mut sink = |commit: CallerCommit<'_>| {
            seen.push((commit.statement, commit.offset, commit.bytes.to_vec(), commit.after));
            status::OK
        };
        let input: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        handle.react(reaction, &input, &mut sink).expect("the reaction runs");
        seen
    }

    /// Both twins give the same bytes and partials for function `function` at `reads`.
    fn assert_same_answer(&self, function: u32, reads: &[Vec<u8>]) {
        let name = self.present.name().as_str();
        assert_eq!(ExampleTwins::evaluate(self.authored, function, reads), ExampleTwins::evaluate(self.present, function, reads), "{name} function {function}");
    }

    /// Both twins commit the same for reaction `reaction` at `reads`.
    fn assert_same_commits(&self, reaction: u32, reads: &[Vec<u8>]) {
        let name = self.present.name().as_str();
        assert_eq!(ExampleTwins::react(self.authored, reaction, reads), ExampleTwins::react(self.present, reaction, reads), "{name} reaction {reaction}");
    }

    /// The bytes of reals, one read each.
    fn reals(values: &[f64]) -> Vec<Vec<u8>> {
        values.iter().map(|value| value.to_le_bytes().to_vec()).collect()
    }
}

#[test]
fn the_resistor_lowers_to_the_present_shape_and_answers_the_same_bytes() {
    let pair = ExampleTwins::resistor();
    assert_eq!(pair.shape_difference(), None);
    pair.assert_same_answer(0, &ExampleTwins::reals(&[1.2, -0.3, 1e3]));
}

#[test]
fn the_capacitor_lowers_to_the_present_shape_and_answers_the_same_bytes() {
    let pair = ExampleTwins::capacitor();
    assert_eq!(pair.shape_difference(), None);
    pair.assert_same_answer(0, &ExampleTwins::reals(&[0.7, 0.1, 2e-9]));
}

#[test]
fn the_flip_flop_lowers_to_the_present_shape_and_answers_the_same_bytes() {
    let pair = ExampleTwins::flip_flop();
    assert_eq!(pair.shape_difference(), None);
    for (now, previous, changed) in [(HIGH, LOW, 1u8), (HIGH, LOW, 0), (LOW, HIGH, 1), (HIGH, HIGH, 1)] {
        pair.assert_same_answer(0, &[now.to_vec(), previous.to_vec(), vec![changed]]);
    }
    for data in [HIGH, LOW] {
        pair.assert_same_commits(0, &[data.to_vec()]);
    }
}

#[test]
fn the_comparator_lowers_to_the_present_shape_and_answers_the_same_bytes() {
    let pair = ExampleTwins::comparator();
    assert_eq!(pair.shape_difference(), None);
    pair.assert_same_answer(0, &ExampleTwins::reals(&[0.3, 0.1]));
    pair.assert_same_commits(0, &[]);
    pair.assert_same_commits(1, &[]);
}

#[test]
fn the_dac_lowers_to_the_present_shape_and_answers_the_same_bytes() {
    let pair = ExampleTwins::dac();
    assert_eq!(pair.shape_difference(), None);
    let mut reads = vec![vec![128u8]];
    reads.extend(ExampleTwins::reals(&[0.4, 1e-3, 2.0]));
    pair.assert_same_answer(0, &reads);
}

#[test]
fn the_diode_answers_the_same_bytes_and_differs_from_the_present_shape_in_the_order_of_its_parameters() {
    let pair = ExampleTwins::diode();
    let difference = pair.shape_difference().expect("the parameters are ordered by name, the present diode's by declaration");
    assert!(difference.starts_with("pin 0: expected `is`"), "{difference}");
    assert!(difference.contains("found `cj0`"), "{difference}");
    let junction = |extra: &[f64]| ExampleTwins::reals(extra);
    let limit = [ExampleTwins::reals(&[0.8, 0.0, 1e-14, 1.0, 300.0, 0.6]), vec![vec![1], vec![0]]].concat();
    pair.assert_same_answer(0, &limit);
    pair.assert_same_answer(1, &junction(&[0.65, 1e-14, 1.0, 1e-12, 300.0, 0.0, 0.0]));
    pair.assert_same_answer(2, &junction(&[0.65, 1e-14, 1.0, 300.0]));
    pair.assert_same_answer(3, &junction(&[0.65, 1e-14, 1.0, 300.0, 1e3]));
    pair.assert_same_answer(4, &junction(&[0.65, 1e-14, 1.0, 300.0]));
}
