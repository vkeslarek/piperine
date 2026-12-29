//! The coupled lines' sine, which starts from its operating point, held to the exact line: 20 000 steps of a slow model,
//! so it is run by name. Their matrix against ngspice-47 is `every_line_cell_matches_ngspice`.

use piperine_parity::deep_stack::DeepStack;
use piperine_parity::spice::exact_rows::SineGolden;

#[test]
fn the_coupled_sine_starts_from_its_operating_point_and_follows_the_exact_line() {
    DeepStack::run(|| {
        // pair_sine: a cosine, so the run starts at a1 = b1 = 0.5 V; the exact line from that state (ngspice jumps, CPL-8)
        SineGolden::hold("coupled", "pair_sine", &["a1", "a2", "b1", "b2"], "pair_sine_tran.tsv", 20e-9);
    });
}
