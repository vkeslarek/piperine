//! The inputs of the sites that read locals of the `analog` block: each is bound once, after the block that computes what
//! it reads, so the printed text grows by a site and by a statement, never by their product.

use piperine_ir::Ir;
use piperine_ir_fixtures::operators::Operators;
use piperine_plan::{BodyPlan, PlanMode};
use piperine_transpile::print::AnalogPrinter;

/// The printed `terms` functions of the body `Op` with `ddt` sites over a chain of `let`s.
struct StatesOverAChain;

impl StatesOverAChain {
    /// The printed `terms` function of the body `Op` of `ir`.
    fn terms(ir: &Ir) -> String {
        assert_eq!(ir.check(), vec![], "a state may read a local a top-level `let` binds");
        let body = ir.bodies().find(|body| body.name() == "Op").expect("a body named Op");
        let plan = BodyPlan::build(body).unwrap_or_else(|error| panic!("Op plans: {error:?}"));
        let k = plan.functions().iter().position(|function| function.mode == PlanMode::Terms).expect("a terms function");
        AnalogPrinter::new(body, &plan).terms(k).unwrap_or_else(|error| panic!("Op: {error}"))
    }

    /// The bytes of the `terms_block` of a chain of `links` with `sites` states.
    fn bytes(links: u32, sites: u32) -> i64 {
        let text = Self::terms(&Operators::states_over_a_chain(links, sites));
        text.split("fn terms(").next().expect("the block comes first").len() as i64
    }
}

#[test]
fn a_state_that_reads_a_local_is_bound_in_the_block() {
    let text = StatesOverAChain::terms(&Operators::states_over_a_chain(3, 2));
    let at = |line: &str| text.find(line).unwrap_or_else(|| panic!("`{line}` is printed in:\n{text}"));
    // the block computes the chain once and each state's local from it; the state itself is bound after the block
    assert_eq!(text.matches("let x2 = ").count(), 1, "the chain is computed once:\n{text}");
    assert!(at("let x2 = ") < at("let d0_state = ") && at("let d1_state = ") < at("let d0_state_ = d0_state;"), "a state follows what it reads:\n{text}");
    assert_eq!(text.matches("let d1_state_ = d1_state;").count(), 1, "one binding a site:\n{text}");
    // the text grows by a statement and by a site, never by their product
    let grown = StatesOverAChain::bytes(40, 8) - StatesOverAChain::bytes(40, 4) - StatesOverAChain::bytes(20, 8) + StatesOverAChain::bytes(20, 4);
    assert_eq!(grown, 0, "the bytes of `terms_block` over (links, sites) have no mixed term");
}
