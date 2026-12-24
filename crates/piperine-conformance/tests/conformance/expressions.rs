//! The drawn expressions give the same bits in the front end and in the generated code (P3.10, Appendix C.2.4): each expression of `ExpressionSet` is
//! folded in a `const` and computed in a reaction from signals that hold the same values, and the two nets hold the same bytes. A difference is
//! reported with its smallest part, its operands and its seed. The gate runs the eight designs of the fixed seeds; `CONFORMANCE_EXPRESSIONS=<n>` asks for
//! as many designs as hold `n` expressions.

use std::sync::Mutex;

use piperine_conformance::expressions::ExpressionSet;
use piperine_conformance::suite_designs::SuiteDesigns;
use piperine_parity::buck_fixture::NetChanges;
use piperine_parity::project::ParityProject;

/// A range index on an array literal, the one form the drawn set writes over a named array instead: a design that does not elaborate compares nothing.
const RANGE_OF_A_LITERAL: &str = "module Osc(out clk: Bit = false) { f: f64 = 200M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Bench() {
    signal clk: Bit;
    let osc = Osc(clk) { f: 200M };
    signal x: Bit<u8> = 1;
    signal y: Bit<u8> = 2;
    signal taken: Bit<[u8; 2]> = [0, 0];
}
digital for Bench { on clk.rise() { taken <- [x, y, x][1..3]; } }
";

/// Runs drawn expressions and compares the two values of each.
struct ExpressionRun;

impl ExpressionRun {
    /// How many designs are built at once.
    const AT_ONCE: usize = 3;

    /// How many differences of one design are reduced: each costs a design of its own.
    const REDUCED: usize = 3;

    /// Of each expression of the set, how its two values differ; `None` for one whose values are the same bytes.
    fn differences(set: &ExpressionSet) -> Vec<Option<String>> {
        let directory = tempfile::tempdir().expect("a directory for the model");
        let path = directory.path().join("expressions.msl");
        std::fs::write(&path, set.model()).expect("the model is written");
        let seen = SuiteDesigns::drawn(&ParityProject::new(&path), "Bench").run(4e-9, 1e-9);
        let difference = |case: usize| {
            let (folded, computed) = ExpressionSet::nets(case);
            ExpressionRun::difference(&NetChanges::first_edge_value(&seen, &folded), &NetChanges::first_edge_value(&seen, &computed))
        };
        (0..set.len()).map(difference).collect()
    }

    /// How the bytes of the two nets differ. Each holds an `Option`, whose bytes are all zero for the `None` it starts at (§2 rule 11).
    fn difference(folded: &[u8], computed: &[u8]) -> Option<String> {
        let never = |bytes: &[u8]| bytes.iter().all(|byte| *byte == 0);
        if never(folded) || never(computed) {
            return Some("a value was never committed".to_string());
        }
        let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        (folded != computed).then(|| format!("elaboration gives {}, the run {}", hex(folded), hex(computed)))
    }

    /// The reports of the expressions of the set that differ.
    fn reports(set: &ExpressionSet) -> Vec<String> {
        let differing: Vec<(usize, String)> = ExpressionRun::differences(set).into_iter().enumerate().filter_map(|(case, difference)| Some((case, difference?))).collect();
        let reduced = differing.iter().take(ExpressionRun::REDUCED).map(|(case, _)| set.smallest_difference(*case, ExpressionRun::differences));
        let counted = differing.len().checked_sub(ExpressionRun::REDUCED).filter(|more| *more > 0).map(|more| format!("and {more} more of the same design"));
        reduced.chain(counted).collect()
    }
}

#[test]
fn elaboration_equals_the_run() {
    let sets = ExpressionSet::sets(std::env::var(ExpressionSet::ASKED).ok().as_deref()).unwrap_or_else(|fault| panic!("{fault}"));
    let waiting = Mutex::new(sets.iter());
    let next = || waiting.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).next();
    let work = || std::iter::from_fn(next).flat_map(ExpressionRun::reports).collect::<Vec<_>>();
    let reports: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..ExpressionRun::AT_ONCE).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    });
    assert!(reports.is_empty(), "{} differences:\n{}", reports.len(), reports.join("\n"));
}

#[test]
fn a_range_index_on_an_array_literal_gives_its_elements() {
    let directory = tempfile::tempdir().expect("a directory for the model");
    let path = directory.path().join("range_of_a_literal.msl");
    std::fs::write(&path, RANGE_OF_A_LITERAL).expect("the model is written");
    let seen = SuiteDesigns::shared().built(&ParityProject::new(&path), "Bench").run(4e-9, 1e-9);
    assert_eq!(NetChanges::first_edge_value(&seen, "Bench.taken"), [2, 1]);
}

#[test]
fn two_values_that_differ_in_one_bit_are_a_difference() {
    assert_eq!(ExpressionRun::difference(&[1, 0x7f], &[1, 0x7f]), None);
    assert_eq!(ExpressionRun::difference(&[1, 0x7f], &[1, 0x7e]).as_deref(), Some("elaboration gives 017f, the run 017e"));
    assert_eq!(ExpressionRun::difference(&[0, 0], &[0, 0]).as_deref(), Some("a value was never committed"));
}
