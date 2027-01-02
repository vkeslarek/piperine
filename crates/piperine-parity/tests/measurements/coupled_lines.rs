//! The slow cases of the coupled lines, run by name: the sine that starts from its operating point, held to the exact
//! line (20 000 steps of a slow model); a symmetric lossy pair against the single lines of its even and odd modes; and a
//! lossless mode under an `R` in block form (a setup of its own). Their matrix against ngspice-47 is
//! `every_line_cell_matches_ngspice`.

use std::path::Path;

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::deep_stack::DeepStack;
use piperine_parity::project::ParityProject;
use piperine_parity::spice::exact_rows::SineGolden;
use piperine_parity::spice::twin_trace::TwinTrace;

#[test]
fn the_coupled_sine_starts_from_its_operating_point_and_follows_the_exact_line() {
    DeepStack::run(|| {
        // pair_sine: a cosine, so the run starts at a1 = b1 = 0.5 V; the exact line from that state (ngspice jumps, CPL-8)
        SineGolden::hold("coupled", "pair_sine", &["a1", "a2", "b1", "b2"], "pair_sine_tran.tsv", 20e-9);
    });
}

#[test]
fn a_symmetric_lossy_pair_equals_its_even_and_odd_lines() {
    DeepStack::run(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic/cpl_pair_even_odd.msl");
        let nodes: Vec<String> = ["ae1", "ae2", "be1", "be2", "ao1", "ao2", "bo1", "bo2", "ae", "be", "ao", "bo"].iter().map(|node| node.to_string()).collect();
        // the run ends once the far ends have settled (10 ns): the fall of the pulse and what follows it are not compared
        let traces = TwinTrace::load("cpl_pair_even_odd", path).waveforms(&nodes, 10.05e-9, 0.05e-9);
        let trace = |node: &str| &traces[nodes.iter().position(|name| name == node).expect("a node of the twin")];
        // line 1 and line 2 of each pair against the single line of its mode: the even mode drives both lines alike, the odd mode oppositely
        let pairs = [("ae1", "ae", 1.0), ("ae2", "ae", 1.0), ("be1", "be", 1.0), ("be2", "be", 1.0), ("ao1", "ao", 1.0), ("ao2", "ao", -1.0), ("bo1", "bo", 1.0), ("bo2", "bo", -1.0)];
        for index in 1..=200 {
            let time = index as f64 * 0.05e-9;
            for (coupled, single, sign) in pairs {
                let quantity = format!("v({coupled})");
                let point = Point::new("cpl_pair_even_odd", &quantity, Coordinate::Time(time));
                ToleranceContract::TRAN_VOLTAGE.assert(&point, sign * trace(single).at(time).expect("inside"), trace(coupled).at(time).expect("inside"));
            }
        }
        // the loss is held, not only the skeleton: a lossless pair settles at half the source, these at 0.482 (even) and 0.496
        // (odd), outside TRAN_VOLTAGE of it; dropping r12 alone moves them by 9 bounds, g12 alone by 4.6, both by 13.5
        let lossless = 0.5;
        for single in ["be", "bo"] {
            let settled = trace(single).at(10e-9).expect("inside");
            assert!(!ToleranceContract::TRAN_VOLTAGE.holds(lossless, settled), "the far end of the {single} line settles at {settled}, the value of a lossless line");
        }
    });
}

/// A singular `R` in block form under three coupled lines.
struct LosslessModeBlock;

impl LosslessModeBlock {
    /// Three lines of which the first two share a loss and the third has its own.
    const DESIGN: &'static str = "use std::spice::line::CoupledTransmissionLines;
use std::spice::passive::Resistor;
module Top() {
    signal a1: Electrical; signal a2: Electrical; signal a3: Electrical;
    signal b1: Electrical; signal b2: Electrical; signal b3: Electrical;
    let ra1 = Resistor { r: 50.0 }(a1, gnd); let ra2 = Resistor { r: 50.0 }(a2, gnd); let ra3 = Resistor { r: 50.0 }(a3, gnd);
    let rb1 = Resistor { r: 50.0 }(b1, gnd); let rb2 = Resistor { r: 50.0 }(b2, gnd); let rb3 = Resistor { r: 50.0 }(b3, gnd);
    let p1 = CoupledTransmissionLines::<3> {
        r: [[5.0, 5.0, 0.0], [5.0, 5.0, 0.0], [0.0, 0.0, 8.0]],
        l: [[3e-7, 6e-8, 3e-8], [6e-8, 3e-7, 3e-8], [3e-8, 3e-8, 2.8e-7]],
        g: [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
        c: [[1e-10, -1e-11, -5e-12], [-1e-11, 1e-10, -5e-12], [-5e-12, -5e-12, 1.1e-10]],
        length: 0.3,
    }([a1, a2, a3], [b1, b2, b3]);
}
";
}

#[test]
fn a_lossless_mode_apart_from_the_third_coupled_line_runs() {
    DeepStack::run(|| {
        // finding 72 with `R` in block form: the third line apart from the first two, whose odd mode carries no series loss
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let path = scratch.path().join("block.msl");
        std::fs::write(&path, LosslessModeBlock::DESIGN).expect("the design is written");
        ParityProject::new(&path).operating_point("Top").unwrap_or_else(|refusal| panic!("{refusal}"));
    });
}
