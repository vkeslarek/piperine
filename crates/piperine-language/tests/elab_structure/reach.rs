//! Scope: what a parent's read of `inst.analog.name` costs (§8.2.8, part IV §11 rule 6): one def-use table for each `analog`
//! block read and slices whose work is the statements they keep; and what the search for explicit nodes costs (part II §6 rule 19).
//! Both are counted by `RunStatistics`.

use piperine_language::elaboration::{Elaborator, RunStatistics, StructuralOverrides};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A top that reads `analog` `let`s of one child whose block binds a chain of `let`s.
struct ReachedChain;

impl ReachedChain {
    /// The source: `Chain` binds `x0`, and `x_i` over `x_{i-1}`, `length` `let`s in all; `Top` sums the `let`s `read` names.
    fn source(length: usize, read: &[usize]) -> String {
        let lets: String = (1..length).map(|i| format!("let x{i} = x{} * 1.1 + 1.0; ", i - 1)).collect();
        let sum: Vec<String> = read.iter().map(|i| format!("c.analog.x{i}")).collect();
        format!(
            "module Chain(a: Electrical) {{}}\nanalog for Chain {{ let x0 = v(a) * 0.1; {lets}i(a, gnd) +> v(a); }}\n\
             module Top() {{ signal a: Electrical; signal o: Electrical; let c = Chain(a); }}\n\
             analog for Top {{ potential(a) +> 1.0; potential(o) +> {}; }}\n",
            sum.join(" + ")
        )
    }

    /// What elaborating `source` cost.
    fn cost(source: &str) -> RunStatistics {
        let design = SourceElaboration::design(source);
        let (result, statistics) = Elaborator::new(&design).run_with_statistics("Top", &StructuralOverrides::none());
        assert!(result.is_ok(), "{:?}", result.err());
        statistics
    }
}

#[test]
fn a_parent_reading_m_analog_lets_builds_one_table() {
    // the slices of the reads of `x0 .. x_{m-1}` keep `k + 1` statements for `x_k`, each made once, and the one slice of all of
    // them that is lowered keeps `m`: `m (m + 1) / 2 + m`, whatever the block holds beyond them
    for (read, steps) in [(8, 44), (64, 2144)] {
        let cost = ReachedChain::cost(&ReachedChain::source(400, &(0..read).collect::<Vec<_>>()));
        assert_eq!((cost.passes, cost.dependency_tables, cost.slice_steps), (1, 1, steps), "{read} reads");
    }
    for length in [100, 200] {
        let cost = ReachedChain::cost(&ReachedChain::source(length, &(0..8).collect::<Vec<_>>()));
        assert_eq!((cost.dependency_tables, cost.slice_steps), (1, 44), "a chain of {length}");
    }
}

#[test]
fn a_slice_costs_the_statements_it_keeps() {
    // the read of the last `let` keeps the whole chain: once for the `let` alone, once for what is lowered
    for length in [100, 200, 400] {
        let cost = ReachedChain::cost(&ReachedChain::source(length, &[length - 1]));
        assert_eq!((cost.dependency_tables, cost.slice_steps), (1, 2 * length), "a chain of {length}");
    }
}

/// A module whose charge is given the end of a chain of `let`s of its `analog` block.
struct ChargedChain;

impl ChargedChain {
    /// How many expressions the search for explicit nodes reads where the chain has `length` `let`s, each over the one before it, inside
    /// an `if` where `nested`.
    fn steps(length: usize, nested: bool) -> usize {
        let link = |i: usize| if nested { format!("if v(a) > {i}.0 {{ x = x * 1.1 + 1.0; }} ") } else { "let x = x * 1.1 + 1.0; ".to_string() };
        let chain: String = (1..length).map(link).collect();
        let source = format!(
            "module Top() {{ signal a: Electrical; signal o: Electrical; signal q: Charge; }}\n\
             analog for Top {{ potential(a) +> 1.0; let x = v(a) * 0.1; {chain}charge(q) +> 1e-12 * x; i(o, gnd) +> v(o) + ddt(q); }}\n"
        );
        ReachedChain::cost(&source).explicit_steps
    }
}

#[test]
fn the_search_for_an_explicit_node_reads_each_expression_once() {
    // each link more adds what it writes and nothing of the links before it, so the cost is a line in the length
    for nested in [false, true] {
        let [short, middle, long] = [100, 200, 300].map(|length| ChargedChain::steps(length, nested));
        assert!(short > 100, "the search goes through the chain: {short}");
        assert_eq!(long - middle, middle - short, "nested: {nested}");
    }
}

#[test]
fn a_let_bound_twice_is_read_as_its_last_binding_over_the_first() {
    // two `let`s named `y`: `analog.y` is the second (§21 rule 5), and its slice keeps the first, which it reads, though not the
    // `let` of the same name no statement of the slice reads
    let source = "module Chain(a: Electrical) {}\n\
                  analog for Chain { let y = 3.0; let y = y + 2.0; let z = v(a); i(a, gnd) +> z; }\n\
                  module Top() { signal a: Electrical; signal o: Electrical; let c = Chain(a); }\n\
                  analog for Top { potential(a) +> 1.0; potential(o) +> c.analog.y; }\n";
    let cost = ReachedChain::cost(source);
    assert_eq!((cost.dependency_tables, cost.slice_steps), (1, 4));
    let printed = SourceElaboration::ir(source, "Top").print_structural();
    assert!(printed.contains("3.0") && printed.contains("2.0"), "{printed}");
}

#[test]
fn a_child_of_the_same_module_leaves_out_the_node_its_keys_do_not_make() {
    // `Load` places itself once with `evaluation` set and reads that placement's `vbs`: the block of the placed one names
    // `held`, a node its keys do not generate, in arms it does not have, so nothing is asked of it (§8.2.8, §21)
    let source = "module Load(d: Electrical, s: Electrical, b: Electrical) {\n\
                      evaluation: bool = false;\n\
                      if !evaluation { signal held: Electrical; let load = Load { evaluation: true }(d, s, held); }\n\
                  }\n\
                  analog for Load {\n\
                      if !evaluation { v(held, s) +> 0.5; i(d, s) +> 0.001 * v(d, s); i(b, s) +> 0.001 * v(b, s); }\n\
                      let vbs = v(b, s);\n\
                      if !evaluation { vbs = load.analog.vbs; }\n\
                      if !evaluation { i(d, s) +> 0.001 * vbs; }\n\
                  }\n\
                  module Top() { signal a: Electrical; signal b: Electrical; let m = Load(a, gnd, b); }\n\
                  analog for Top { potential(a) +> 1.0; }\n";
    let printed = SourceElaboration::ir(source, "Top").print_structural();
    assert!(printed.contains("held"), "{printed}");
}
