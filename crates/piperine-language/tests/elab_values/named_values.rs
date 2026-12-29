//! Scope: the module-body `let`s an `analog` block reads (§8.2, Appendix C.1.1): each is bound once per root, so
//! a chain of them elaborates in a number of expressions linear in its length; a pattern takes each of its names out of one value;
//! each is listed as an operating-point variable of the body.

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::observable_lines::ObservableLines;

/// The designs of the tests: a chain of body `let`s each read twice by the next, and a module of `let`s each read once
/// beside its twin that writes the expressions where the reads are.
struct NamedValueSources;

impl NamedValueSources {
    /// The expressions a link of the chain may cost: the chain is linear when the design stays under this times its
    /// length.
    const EXPRESSIONS_PER_LINK: usize = 16;

    /// A module of `links` body `let`s, each reading the one before it twice, the last read twice by the `analog` block.
    fn chain(links: usize) -> String {
        let mut lets = vec!["let c0 = g * 0.5;".to_string()];
        lets.extend((1..links).map(|link| format!("let c{link} = c{previous} + c{previous} * 0.5;", previous = link - 1)));
        let last = links - 1;
        format!(
            "module Chain(a: Electrical) {{ g: f64 = 1.0; {} }}\nanalog for Chain {{ i(a, gnd) +> v(a) * c{last} * 1.0e-3 + c{last} * 1.0e-6; }}\nmodule Top() {{ signal a: Electrical; let chain = Chain(a); }}",
            lets.join(" ")
        )
    }

    /// The expressions of the `let`s each read once: one over params, one over a probe and one under a condition.
    const READ_ONCE: [(&'static str, &'static str); 3] = [("k", "g * 2.0 + r / 1000.0"), ("p", "v(a) * g"), ("q", "r * 3.0")];

    /// A module whose `analog` block reads each `let` of [`NamedValueSources::READ_ONCE`] once, or, for the twin, the
    /// same block with each read written as the `let`'s expression.
    fn read_once(twin: bool) -> String {
        let read = |name: &str| match NamedValueSources::READ_ONCE.iter().find(|(own, _)| *own == name) {
            Some((_, value)) if twin => format!("({value})"),
            _ => name.to_string(),
        };
        let lets: Vec<String> = if twin { Vec::new() } else { NamedValueSources::READ_ONCE.iter().map(|(name, value)| format!("let {name} = {value};")).collect() };
        format!(
            "module Once(a: Electrical) {{ g: f64 = 2.0; r: f64 = 1000.0; {} }}\nanalog for Once {{ i(a, gnd) +> v(a) / ({} * r) + {} * 1.0e-6; if v(a) > 0.5 {{ i(a, gnd) +> v(a) * {} * 1.0e-9; }} }}\nmodule Top() {{ signal a: Electrical; let once = Once(a); }}",
            lets.join(" "),
            read("k"),
            read("p"),
            read("q")
        )
    }

    /// The number of expressions of an elaborated design.
    fn expressions(ir: &Ir) -> usize {
        ir.expressions().count()
    }
}

#[test]
fn a_chain_of_body_lets_read_twice_elaborates_in_linear_expressions() {
    // FS-25: each link of the chain reads the one before it twice; inlined at each read the design is 2^N expressions,
    // bound once it is at most 16 N, for N = 20, 200 and 2 000
    for links in [20, 200, 2_000] {
        let ir = SourceElaboration::ir(&NamedValueSources::chain(links), "Top");
        let expressions = NamedValueSources::expressions(&ir);
        assert!(expressions <= NamedValueSources::EXPRESSIONS_PER_LINK * links, "a chain of {links} links elaborates in {expressions} expressions, over {} per link", NamedValueSources::EXPRESSIONS_PER_LINK);
        let printed = ir.print_structural();
        assert_eq!(printed.matches("let ").count() - printed.matches("let chain").count(), links, "each link is bound once, at the top of the block");
    }
}

#[test]
fn a_body_let_read_once_is_bound_once_where_the_block_reads_it() {
    // T777: a body `let` the block reads once (over params, over a probe, under a condition) is a `let` of the block, bound once as
    // one read twice is: the value its twin writes at the read stands in that `let`
    let named = SourceElaboration::ir(&NamedValueSources::read_once(false), "Top").print_structural();
    let twin = SourceElaboration::ir(&NamedValueSources::read_once(true), "Top").print_structural();
    for name in ["k", "p", "q"] {
        let bound: Vec<&str> = named.lines().filter_map(|line| line.trim().strip_prefix(&format!("let {name} = "))).collect();
        assert_eq!(bound.len(), 1, "`{name}` is bound once: {named}");
        assert!(twin.contains(bound[0]), "`{name}` is the value its twin writes: {twin}");
    }
    // the three `let`s are operating-point variables (§21 rule 5); the twin, with no `let`, has none
    let (_, observables) = ObservableLines::split(&named);
    let (_, none) = ObservableLines::split(&twin);
    assert!(none.is_empty(), "the twin has no `let`: {none:?}");
    let names: Vec<&str> = observables.iter().filter_map(|line| line.split('"').nth(1)).collect();
    assert_eq!(names, ["k", "p", "q"], "{observables:?}");
}

#[test]
fn a_body_let_pattern_takes_each_name_out_of_one_value() {
    // §8.2.13 with T777: the value of `let (p, (q, _)) = parts(g);` is bound once, and each name is a part of it: in the `analog`
    // block, in another `let`, in a param and in the list of the operating-point variables
    let source = "\
                  fn parts(x: f64) -> (f64, (f64, f64)) { (x * 2.0, (x * 3.0, x)) }\nfn pair(x: f64) -> (f64, f64) { (x + 1.0, x - 1.0) }\n\
                  module M(a: Electrical) { g: f64 = 2.0; let (p, (q, _)) = parts(g); let ((left, r), scale) = (pair(p), g); let s = p + q; let inner = Load { k: q + left }(a); }\n\
                  module Load(a: Electrical) { k: f64; }\nanalog for Load { i(a, gnd) +> v(a) * k; }\n\
                  analog for M { i(a, gnd) +> v(a) * p * q + s * left + r; }\nmodule Top() { signal a: Electrical; let m = M(a); }";
    let ir = SourceElaboration::ir(source, "Top");
    let text = ir.print_structural();
    // once, in the `analog` block: neither call can fault, so each whole is bound at the top of the block, and what lists the
    // variables at an accepted solution reads that local
    assert_eq!((text.matches(" = parts(g)").count(), text.matches(" = ((pair(").count()), (1, 1), "each whole is computed once: {text}");
    let load = ir.instance_at("Top.m.inner").expect("the instance").params().iter().map(|value| value.to_string()).collect::<Vec<_>>();
    assert_eq!(load, ["11.0"], "q + left = 6 + 5");
    let (_, observables) = ObservableLines::split(&text);
    let names: Vec<&str> = observables.iter().filter_map(|line| line.split('"').nth(1)).collect();
    assert_eq!(names, ["p", "q", "left", "r", "scale", "s"], "{observables:?}");
}

#[test]
fn each_name_of_any_body_let_pattern_is_listed() {
    // §21 rule 5 with §1.6: a struct, an array, `name @ pattern` and an or-pattern list their names, each once; `_` has none
    let source = "\
                  struct P { a: f64, b: f64 }\n\
                  module M(a: Electrical) { g: f64 = 2.0; let P { a: x, b } = P { a: g, b: 3.0 }; let [first, .., last] = [g, 4.0, 5.0]; let whole @ (left, _) = (g, 6.0); let ((one, _) | (_, one)) = (g, 7.0); let _ = g * 8.0; }\n\
                  analog for M { i(a, gnd) +> v(a) * (x + b + first + last + left + one); }\nmodule Top() { signal a: Electrical; let m = M(a); }";
    let (_, observables) = ObservableLines::split(&SourceElaboration::ir(source, "Top").print_structural());
    let names: Vec<&str> = observables.iter().filter_map(|line| line.split('"').nth(1)).collect();
    assert_eq!(names, ["x", "b", "first", "last", "whole", "left", "one"], "{observables:?}");
}

#[test]
fn a_body_let_pattern_in_generation_gives_each_iteration_its_part() {
    // §8.2.13 with §8.2.23: each iteration takes its names out of its own value
    let source = "fn parts(x: f64) -> (f64, f64) { (x * 2.0, x * 3.0) }\n\
                  module M(a: Electrical) { g: f64 = 2.0; for k in 0..3 { let (p, q) = parts(g + k as f64); let s = p * q; } }\n\
                  analog for M { i(a, gnd) +> v(a) * s[2]; }\nmodule Top() { signal a: Electrical; let m = M(a); }";
    let text = SourceElaboration::ir(source, "Top").print_structural();
    assert!(text.contains("((parts((g + (2i32 as f64))).0 : f64) * (parts((g + (2i32 as f64))).1 : f64))"), "{text}");
}
