//! The counts of one Newton iteration and of a short run of the three decks that hold what the analog solve costs
//! (`cargo test -p piperine-parity --test measurements iteration_bench -- --nocapture`): the unknowns, those the solver defines by
//! their own equation, the order of the matrix it factors, the matrix positions, the stamps of one assembly, and the iterations and steps of a transient cut
//! short. Each deck prints one `GATE` line. It holds no bound: the lines are read and compared between two builds.

use std::path::PathBuf;

use piperine_parity::spice::deck::{AnalysisCard, Deck};
use piperine_parity::spice::shared_twin::SharedTwin;
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};

/// One twin of the SPICE matrices and how far its transient goes.
struct IterationCase {
    /// The matrix, `family/matrix` under `tests/spice`.
    matrix: &'static str,
    /// The case of the matrix.
    case: &'static str,
    /// Where the transient stops, in seconds: a part of the deck's own, so that a run takes seconds.
    stop: f64,
}

impl IterationCase {
    /// The three decks.
    const ALL: [IterationCase; 3] = [
        IterationCase { matrix: "mosfet/mos2", case: "inverter", stop: 8e-9 },
        IterationCase { matrix: "bipolar/vbic", case: "deck_diffamp_tran", stop: 2e-8 },
        IterationCase { matrix: "line/coupled", case: "pair_crosstalk", stop: 2e-10 },
    ];

    /// The directory of the matrix.
    fn directory(&self) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(self.matrix)
    }

    /// Runs the transient of the twin, as its deck states it, up to `stop`, and prints the counts.
    fn measure(&self) {
        let directory = self.directory();
        let deck = Deck::read(&directory.join(format!("{}.cir", self.case))).expect("the deck reads");
        let mut bench = SharedTwin::read(&directory, self.case).expect("the twin reads").load(self.case, &[]);
        let mut context = AnalysisContext::default();
        deck.tolerances().expect("the deck's options").apply(&mut context.tolerances);
        let largest = deck.card().largest_step().expect("the card's step");
        let print_step = AnalysisCard::number(deck.card().argument(0).expect("a print step")).expect("a number");
        let cap = largest.map_or(print_step / 10.0, |stated| stated.min(print_step / 10.0));
        let mut options = TransientAnalysisOptions::new(self.stop, cap);
        options.max_time_step = cap;
        let result = bench.circuit().transient(options, context).expect("a transient").solve().expect("the transient ends");
        let stats = result.stats;
        // after the run, so that the device's globals hold what a run gives them
        let counts = bench.circuit().linear_system_counts().expect("the assembly stamps");
        println!(
            "GATE iteration {} unknowns={} defined={} solved={} positions={} stamps={} newton={} accepted={} rejected={}",
            self.case, counts.unknowns, counts.defined, counts.solved, counts.positions, counts.stamps, stats.newton_iterations, stats.steps_accepted, stats.steps_rejected,
        );
    }
}

#[test]
fn every_deck_prints_its_counts() {
    IterationCase::ALL.iter().for_each(IterationCase::measure);
}
