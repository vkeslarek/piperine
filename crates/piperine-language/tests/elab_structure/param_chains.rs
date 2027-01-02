//! Scope: a chain of params, each with a default that reads the one before (part III §8.1.16), and a chain of modules that hand a
//! param down, at elaboration: each is as long as the author writes it, its values are those of the source, and the work that finds
//! the params that fix structure (§8.1.2) is in line with its length. The work is counted, never timed.

use piperine_ir::Ir;
use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A design with a chain in it.
struct LongChain;

impl LongChain {
    /// The links of the long chains.
    const LINKS: usize = 2_000;

    /// The design `source` elaborated, with how many steps the search for key params took.
    fn elaborated(source: &str) -> (Ir, usize) {
        let design = SourceElaboration::design(source);
        let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
        (result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?}")), statistics.key_steps)
    }

    /// `Top` with a resistor `r` of `links` params after `p0`, each one more than the one before; the placement writes `given`.
    fn of_params(links: usize, given: &str) -> String {
        let params: String = (1..=links).map(|link| format!("    p{link}: f64 = p{} + 1.0;\n", link - 1)).collect();
        format!("module Top() {{ signal o: Electrical; let r = R {{ {given} }}(o); }}\nmodule R(a: Electrical) {{\n    p0: f64 = 1.0;\n{params}}}\nanalog for R {{ i(a) +> v(a) * p{links}; }}\n")
    }

    /// `of_params` in `usize`, the last param the length of an array of nodes: every param of the chain fixes the body.
    fn of_lengths(links: usize) -> String {
        let params: String = (1..=links).map(|link| format!("    p{link}: usize = p{} + 1;\n", link - 1)).collect();
        format!("module Top() {{ signal o: Electrical; let r = R {{ }}(o); }}\nmodule R(a: Electrical) {{\n    p0: usize = 1;\n{params}    signal q: [Electrical; {{ p{links} }}];\n}}\nanalog for R {{ i(a) +> v(a); i(q[0]) +> v(q[0]); }}\n")
    }

    /// `Top` over a chain of `links` modules, each of which hands its `n` to the one it places; the last has `n` nodes.
    fn of_modules(links: usize) -> String {
        let modules: String = (1..=links).map(|link| format!("module M{}(a: Electrical) {{ n: usize = 1; let c = M{link} {{ n: n }}(a); }}\n", link - 1)).collect();
        format!("module Top() {{ signal o: Electrical; let c = M0 {{ n: 3 }}(o); }}\n{modules}module M{links}(a: Electrical) {{ n: usize = 1; signal q: [Electrical; {{ n }}]; }}\nanalog for M{links} {{ i(a) +> v(a); i(q[0]) +> v(q[0]); }}\n")
    }
}

#[test]
fn each_param_of_a_chain_has_the_value_its_default_gives_over_the_one_before() {
    // `p0` is 1 and `p700`, written by the placement, 5000: the params before it count from the first, the ones after it from the second
    let (ir, _) = LongChain::elaborated(&LongChain::of_params(LongChain::LINKS, "p700: 5000.0"));
    let instance = ir.instance_at("Top.r").expect("the resistor");
    let values: Vec<f64> = instance.params().iter().map(|value| value.to_string().parse().expect("a number")).collect();
    let expected: Vec<f64> = (0..=LongChain::LINKS).map(|link| if link < 700 { 1.0 + link as f64 } else { 4300.0 + link as f64 }).collect();
    assert_eq!(values, expected);
    let names: Vec<&str> = instance.body().params().iter().map(|param| param.name.as_str()).collect();
    assert_eq!(names, (0..=LongChain::LINKS).map(|link| format!("p{link}")).collect::<Vec<_>>());
}

#[test]
fn a_chain_of_params_is_classified_in_steps_in_line_with_its_length() {
    // every param fixes the body: the length reads the last, and the default of each reads the one before (§8.1.2). Each is a key
    // once, and none moves for another
    let (_, steps) = LongChain::elaborated(&LongChain::of_lengths(LongChain::LINKS));
    assert!((LongChain::LINKS..=2 * LongChain::LINKS).contains(&steps), "{steps} steps for {} params", LongChain::LINKS);
}

#[test]
fn a_chain_of_modules_that_hand_a_param_down_is_classified_in_steps_in_line_with_its_length() {
    // `n` of the last module fixes its nodes, so `n` of each module above it is a key: one pass from the last module up finds them
    // all, and one more finds nothing
    let links = 60;
    let (ir, steps) = LongChain::elaborated(&LongChain::of_modules(links));
    let last = format!("Top{}", ".c".repeat(links + 1));
    let nodes = ir.instance_at(&last).expect("the last module").body().nodes().iter().filter(|node| node.name.starts_with("q[")).count();
    assert_eq!(nodes, 3, "the value written at the top reaches the last module");
    assert!((links..=4 * links).contains(&steps), "{steps} steps for {links} modules");
}

#[test]
fn a_condition_that_chooses_an_arm_is_evaluated_once_for_what_it_reads() {
    // each condition reads a local the flow gives it, which reads the params: asked by every reader of the body's keys, it runs the
    // flow down to it once
    let conditions = 40;
    let body: String = (0..conditions).map(|at| format!("    if g > {at}.0 {{ i(a) +> v(a) * g; }}\n")).collect();
    let source = format!("module Top() {{ signal o: Electrical; let r = R {{ }}(o); }}\nmodule R(a: Electrical) {{ strong: bool = true; }}\nanalog for R {{\n    let g = 1.0;\n    if strong {{ g = 2.0; }}\n{body}}}\n");
    let design = SourceElaboration::design(&source);
    let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
    result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
    assert!(statistics.choices_evaluated <= 2 * conditions, "{} evaluations for {conditions} conditions", statistics.choices_evaluated);
    eprintln!("choices_evaluated {}", statistics.choices_evaluated);
}
