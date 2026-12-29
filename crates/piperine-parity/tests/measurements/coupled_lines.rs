//! The slow cases of the coupled lines, run by name: the sine that starts from its operating point, held to the exact
//! line (20 000 steps of a slow model), and the refusal of a loss beyond the stated accuracy (a setup of minutes). Their
//! matrix against ngspice-47 is `every_line_cell_matches_ngspice`.

use std::path::Path;

use piperine_parity::deep_stack::DeepStack;
use piperine_parity::project::ParityProject;
use piperine_parity::spice::exact_rows::SineGolden;

#[test]
fn the_coupled_sine_starts_from_its_operating_point_and_follows_the_exact_line() {
    DeepStack::run(|| {
        // pair_sine: a cosine, so the run starts at a1 = b1 = 0.5 V; the exact line from that state (ngspice jumps, CPL-8)
        SineGolden::hold("coupled", "pair_sine", &["a1", "a2", "b1", "b2"], "pair_sine_tran.tsv", 20e-9);
    });
}

#[test]
fn a_coupled_loss_beyond_the_stated_accuracy_is_refused() {
    DeepStack::run(|| {
        // `cpl_lossy_ac` at 3 m misses by 2.023e-2 V in the reference circuits (measure.py lossy_3m), at the edge of two bands:
        // refused by name, the band either of the two it borders, which one a rounding may move (finding 66)
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/line/analytic/cpl_refused.msl");
        let text = ParityProject::new(&path).operating_point("CplRefused").expect_err("a coupled loss beyond the stated accuracy is refused");
        let bands = ["1e-2 to 2e-2 V", "2e-2 to 5e-2 V"];
        assert!(text.contains("cpl: the fitted line misses the exact line by "), "{text}");
        assert!(bands.iter().any(|band| text.contains(&format!("by {band} in the reference circuit"))), "{text}");
    });
}

