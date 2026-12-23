//! A waveform template run from MSL source: the fixture `tests/operators/waveform_template.msl` places the library's
//! `VoltageSource` with `waveform: pulse { .. }`, and its transient equals, sample for sample, the one pinned from `main`, where
//! the same pulse was the third connection of the source (`VoltageSource {}(a, gnd, Some(pulse { .. }()))`).
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::NodeIdentifier;

/// The accepted times [s] of the transient of `main`'s form, to 5 ns with a step cap of 0.1 ns, as `{:?}` printed them,
/// but for one rule since: a step on whose tick an instant is due lands on the tick itself (§15). The pulse's corner
/// at 1 ns is one, so that time is `1e-9` (it was one rounding short) and the sums after it follow.
const MAIN_TIMES: [f64; 52] = [
    0.0, 1e-10, 2e-10, 3e-10, 4e-10, 5e-10, 6e-10, 7e-10, 7.999999999999999e-10, 8.999999999999999e-10, 1e-9, 1.01e-9, 1.11e-9,
    1.2100000000000002e-9, 1.3100000000000002e-9, 1.4100000000000003e-9, 1.5100000000000004e-9, 1.6100000000000004e-9,
    1.7100000000000005e-9, 1.8100000000000006e-9, 1.9100000000000006e-9, 2.0100000000000007e-9, 2.1100000000000008e-9,
    2.210000000000001e-9, 2.310000000000001e-9, 2.410000000000001e-9, 2.510000000000001e-9, 2.610000000000001e-9,
    2.710000000000001e-9, 2.8100000000000013e-9, 2.9100000000000013e-9, 3.0100000000000014e-9, 3.1100000000000015e-9,
    3.2100000000000015e-9, 3.3100000000000016e-9, 3.4100000000000017e-9, 3.5100000000000017e-9, 3.610000000000002e-9,
    3.710000000000002e-9, 3.8100000000000015e-9, 3.910000000000002e-9, 4.010000000000002e-9, 4.110000000000002e-9,
    4.210000000000002e-9, 4.310000000000002e-9, 4.410000000000002e-9, 4.510000000000002e-9, 4.610000000000002e-9,
    4.710000000000002e-9, 4.810000000000002e-9, 4.910000000000002e-9, 5e-9,
];

/// `v(a)` [V] at each of [`MAIN_TIMES`] on `main`; at the pulse's corner it is the pulse's `v2`, `1.0`, since the time is the
/// corner itself.
const MAIN_VALUES: [f64; 52] = [
    0.0, 0.09999999999999999, 0.19999999999999998, 0.3, 0.39999999999999997, 0.5, 0.6, 0.7, 0.7999999999999998,
    0.8999999999999998, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
    1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
];

/// The bench of `operators/waveform_template.msl`.
struct WaveformTemplateBench;

impl WaveformTemplateBench {
    /// The accepted times and `v(a)` of the transient of `fixture` to 5 ns with a step cap of 0.1 ns.
    fn samples(fixture: &str) -> (Vec<f64>, Vec<f64>) {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators").join(fixture);
        let built = BuiltDesign::of(&ParityProject::new(&path), "WaveformTemplateBench");
        let node = NodeIdentifier::Anonymous(built.ir.node_at("WaveformTemplateBench.a").expect("node a").id().index());
        let (_, result) = built.run_with(5e-9, 0.1e-9);
        let accepted: Vec<_> = result.iter().collect();
        (accepted.iter().map(|point| point.time()).collect(), accepted.iter().map(|point| point.get_node(&node).expect("v(a)")).collect())
    }
}

#[test]
fn sm20_ac3_waveform_pulse_template_equals_main_sample_sample() {
    // SM-20 AC 3: `VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }` takes the same steps and
    // gives the same values, bit for bit, as `VoltageSource {}(a, gnd, Some(pulse { .. }()))` did on `main`
    let (times, values) = WaveformTemplateBench::samples("waveform_template.msl");
    assert_eq!(times, MAIN_TIMES, "the accepted times");
    assert_eq!(values, MAIN_VALUES, "v(a) at each accepted time");
}
