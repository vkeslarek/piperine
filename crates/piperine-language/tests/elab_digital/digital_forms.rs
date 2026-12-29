//! Scope: the forms the `Digital` family of the refusal table held (spec-closure): an operation on an array of carriers or of
//! nodes, a value bound in a definition and a carrier of a single-variant enum elaborate, and what the family refused has the
//! code of its rule, never `P0001`.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// The sources of the family's rows.
struct DigitalRows;

impl DigitalRows {
    /// Elaborating `Top` of `src` is refused with the one code `code`, whose message holds each of `named`.
    fn refused(src: &str, code: &str, named: &[&str]) {
        let found = ElaborationRefusals::of(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}\n{found:?}");
        for text in named {
            assert!(found[0].1.contains(text), "`{text}` is named: {}", found[0].1);
        }
    }

    /// The names and the initial potentials of the nodes of the body `Top` of `src`, in order.
    fn nodes(src: &str) -> Vec<(String, Option<f64>)> {
        let ir = SourceElaboration::ir(src, "Top");
        let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of Top");
        top.nodes().iter().map(|node| (node.name.clone(), node.initial_value.map(|value| value.get()))).collect()
    }
}

#[test]
fn ref06_ac1_row_digital_family_names_operation_array_carriers() {
    // an element of the value an element of an array holds, at an `in` port: an expression, driven by a definition of its own
    let element = "module Sink(in x: Bit<u8>) { }\nmodule Top() { signal b: [Bit<[u8; 2]>; 2] = [[1, 2], [3, 4]]; let s = Sink(b[0][1]); }";
    let ir = SourceElaboration::ir(element, "Top");
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of Top");
    assert_eq!(top.carriers().iter().map(|carrier| carrier.name.as_str()).collect::<Vec<_>>(), ["b", "s.x"]);
    assert_eq!(top.drives().iter().map(|drive| drive.carrier).collect::<Vec<_>>(), [1], "the port's signal is defined by the element");
    // a carrier of a single-variant enum
    let single = "#[derive(Repr)]\nenum One { Only }\nmodule Top() { signal a: Bit<One> = One::Only; }";
    assert_eq!(ElaborationRefusals::of(single), []);
    // what the family refused by rule
    DigitalRows::refused("module Top() { signal s: Bit<str> = \"a\"; }", "E0112", &["str"]);
    DigitalRows::refused("module Top() { signal s: Bit<u8, u8> = 0; }", "E0187", &["`Bit`", "found 2"]);
    DigitalRows::refused("module Top() { signal s: Bit<3> = 0; }", "E0187", &["`Bit`", "found a constant"]);
    DigitalRows::refused("nature Lv<V: Repr>;\nimpl<V: Repr> Discrete<V> for Lv<V> {}\nmodule Top() { signal s: Lv = false; }", "E0187", &["`Lv`", "found 0"]);
    DigitalRows::refused("module Cell() { }\nmodule Top(x: Cell) -> f64 { 1.0 }", "E0187", &["Cell", "`Nature`"]);
    DigitalRows::refused("module Top() { signal xs: [Bit<u8>; 2] = [0; 2]; signal n: Bit<u8> = 0; }\ndigital for Top { on xs.changed() { n <- 1; } }", "E0211", &["`changed`"]);
    let input = "module Sink(in xs: [Bit<u8>; 2]) { }\ndigital for Sink { on settle() { xs[0] <- 1; } }\nmodule Top() { signal a: [Bit<u8>; 2] = [0; 2]; let s = Sink(a); }";
    DigitalRows::refused(input, "E0222", &["`in` port"]);
}

#[test]
fn a_loop_and_a_closure_run_inside_a_definition() {
    // §8.2.19: the value of a definition is any expression of its position. A loop binds its variable and the `let` it assigns,
    // a closure its parameter: they are locals of the drives' table, and `analog` keeps the body's own
    let source = "module Top() { signal a: Bit<u8> = 3; signal s: Bit<u8>; signal c: Bit<u8>;\n\
                  s = { let t: u8 = 0; for k in 0..4 { t = t + a; } t };\n\
                  c = { let f = |x: u8| x + a; f(1) + f(2) }; }";
    let ir = SourceElaboration::ir(source, "Top");
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of Top");
    assert_eq!(top.drives().len(), 2);
    assert!(top.locals().is_empty(), "the `analog` block has no local: {:?}", top.locals());
    let names: Vec<&str> = top.drive_locals().iter().map(|local| local.name.as_str()).collect();
    for name in ["t", "k"] {
        assert!(names.contains(&name), "`{name}` is a local of the drives: {names:?}");
    }
    // a `let` of a definition is a local of the drives' table, as in a body: its initializer runs once, where it is written
    let plain = SourceElaboration::ir("module Top() { signal a: Bit<u8> = 3; signal s: Bit<u8>; s = { let t = a + 1; t + t }; }", "Top");
    let held: Vec<&str> = plain.bodies().flat_map(|body| body.drive_locals().iter().map(|local| local.name.as_str())).collect();
    assert_eq!(held, ["t"], "the `let` is one local");
}

#[test]
fn an_array_of_nodes_starts_at_any_array_constant() {
    // §5.1.5: the initial value of an array is an array of its value type: a `const`, a nested array row by row, `[x; K]` at any
    // level, and one value per iteration of a node declared in generation
    let named = |pairs: &[(&str, f64)]| pairs.iter().map(|(name, start)| (name.to_string(), Some(*start))).collect::<Vec<_>>();
    assert_eq!(DigitalRows::nodes("const START: [f64; 2] = [1.0, 2.0];\nmodule Top() { signal b: [Electrical; 2] = START; }"), named(&[("b[0]", 1.0), ("b[1]", 2.0)]));
    let nested = "module Top() { signal g: [[Electrical; 2]; 2] = [[1.0, 2.0], [3.0, 4.0]]; }";
    assert_eq!(DigitalRows::nodes(nested), named(&[("g[0][0]", 1.0), ("g[0][1]", 2.0), ("g[1][0]", 3.0), ("g[1][1]", 4.0)]));
    let repeated = "module Top() { signal g: [[Electrical; 2]; 2] = [[1.0, 2.0]; 2]; }";
    assert_eq!(DigitalRows::nodes(repeated), named(&[("g[0][0]", 1.0), ("g[0][1]", 2.0), ("g[1][0]", 1.0), ("g[1][1]", 2.0)]));
    assert_eq!(DigitalRows::nodes("module Top() { for k in 0..2 { signal n: Electrical = 1.5; } }"), named(&[("n[0]", 1.5), ("n[1]", 1.5)]));
}

#[test]
fn an_initial_value_of_another_length_than_a_param_gives_is_e0210() {
    // §5.1.5: the length of the array folds over the params of the instance, and the value written has another
    for (element, written) in [("Bit<u8>", "[1, 2]"), ("Bit<u8>", "[0; 2]"), ("Electrical", "[1.0, 2.0]")] {
        let source = format!("module Top() {{ n: usize = 3; signal b: [{element}; n] = {written}; }}");
        DigitalRows::refused(&source, "E0210", &["[2]", "[3]"]);
    }
}

#[test]
fn an_array_port_of_nodes_takes_every_array_its_elements_name() {
    // §8.1.10: rows of a nested array written or named, `[a; K]`, a `let` of the body and the arm a choice folds to
    let nested = |argument: &str| {
        let source = format!("module Grid(ps: [[Electrical; 2]; 2]) {{ }}\nmodule Top() {{ signal r: [Electrical; 2]; signal a: Electrical; let g = Grid({argument}); }}");
        SourceElaboration::node_paths(&SourceElaboration::ir(&source, "Top"), "Top.g")
    };
    assert_eq!(nested("[r, [a, a]]"), ["Top.r[0]", "Top.r[1]", "Top.a", "Top.a"]);
    assert_eq!(nested("[r; 2]"), ["Top.r[0]", "Top.r[1]", "Top.r[0]", "Top.r[1]"]);
    let flat = "module Pair(ps: [Electrical; 2]) { }\nmodule Top() { signal r: [Electrical; 2]; signal a: Electrical; let q = [a, r[1]]; let p = Pair(q); let c = Pair(if true { r } else { q }); }";
    let ir = SourceElaboration::ir(flat, "Top");
    assert_eq!(SourceElaboration::node_paths(&ir, "Top.p"), ["Top.a", "Top.r[1]"]);
    assert_eq!(SourceElaboration::node_paths(&ir, "Top.c"), ["Top.r[0]", "Top.r[1]"]);
}

#[test]
fn a_drive_of_a_value_that_runs_a_loop_runs_it_wherever_the_loop_is_written() {
    // §8.2 and §3.2: a `let` of the module, a function, the result of a module and a closure given to a param each stand for a value;
    // the loop that makes it runs over locals of the drives, whichever of them holds it. The result of a module is the last expression
    // of its body (§8.3.2), here a block: a `for` among the items is a generation and holds no assignment (§10 rule 8)
    let loops = "{ let s = 0.0; for k in 0..3 { s += x * (k as f64); } s }";
    for (items, value) in [
        (format!("fn f(x: f64) -> f64 {loops}"), "f(c as f64)"),
        (format!("module M(x: f64) -> f64 {{ {loops} }}"), "M(2.0)"),
        (String::new(), "z"),
        (String::new(), "g(c as f64)"),
    ] {
        let source = format!(
            "{items}\nmodule Top() {{ g: fn(f64) -> f64 = |x| {loops}; signal c: Bit<u8> = 3; signal o: Bit; \
             let z = {{ let s = 0.0; for k in 0..3 {{ s += c as f64; }} s }}; o = {value} > 1.0; }}\n"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        assert!(!ir.print_structural().is_empty(), "{source}");
    }
}
