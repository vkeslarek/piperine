//! The body `let`s over params alone: `terms` computes them once in `f64` and hands them to `terms_block`, so the
//! generic function holds none of their arithmetic and does not grow with their number.

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, PlanMode};
use piperine_transpile::print::AnalogPrinter;

/// A module of a chain of body `let`s over its params, each read twice by the next, the last read by its `analog`
/// block; and the printed `terms_block` of its body.
struct ParamChain;

impl ParamChain {
    /// The source of a chain of `links` `let`s, in the module `Chain<links>`.
    fn source(links: usize) -> String {
        let mut lets = vec!["let c0 = g * 0.5 + r.sqrt();".to_string()];
        lets.extend((1..links).map(|link| format!("let c{link} = c{previous} * 0.5 + c{previous}.exp() * 1.0e-3;", previous = link - 1)));
        let last = links - 1;
        format!(
            "module Chain{links}(a: Electrical) {{ g: f64 = 1.0; r: f64 = 4.0; {} }}\nanalog for Chain{links} {{ i(a, gnd) +> v(a) * c{last} * 1.0e-3 + c{last} * 1.0e-6; }}",
            lets.join(" ")
        )
    }

    /// The two chains of `short` and `long` links, placed by one top.
    fn design(short: usize, long: usize) -> Ir {
        let text = format!("{}\n{}\nmodule Top() {{ signal a: Electrical; let short = Chain{short}(a); let long = Chain{long}(a); }}", Self::source(short), Self::source(long));
        SourceElaboration::ir(&text, "Top")
    }

    /// The lines of the generic `terms_block` of body `name`.
    fn block_lines(ir: &Ir, name: &str) -> usize {
        let body = ir.bodies().find(|body| body.name() == name).unwrap_or_else(|| panic!("a body named {name}"));
        let plan = BodyPlan::build(body).unwrap_or_else(|error| panic!("{name} plans: {error:?}"));
        let k = plan.functions().iter().position(|function| function.mode == PlanMode::Terms).expect("a terms function");
        let text = AnalogPrinter::new(body, &plan).terms(k).unwrap_or_else(|error| panic!("{name}: {error}"));
        let block = text.split("fn terms(").next().expect("the block comes first");
        assert!(block.contains("fn terms_block<R: RuntimeReal>"), "{name}: the block is printed first:\n{text}");
        assert!(text.contains(&format!("let c{} = ", name.trim_start_matches("Chain").parse::<usize>().expect("a link count") - 1)), "{name}: `terms` computes the chain:\n{text}");
        block.lines().count()
    }
}

#[test]
fn a_param_only_chain_adds_no_line_to_the_generic_function() {
    // FS-26: a chain of 10 links and one of 100 over params alone print the same number of lines of `terms_block`:
    // `terms` computes the chain in `f64` and the block reads its last link as a param
    let ir = ParamChain::design(10, 100);
    let (short, long) = (ParamChain::block_lines(&ir, "Chain10"), ParamChain::block_lines(&ir, "Chain100"));
    assert_eq!(short, long, "the generic block of a chain of 100 has the lines of a chain of 10");
}
