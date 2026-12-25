//! Scope: chains of carriers, each defined by the one before (part III §8.2.3), at elaboration: a chain is as long as the author
//! writes it, the search for loops among its definitions is in line with its length, and every loop in a body is named once, by its
//! definitions in the order they are written, at the first of them. The work is counted, never timed.

use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// A design with a chain of carriers in it.
struct CarrierChain;

impl CarrierChain {
    /// The links of the long chains.
    const LINKS: usize = 2_000;

    /// The visits the search for loops of `Top` of `source` made; the design elaborates.
    fn visits(source: &str) -> usize {
        let design = SourceElaboration::design(source);
        let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
        let ir = result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
        assert_eq!(ir.check(), vec![]);
        statistics.loop_steps
    }

    /// The messages the elaboration of `Top` of `source` is refused with, each `E0339`.
    fn loops(source: &str) -> Vec<String> {
        let found = ElaborationRefusals::of(source);
        assert!(found.iter().all(|(code, _)| code == "E0339"), "{found:?}");
        found.into_iter().map(|(_, message)| message).collect()
    }
}

#[test]
fn a_chain_of_carriers_is_searched_for_loops_in_visits_in_line_with_its_length() {
    let links = CarrierChain::LINKS;
    let signals: String = (1..=links).map(|link| format!("signal s{link}: Bit; s{link} = !s{};\n", link - 1)).collect();
    // each link is a definition and the part it reads, each entered once and left once
    let visits = CarrierChain::visits(&format!("module Top() {{ signal s0: Bit = false;\n{signals}}}"));
    assert!((2 * links..=4 * links + 4).contains(&visits), "{visits} visits for {links} signals");
    // the same chain through the elements of one array
    let elements = CarrierChain::visits(&format!("module Top() {{ signal b: [Bit<u8>; {}]; b[0] = 0; for k in 0..{links} {{ b[k + 1] = b[k]; }} }}", links + 1));
    assert!((2 * links..=4 * links + 4).contains(&elements), "{elements} visits for {links} elements");
}

#[test]
fn definitions_that_all_read_a_run_time_element_are_one_loop() {
    // a read at a run-time element may be any element, so each of the definitions reads every other through it: they are one loop
    let count = 300;
    let source = format!("module Top(in at: Bit<u16>) {{ signal b: [Bit<u8>; {count}]; for k in 0..{count} {{ b[k] = b[at]; }} }}");
    let found = CarrierChain::loops(&source);
    let names: Vec<String> = (0..count).map(|element| format!("`b[{element}]`")).collect();
    assert_eq!(found.len(), 1, "one loop: {found:?}");
    assert!(found[0].contains(&format!("definitions of {} in `Top` depend on each other", names.join(", "))), "{}", found[0]);
}

#[test]
fn each_loop_of_a_body_is_named_once_by_its_definitions_in_the_order_written() {
    // the loop of `b[3]` and `b[1]` is written first, by its second element; the definition that reads both loops is on neither
    let found = CarrierChain::loops(
        "module Top() { signal b: [Bit<u8>; 6]; b[3] = b[1]; b[0] = b[2]; b[5] = b[0] + b[1]; b[2] = b[0]; b[1] = b[3]; b[4] = b[4]; }",
    );
    let named: Vec<&str> = found.iter().map(|message| message.split(" of ").nth(1).and_then(|rest| rest.split(" in ").next()).expect("the names")).collect();
    assert_eq!(named, ["`b[3]`, `b[1]`", "`b[0]`, `b[2]`", "`b[4]`"]);
}
