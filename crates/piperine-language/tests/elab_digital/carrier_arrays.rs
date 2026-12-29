//! Arrays of carriers and of nodes elaborated (docs/spec part II §5.1.8): the
//! declaration of an array of discrete carriers as one sparse carrier with a count and an initial value of either form,
//! an array of nodes as consecutive nodes under one name, element reads, history and events, node arrays in `analog`,
//! element and field commits and drives, and connections by window. Each test states the rule it proves.


use piperine_ir::{Ir, TypeConstant, ValueType};
use piperine_language::pom::{DeclarationKind, Reflect};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// What a test reads of an elaborated body.
struct Read<'a> {
    ir: &'a Ir,
}

impl Read<'_> {
    /// The structural text of body `Top` of `src`, which elaborates and checks.
    fn structure_of(src: &str) -> String {
        SourceElaboration::ir(src, "Top").print_structural()
    }

    /// The `(name, count, element type, initial value)` of each carrier of body `name`.
    fn carriers(&self, name: &str) -> Vec<(String, Option<u64>, ValueType, Option<TypeConstant>)> {
        let body = self.ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body `{name}`:\n{}", self.ir.print_structural()));
        body.carriers().iter().map(|c| (c.name.clone(), c.count, c.value_type.clone(), c.initial_value)).collect()
    }

    /// The names of the nodes of body `name`, and its arrays of nodes as `(name, first, count)`.
    fn nodes(&self, name: &str) -> (Vec<String>, Vec<(String, u32, u32)>) {
        let body = self.ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body `{name}`"));
        (body.nodes().iter().map(|n| n.name.clone()).collect(), body.node_arrays().iter().map(|a| (a.name.clone(), a.first, a.count)).collect())
    }
}

#[test]
fn arrays_of_carriers_and_nodes_declare_one_carrier_and_count_nodes() {
    // CV-23 AC 1, CV-27 AC 1: `signal x: [N; K]` of a discrete nature is one carrier of `K` elements (no carrier per
    // element), `[x; K]` its initial value for every element, `[a, b, c]` one for each; an array of nodes is `K` nodes
    // named `bl[0]` to `bl[K-1]` and one `NodeArray`
    let src = "module Top() {\n\
               signal mem: [Bit<u8>; 1048576] = [7; 1048576];\n\
               signal row: [Bit<u8>; 3] = [1, 2, 3];\n\
               signal flags: [Bit; 4] = [false; 4];\n\
               signal grid: [[Bit; 2]; 3] = [[true; 2]; 3];\n\
               signal bl: [Electrical; 4];\n}";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let carriers = read.carriers("Top");
    let by = |name: &str| carriers.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("no carrier `{name}`: {carriers:?}")).clone();
    // a million elements are one carrier whose initial value is one element's value (§5.1.8: nothing proportional to K)
    assert_eq!((by("mem").1, by("mem").2, by("mem").3), (Some(1 << 20), ValueType::UnsignedInteger(8), Some(TypeConstant::Integer(7))));
    assert_eq!(by("flags").1, Some(4), "`[Bit; 4]` is one carrier of four elements");
    assert_eq!((by("grid").1, by("grid").3), (Some(6), Some(TypeConstant::Bool(true))), "a nested array is one carrier of the product, row-major");
    // `[a, b, c]` is an array constant of every element's value
    assert!(matches!(by("row").3, Some(TypeConstant::Aggregate(_))) && by("row").1 == Some(3), "{:?}", by("row"));
    assert_eq!(carriers.len(), 4, "no carrier per element: {carriers:?}");
    let (nodes, arrays) = read.nodes("Top");
    assert_eq!(nodes, ["bl[0]", "bl[1]", "bl[2]", "bl[3]"], "K nodes, named by element");
    assert_eq!(arrays, [("bl".to_string(), 0, 4)], "one name for the array");
}

#[test]
fn a_range_index_of_an_array_written_in_place_reads_it_in_a_well_formed_body() {
    // §1.2.3: the elements in range, each its own read: the array is no expression of two parents, in a definition and in
    // a reaction alike
    let src = "module Top() { signal x: Bit<u8> = 3; signal y: [Bit<u8>; 2]; y = [x, x, x][1..3]; signal z: [Bit<u8>; 2] = [0; 2]; }\n\
               digital for Top { on at(1n) { z <- [x, x, x][1..3]; let none = [x, x][1..1]; } }";
    let ir = SourceElaboration::ir(src, "Top");
    let carriers: Vec<(String, Option<u64>)> = Read { ir: &ir }.carriers("Top").into_iter().map(|c| (c.0, c.1)).collect();
    assert_eq!(carriers, [("x".to_string(), None), ("y".to_string(), Some(2)), ("z".to_string(), Some(2))]);
}

#[test]
fn an_array_of_nodes_is_one_node_per_element() {
    // CV-23 AC 1 (UNBREAKABLE RULE, the POM mirrors the source): `signal bl: [Electrical; 4]` is four nodes `bl[0]` to
    // `bl[3]` in the IR, while the POM keeps the one declaration `bl` as written
    let src = "module Top() { signal bl: [Electrical; 4]; }";
    let design = SourceElaboration::design(src);
    let declared: Vec<_> = design.declarations().into_iter().filter(|d| d.name() == Some("bl")).collect();
    assert_eq!(declared.len(), 1, "one declaration in the POM, not one per element");
    assert!(declared.iter().all(|d| matches!(d.kind(), DeclarationKind::Signal(_))));
    let ir = SourceElaboration::ir(src, "Top");
    let (nodes, arrays) = Read { ir: &ir }.nodes("Top");
    assert_eq!(nodes, ["bl[0]", "bl[1]", "bl[2]", "bl[3]"], "four nodes in the IR");
    assert_eq!(arrays, [("bl".to_string(), 0, 4)]);
}

#[test]
fn an_array_of_length_zero_is_an_empty_array() {
    // §1.2.3 (the length is known and not negative): `[Bit<u8>; 0]` elaborates (no P0004), holds no carrier since it
    // holds no element, reads whole as the empty array, and every element of it is out of range (E0104)
    let src = "module Top(in clk: Bit) { signal none: [Bit<u8>; 0]; signal one: [Bit<u8>; 1] = [3; 1]; }\n\
               digital for Top { on clk.rise() { let all = none; let kept = one[0]; } }";
    let ir = SourceElaboration::ir(src, "Top");
    let carriers = Read { ir: &ir }.carriers("Top");
    assert_eq!(carriers.iter().map(|c| (c.0.as_str(), c.1)).collect::<Vec<_>>(), [("clk", None), ("one", Some(1))], "no carrier for an array of no element");
    for (body, form) in [("let a = none[0];", "a constant element"), ("let a = none[clk as u8];", "a run-time element"), ("none[0] <- 1;", "an element commit"), ("let a = none[0].prev();", "a history read")] {
        let src = format!("module Top(in clk: Bit) {{ signal none: [Bit<u8>; 0]; }}\ndigital for Top {{ on clk.rise() {{ {body} }} }}");
        let found = SourceElaboration::run(&src, "Top").expect_err(form);
        assert!(found.iter().any(|d| d.diagnostic.code == "E0104" && d.diagnostic.message.contains("array of 0 carriers")), "{form}: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    }
    // an empty array connects to an empty array port, in either direction, and an array of no node names no node
    for port in ["in", "out"] {
        let src = format!("module Leaf({port} d: [Bit; 0], in c: Bit) {{ }}\nmodule Top() {{ signal none: [Bit; 0]; signal c: Bit = false; let l = Leaf(none, c); }}");
        SourceElaboration::ir(&src, "Top");
    }
    let ir = SourceElaboration::ir("module Top() { signal bl: [Electrical; 0]; }", "Top");
    assert_eq!(Read { ir: &ir }.nodes("Top"), (Vec::new(), Vec::new()), "no node and no node array");
    // the body keeps only the name of an array of no element, for the host that names it (CV-28)
    let ir = SourceElaboration::ir("module Top() { signal bl: [Electrical; 0]; signal none: [Bit<u8>; 0]; }", "Top");
    let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    assert_eq!(body.empty_arrays().iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["bl", "none"], "each empty array by name, nodes first");
    // an empty array of a hoisted placement is recorded under the placement's prefix (finding 20)
    let ir = SourceElaboration::ir("module Hoist() -> f64 { signal e: [Bit<u8>; 0]; 1.0 }\nmodule Top() { let p = Hoist(); }", "Top");
    let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    assert_eq!(body.empty_arrays().iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["p.e"], "the hoisted array under its placement");
    let found = SourceElaboration::run("module Top() { signal bl: [Electrical; 0]; }\nanalog for Top { let x = v(bl[0]); }", "Top").expect_err("no node");
    assert!(found.iter().any(|d| d.diagnostic.code == "E0104"), "{:?}", SourceElaboration::codes(&found));
}

#[test]
fn a_field_with_an_initial_value_starts_every_element_of_an_array_of_bundles() {
    // §7 rules 10 and 11: the value is the field declaration's, so each leaf of `[Strobe; K]` is one carrier of `K` elements that
    // starts every one at it, with no storage proportional to `K` (§5.1.8)
    let src = "struct Strobe { out valid: Bit = false, out code: Bit<u8> = 7 }\nmodule Top() { signal lanes: [Strobe; 2]; signal many: [Strobe; 1048576]; }";
    let ir = SourceElaboration::ir(src, "Top");
    let carriers = Read { ir: &ir }.carriers("Top");
    let started: Vec<(&str, Option<u64>, Option<TypeConstant>)> = carriers.iter().map(|c| (c.0.as_str(), c.1, c.3)).collect();
    assert_eq!(
        started,
        [
            ("lanes.valid", Some(2), Some(TypeConstant::Bool(false))),
            ("lanes.code", Some(2), Some(TypeConstant::Integer(7))),
            ("many.valid", Some(1 << 20), Some(TypeConstant::Bool(false))),
            ("many.code", Some(1 << 20), Some(TypeConstant::Integer(7))),
        ]
    );
}

#[test]
fn a_logic_literal_is_a_carriers_initial_value() {
    // §22.1.4 rule 2, §5.1.5: `signal bus: Bit<Logic<4>> = logic("10xx")` starts at the two planes the pattern names, the
    // way `logic` reads in a reaction; an array of them starts every element at it
    let ir = SourceElaboration::ir("module Top() { signal bus: Bit<Logic<4>> = logic(\"10xx\"); signal each: [Bit<Logic<2>>; 3] = [logic(\"1z\"); 3]; }", "Top");
    let carriers = Read { ir: &ir }.carriers("Top");
    let planes = |name: &str| match carriers.iter().find(|c| c.0 == name).and_then(|c| c.3) {
        Some(TypeConstant::Aggregate(id)) => ir.aggregate(id).parts.clone(),
        other => panic!("`{name}` starts at an aggregate: {other:?}"),
    };
    // §22.1.1: a level is `(binary, value)`: `0` is `(1, 0)`, `1` is `(1, 1)`, X is `(0, 0)`, Z is `(0, 1)`; the pattern lists the
    // highest level first, so `10xx` has binary `0b1100` and value `0b1000`
    assert_eq!(planes("bus"), [TypeConstant::Integer(0b1100), TypeConstant::Integer(0b1000)]);
    assert_eq!(carriers.iter().find(|c| c.0 == "each").map(|c| c.1), Some(Some(3)));
    assert!(matches!(carriers.iter().find(|c| c.0 == "each").and_then(|c| c.3), Some(TypeConstant::Aggregate(_))));
}

#[test]
fn element_reads_and_events_lower_per_element() {
    // CV-24: `x[i]` is one element read (constant or run-time index), the whole `x` an array of the values,
    // `x[k].prev()` the element's previous value, `x[i].changed()` the element's change as a `bool`, and
    // `on x[k].rise()` an event on that element only, guarded by its edge
    let src = "module Top(in clk: Bit, in at: Bit<u2>, out q: Bit<u8> = 0) {\n\
               signal mem: [Bit<u8>; 4] = [0; 4];\n\
               signal lines: [Bit; 4] = [false; 4];\n\
               signal grid: [[Bit<u8>; 2]; 3] = [[0; 2]; 3];\n}\n\
               digital for Top {\n\
               on clk.rise() { let a = mem[1]; let b = mem[at]; let p = mem[2].prev(); let c = lines[at].changed(); let g = grid[2][1]; q <- a + b + p; }\n\
               on lines[2].rise() { emit(\"line\"); }\n\
               on mem[3].changed() { emit(\"mem\"); }\n}";
    let text = Read::structure_of(src);
    for needle in ["mem[", ".prev", "lines["] {
        assert!(text.contains(needle), "the structure names `{needle}`:\n{text}");
    }
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    // the events are the elements' own: `lines[2]` (a rise) and `mem[3]`, never the whole carriers
    let events: Vec<_> = body.events().iter().map(|e| e.source.clone()).collect();
    let lines = body.carriers().iter().position(|c| c.name == "lines").expect("lines") as u32;
    let mem = body.carriers().iter().position(|c| c.name == "mem").expect("mem") as u32;
    assert!(events.contains(&piperine_ir::EventSource::ElementChanged { carrier: lines, element: 2 }), "{events:?}");
    assert!(events.contains(&piperine_ir::EventSource::ElementChanged { carrier: mem, element: 3 }), "{events:?}");
    let rise = body.events().iter().find(|e| e.source == piperine_ir::EventSource::ElementChanged { carrier: lines, element: 2 }).expect("the rise event");
    assert!(rise.guard.is_some(), "a rise carries its edge guard (!prev && now)");
    // §1 rule 11: an element past the end read by a reaction fails the run that reaches it, a literal one included (C110,
    // re-pinned from `E0104` at elaboration, PARA REVISAO); an event head that does not fold is E0188 naming it
    let past = SourceElaboration::ir("module Top() { signal m: [Bit<u8>; 4] = [0; 4]; }\ndigital for Top { on m[0].changed() { let a = m[4]; } }", "Top").print_structural();
    assert!(past.contains("panic"), "the read past the end is a fault of the run: {past}");
    let folding = SourceElaboration::run("module Top(in at: Bit<u2>) { signal l: [Bit; 4] = [false; 4]; }\ndigital for Top { on l[at].rise() { } }", "Top").expect_err("no fold");
    assert!(folding.iter().any(|d| d.diagnostic.code == "E0188" && d.diagnostic.message.contains("`l[at]`")), "{:?}", SourceElaboration::codes(&folding));
}

#[test]
fn an_array_length_read_from_a_param_makes_it_structural() {
    // CV-36 AC 1 (§8.1.2, QC2): `[Bit; n]` and `[Electrical; n]` read the param `n`, so each body variant folds the
    // length of its own `n`, and `n` is structural (a host `set` of it during a run is `E0803`)
    let src = "module Wide(in d: [Bit; 2]) { n: u32 = 3; signal s: [Bit<u8>; n] = [0; n]; signal bl: [Electrical; n + 1]; }\n\
               module Top() { signal d: [Bit; 2] = [false; 2]; let w = Wide { n: 5 }(d); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let variant = ir.bodies().find(|b| b.name().starts_with("Wide~n=")).expect("a body of the variant");
    assert!(variant.params().iter().find(|p| p.name == "n").expect("param n").is_structural(), "`n` is structural");
    let carriers = read.carriers(variant.name());
    assert_eq!(carriers.iter().find(|c| c.0 == "s").expect("s").1, Some(5), "the array is as long as the param says");
    assert_eq!(variant.node_arrays().iter().map(|a| (a.name.as_str(), a.count)).collect::<Vec<_>>(), [("bl", 6)], "`n + 1` nodes");
    // the default is another variant: its own length
    let ir = SourceElaboration::ir("module Wide() { n: u32 = 3; signal s: [Bit<u8>; n] = [0; n]; }\nmodule Top() { let w = Wide(); }", "Top");
    let read = Read { ir: &ir };
    let name = ir.bodies().find(|b| b.name().starts_with("Wide")).expect("Wide").name().to_string();
    assert_eq!(read.carriers(&name).iter().find(|c| c.0 == "s").expect("s").1, Some(3));
}

#[test]
fn an_array_whose_length_reads_a_param_reads_and_writes_whole() {
    // CV-36 AC 1 and CV-24 AC 1 (QC2, QC5): the length folds per body variant wherever the type is read, so the whole
    // read of `in d: [Bit<u8>; n]`, the value array `[1; n]` of a reaction and `[1.0; n]` of `analog` all elaborate,
    // each variant with the length of its own `n`
    let src = "module Wide(in d: [Bit<u8>; n], in clk: Bit, out q: Bit<u8> = 0) { n: u32 = 3; signal bl: [Electrical; n]; }\n\
               digital for Wide { on clk.rise() { let w = d; let ones: [u8; n] = [1; n]; q <- w[0] + ones[1]; } }\n\
               analog for Wide { let zeros: [f64; n] = [1.0; n]; let first = zeros[0]; }\n\
               module Top() { signal d: [Bit<u8>; 5] = [0; 5]; signal clk: Bit = false; signal q: Bit<u8>; signal d3: [Bit<u8>; 3] = [0; 3]; signal q3: Bit<u8>; let w = Wide { n: 5 }(d, clk, q); let v = Wide(d3, clk, q3); }";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(ir.bodies().any(|b| b.name().starts_with("Wide~n=")), "the variant of n = 5 is a body");
    assert_eq!(ir.bodies().filter(|b| b.name().starts_with("Wide")).count(), 2, "the default n = 3 is a body of its own");
    // each variant reads its own folded length, by value: the node array `bl`, and the whole read of the port `d`
    let read = Read { ir: &ir };
    let printed = ir.print_structural();
    for (body, length) in [("Wide~n=5", 5u32), ("Wide~n=3", 3)] {
        let (_, arrays) = read.nodes(body);
        assert_eq!(arrays.iter().find(|a| a.0 == "bl").map(|a| a.2), Some(length), "the node array `bl` of {body}");
        assert!(printed.contains(&format!("local w: [u8; {length}]")) && printed.contains(&format!("local ones: [u8; {length}]")), "the locals of {body} have length {length}:\n{printed}");
    }
    let found = SourceElaboration::run(&src.replace("[1; n]", "[1; q]"), "Top").expect_err("a length that reads no param");
    assert_eq!(SourceElaboration::codes(&found), ["E0188"], "re-pinned: a repeat count is an array length, row 1 of T1, whose code is `E0188`");
}

#[test]
fn an_argument_of_another_length_than_a_param_length_is_e0313_at_elaboration() {
    // CV-23 AC 3 (§8.1.10): `Child(in d: [Bit<u8>; n])` with n = 3 given 4 elements is E0313 naming both lengths when
    // the design elaborates, not an error of the bind; the same for an array of nodes; a matching length elaborates
    let child = "module Child(in d: [Bit<u8>; n], e: [Electrical; n + 1]) { n: u32 = 3; }\n";
    let top = |given: u32, nodes: u32| format!("{child}module Top() {{ signal s: [Bit<u8>; {given}] = [0; {given}]; signal bl: [Electrical; {nodes}]; let c = Child(s, bl); }}");
    SourceElaboration::ir(&top(3, 4), "Top");
    for (given, nodes, found_length, wanted_length) in [(4, 4, "[4]", "[3]"), (3, 5, "[5]", "[4]")] {
        let found = SourceElaboration::run(&top(given, nodes), "Top").expect_err("a length that is not the port's");
        let mismatch = found.iter().find(|d| d.diagnostic.code == "E0313").unwrap_or_else(|| panic!("E0313 expected: {:?}", SourceElaboration::codes(&found)));
        assert!(mismatch.diagnostic.message.contains(found_length) && mismatch.diagnostic.message.contains(wanted_length), "both lengths are named: {}", mismatch.diagnostic.message);
    }
    // the port's length follows the placement's own `n`
    SourceElaboration::ir(&format!("{child}module Top() {{ signal s: [Bit<u8>; 5] = [0; 5]; signal bl: [Electrical; 6]; let c = Child {{ n: 5 }}(s, bl); }}"), "Top");
}

#[test]
fn a_negative_array_length_from_a_param_is_e0104_naming_it() {
    // §1.2.3 (a length is known and not negative): `n = -1` makes `[Bit; n]` a panic of the const expression, E0104
    // (§1 rule 11, §3.9.7), naming the length - not P0001, which would call it a missing feature
    for (declared, what) in [("signal s: [Bit; n] = [false; n];", "carriers"), ("signal s: [Electrical; n];", "nodes")] {
        let src = format!("module Top() {{ n: i32 = -1; {declared} }}");
        let found = SourceElaboration::run(&src, "Top").expect_err("a negative length");
        let negative = found.iter().find(|d| d.diagnostic.code == "E0104").unwrap_or_else(|| panic!("E0104 expected: {:?}", SourceElaboration::codes(&found)));
        assert!(negative.diagnostic.message.contains("-1") && negative.diagnostic.message.contains(what), "{}", negative.diagnostic.message);
        assert!(found.iter().all(|d| d.diagnostic.code != "P0001"), "no missing-feature refusal: {:?}", SourceElaboration::codes(&found));
    }
}

#[test]
fn an_element_binds_a_handle_parameter() {
    // GN-11, QC3: `f(lines[k])` binds the handle to that one carrier, so `.prev()` and a read inside `f` are the
    // element's
    let src = "fn was(a: Bit) -> bool { a.prev() }\n\
               module Top(in clk: Bit, out q: Bit = false) { signal lines: [Bit; 4] = [false; 4]; }\n\
               digital for Top { on clk.rise() { q <- was(lines[2]); } }";
    let text = Read::structure_of(src);
    assert!(text.contains("lines") && text.contains(".prev"), "the handle reads the element's previous value:\n{text}");
}

#[test]
fn node_array_contributions_unroll_to_their_nodes() {
    // CV-26 AC 1: a loop of constant trip count that contributes to `bl[k]` and `bl[k+1]` is unrolled with `k` folded:
    // three branches between consecutive nodes of the array, `bl[0]` to `bl[3]`, a probe of one element reads that node
    let src = "module Top() {\n\
               signal bl: [Electrical; 4];\n}\n\
               analog for Top { for k in 0..3 { i(bl[k], bl[k + 1]) +> v(bl[k], bl[k + 1]) / 1000.0; } let tap = v(bl[2]); }";
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    assert_eq!(body.nodes().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["bl[0]", "bl[1]", "bl[2]", "bl[3]"]);
    let branches: Vec<(piperine_ir::Terminal, piperine_ir::Terminal)> = body.branches().iter().map(|b| (b.plus, b.minus)).collect();
    use piperine_ir::Terminal::Node;
    assert_eq!(branches, vec![(Node(0), Node(1)), (Node(1), Node(2)), (Node(2), Node(3))], "one branch per iteration, on its two nodes");
}

#[test]
fn an_analog_node_index_that_does_not_fold_is_refused_naming_it() {
    // CV-26 AC 2, QC4: an index of a node array in `analog` that does not fold after unrolling is refused naming it, as one
    // that reads a `let` a statement assigns is (§11 rule 12); a constant past the end is E0104
    let found = SourceElaboration::run("module Top() { signal bl: [Electrical; 4]; }\nanalog for Top { let k = 2; k = k + 1; let x = v(bl[k]); }", "Top").expect_err("no fold");
    assert!(found.iter().any(|d| d.diagnostic.code == "E0188" && d.diagnostic.message.contains("`k`")), "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    let past = SourceElaboration::run("module Top() { signal bl: [Electrical; 4]; }\nanalog for Top { let x = v(bl[4]); }", "Top").expect_err("past the end");
    assert!(past.iter().any(|d| d.diagnostic.code == "E0104" && d.diagnostic.message.contains('4')), "{:?}", SourceElaboration::codes(&past));
}

/// The carriers, the commits and the drives of body `Top`, as the targets they name.
struct Writes {
    commits: Vec<(u32, bool, Vec<piperine_ir::Projection>)>,
    drives: Vec<(u32, Option<u64>, Vec<piperine_ir::Projection>)>,
}

impl Writes {
    /// What the reactions and drives of `Top` in `src` write.
    fn of(src: &str) -> Writes {
        let ir = SourceElaboration::ir(src, "Top");
        let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
        let mut commits = Vec::new();
        for index in 0..body.reactions().len() as u32 {
            for statement in body.reaction_statements(index) {
                if let piperine_ir::Statement::Commit { carrier, target, .. } = ir.statement(statement) {
                    commits.push((*carrier, target.as_ref().is_some_and(|t| t.element.is_some()), target.as_ref().map_or_else(Vec::new, |t| t.path.clone())));
                }
            }
        }
        let drives = body.drives().iter().map(|d| (d.carrier, d.element, d.path.clone())).collect();
        Writes { commits, drives }
    }
}

#[test]
fn element_and_field_commits_lower_to_their_targets() {
    // CV-25: `bits[3] <- x` and `bits[at] <- y` commit one element (constant or run time), `st.n <- 3` a field,
    // `word[2] <- true` an element of a value array, `mem[at].n <- 5` a field of an element
    let src = "#[derive(Repr)] struct S { n: u8, ok: bool }\n\
               module Top(in clk: Bit, in at: Bit<u2>) {\n\
               signal bits: [Bit; 4] = [false; 4];\n\
               signal word: Bit<[bool; 8]> = [false; 8];\n\
               signal st: Bit<S> = S { n: 0, ok: false };\n\
               signal mem: [Bit<S>; 4] = [S { n: 0, ok: false }; 4];\n}\n\
               digital for Top { on clk.rise() { bits[3] <- true; bits[at] <- false; word[2] <- true; st.n <- 3; mem[at].n <- 5; } }";
    let writes = Writes::of(src);
    let ir = SourceElaboration::ir(src, "Top");
    let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    let at = |name: &str| body.carriers().iter().position(|c| c.name == name).expect(name) as u32;
    assert_eq!(writes.commits.len(), 5, "{:?}", writes.commits);
    // an element of an array carrier names its element and no field; a value-array element or a field names the path
    assert_eq!(writes.commits[0], (at("bits"), true, vec![]));
    assert_eq!(writes.commits[1], (at("bits"), true, vec![]));
    assert_eq!((writes.commits[2].0, writes.commits[2].1, writes.commits[2].2.len()), (at("word"), false, 1), "`word[2]` is one step into the value");
    assert_eq!(writes.commits[3], (at("st"), false, vec![piperine_ir::Projection::Field(0)]));
    assert_eq!((writes.commits[4].0, writes.commits[4].1, writes.commits[4].2.clone()), (at("mem"), true, vec![piperine_ir::Projection::Field(0)]));
}

#[test]
fn a_field_of_a_value_with_a_written_repr_is_not_written_alone() {
    // §2 rule 4: the levels of a one-hot are its `encode`'s, so `st.n` has none of its own; the whole value is committed
    let src = |write: &str| {
        format!(
            "struct S {{ n: u1 }}\n\
             impl Repr for S {{ const WIDTH: u32 = 2; fn encode(self) -> [bool; 2] {{ [self.n == 0, self.n == 1] }} fn decode(levels: [bool; 2]) -> Option<S> {{ Some(S {{ n: if levels[1] {{ 1 }} else {{ 0 }} }}) }} }}\n\
             #[derive(Repr)] struct Pair {{ s: S, ok: bool }}\n\
             module Top(in clk: Bit) {{ signal st: Bit<S> = S {{ n: 0 }}; signal pair: Bit<Pair> = Pair {{ s: S {{ n: 0 }}, ok: false }}; }}\n\
             digital for Top {{ on clk.rise() {{ {write} }} }}"
        )
    };
    for refused in ["st.n <- 1;", "pair.s.n <- 1;"] {
        let found = SourceElaboration::run(&src(refused), "Top").expect_err(refused);
        assert_eq!(SourceElaboration::codes(&found), ["E0112"], "{refused}");
    }
    for whole in ["st <- S { n: 1 };", "pair.s <- S { n: 1 };", "pair.ok <- true;"] {
        assert!(SourceElaboration::run(&src(whole), "Top").is_ok(), "{whole}");
    }
}

#[test]
fn an_element_definition_is_one_drive() {
    // CV-25 AC 3: `bits[0] = a;` is the drive of element 0 only, so element 1 may be driven apart; a definition's
    // element folds, else E0188 names it
    let writes = Writes::of("module Top(in a: Bit) { signal bits: [Bit; 2]; bits[0] = a; bits[1] = !a; }");
    assert_eq!(writes.drives, vec![(1, Some(0), vec![]), (1, Some(1), vec![])], "one drive per element, of carrier 1 (`a` is carrier 0)");
    let found = SourceElaboration::run("module Top(in a: Bit, in at: Bit<u2>) { signal bits: [Bit; 4]; bits[at] = a; }", "Top").expect_err("no fold");
    assert!(found.iter().any(|d| d.diagnostic.code == "E0188" && d.diagnostic.message.contains("bits[at]")), "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
}

#[test]
fn definitions_of_different_fields_compose_and_share_no_level() {
    // §8.2.20: two definitions of different fields, and of different elements of a value, compose into one drive of the whole
    let module = |body: &str| format!("#[derive(Repr)] struct S {{ n: u8, ok: bool }}\nmodule Top(in x: Bit<u8>, in y: Bit<u8>, in clk: Bit) {{ {body} }}\n");
    let writes = Writes::of(&module("signal st: Bit<S>; st.n = x; st.ok = clk; signal word: Bit<[u8; 2]>; word[0] = x; word[1] = y;"));
    assert_eq!(writes.drives, vec![(3, None, vec![]), (4, None, vec![])], "one drive of each carrier, after the three ports");
    // two of one level are E0335; an initial value under definitions of every field is E0338, and a field with neither E0187
    Refusals::assert_one(&module("signal st: Bit<S> = S { n: 0, ok: false }; st.n = x; st.n = y;"), "E0335", &["`st`", "`Top`"]);
    Refusals::assert_one(&module("signal st: Bit<S> = S { n: 0, ok: false }; st.n = x; st.ok = clk;"), "E0338", &["`st`", "`Top`"]);
    Refusals::assert_one(&module("signal st: Bit<S>; st.n = x;"), "E0187", &["`st`"]);
    // a carrier is driven by definitions or by commits, whatever fields each names
    let both = format!("{}digital for Top {{ on clk.rise() {{ st.ok <- true; }} }}", module("signal st: Bit<S> = S { n: 0, ok: false }; st.n = x;"));
    Refusals::assert_one(&both, "E0221", &["`st`", "`Top`"]);
}

#[test]
fn own01_ac5_initial_value_definition_commit_connection_written_array() {
    // §5.1.8, §8.2.10: an initial value, a definition, a commit and a connection of an array of carriers apply to each element
    let src = "module Pair(in d: [Bit<u8>; 2]) { }\n\
               module Top(in x: Bit<u8>, in y: Bit<u8>, in clk: Bit, in at: Bit<u1>) {\n\
               signal grid: [[Bit<u8>; 2]; 2] = [[1, 2], [3, 4]];\n\
               signal s: [Bit<u8>; 2]; s = [x, y];\n\
               signal t: [Bit<u8>; 2] = [0; 2]; t = [x, y] after 1n;\n\
               signal g: [[Bit<u8>; 2]; 2]; g[0] = s; g[1] = [y, x];\n\
               let p = Pair(g[1]);\n}\n\
               digital for Top { on clk.rise() { grid[at] <- [x, y]; } on clk.fall() { grid <- g; } }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    // the initial value of a nested array is every element's, row-major
    let grid = read.carriers("Top").into_iter().find(|c| c.0 == "grid").expect("grid");
    let Some(TypeConstant::Aggregate(values)) = grid.3 else { panic!("an array constant: {grid:?}") };
    assert_eq!((grid.1, ir.aggregate(values).parts.clone()), (Some(4), [1, 2, 3, 4].map(TypeConstant::Integer).to_vec()));
    // a definition is one drive per element, of the element of the value: `s[1]` reads `y` and nothing else
    let printed = ir.print_structural();
    for drive in ["drive s[0] = x", "drive s[1] = y", "drive t[0] = x after ", "drive t[1] = y after ", "drive g[0] = s[0u64]", "drive g[1] = s[1u64]", "drive g[2] = y", "drive g[3] = x"] {
        assert_eq!(printed.lines().filter(|line| line.trim_start().starts_with(drive)).count(), 1, "`{drive}`:\n{printed}");
    }
    // a commit is one statement for the elements it names, in a loop over them: of a row at a run-time index, and of the whole
    let writes = Writes::of(src);
    let grid = ir.bodies().find(|b| b.name() == "Top").expect("Top").carriers().iter().position(|c| c.name == "grid").expect("grid") as u32;
    assert_eq!(writes.commits, vec![(grid, true, vec![]), (grid, true, vec![])], "one statement for the row, one for the whole");
    assert_eq!(writes.drives.len(), 8, "{:?}", writes.drives);
    let body = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    // the row `g[1]` is a window of the array at the child's port
    assert_eq!(body.child_windows(0), [Some(piperine_ir::CarrierWindow { first: 2, length: Some(2) })]);
}

#[test]
fn arrays_and_elements_bind_windows_of_child_ports() {
    // CV-23 AC 2: an array to an array port is one net on both sides (no window); an element `x[k]` to a scalar port
    // binds the window of that element, a sub-array `g[r]` of a nested array the run of its row; a node array gives
    // the child its nodes; the net table names one net per array and one node per element
    let src = "module Reg(in d: [Bit; 4], out q: [Bit; 4]) { q[0] = d[0]; q[1] = d[1]; q[2] = d[2]; q[3] = d[3]; }\n\
               module Cell(in d: Bit, out q: Bit) { q = d; }\n\
               module Ladder(a: [Electrical; 4]) { }\n\
               module Top(in x: [Bit; 4]) {\n\
               signal y: [Bit; 4];\n\
               signal g: [[Bit; 4]; 2] = [[false; 4]; 2];\n\
               signal h: [[Bit; 4]; 2];\n\
               signal z: [Bit; 2];\n\
               signal bl: [Electrical; 4];\n\
               let whole = Reg(x, y);\n\
               let row = Reg(g[1], h[0]);\n\
               let one = Cell(x[2], z[1]);\n\
               let rungs = Ladder(bl);\n\
               let row_rest = Reg(g[0], h[1]);\n\
               let zero = Cell(x[0], z[0]);\n}";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    let windows: Vec<Vec<Option<piperine_ir::CarrierWindow>>> = (0..top.children().len()).map(|k| top.child_windows(k).to_vec()).collect();
    let win = |first: u64, length: Option<u64>| Some(piperine_ir::CarrierWindow { first, length });
    assert_eq!(windows[0], Vec::<Option<piperine_ir::CarrierWindow>>::new(), "a whole array to an array port needs no window");
    assert_eq!(windows[1], vec![win(4, Some(4)), win(0, Some(4))], "`g[1]` is the run of elements 4 to 7, `h[0]` the run 0 to 3");
    assert_eq!(windows[2], vec![win(2, None), win(1, None)], "`x[2]` and `z[1]` are one element each");
    // one net per array, named by the array; one node per element
    assert!(ir.nets().any(|n| n.path() == "Top.g") && ir.nets().all(|n| !n.path().starts_with("Top.g[")), "one net for the whole array");
    assert!(ir.nodes().any(|n| n.path() == "Top.bl[2]"), "one node per element");
    // the ladder's four nodes are the parent's four
    let rungs = ir.instance_at("Top.rungs").expect("the ladder");
    assert_eq!(rungs.bindings().len(), 4);
}

/// The `(code, message)` of each diagnostic of elaborating `Top` of `src`.
struct Refusals;

impl Refusals {
    /// Asserts `src` is refused with the one code `code` whose message contains each of `named`.
    fn assert_one(src: &str, code: &str, named: &[&str]) {
        let found = ElaborationRefusals::of(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}\n{found:?}");
        for text in named {
            assert!(found[0].1.contains(text), "`{text}` is named: {}", found[0].1);
        }
    }
}

/// A one-bit cell the per-instance tests place: it drives its `out` port.
const CELL: &str = "module Cell(in d: Bit, out q: Bit) { q = d; }\n";

#[test]
fn a_generic_length_array_is_judged_per_element_at_each_instance() {
    // §3.3.4, §8.2.20: `[Bit; N]` with only `b[0]` driven leaves `b[1..N]` with no value: E0187 naming them and the
    // instance `M::<4>`, though the length is known only once the instance is
    let module = |body: &str| format!("module M<const N: usize>(in clk: Bit) {{ signal b: [Bit; N]; {body} }}\n");
    let top = "module Top(in clk: Bit) { let m = M::<4>(clk); }";
    Refusals::assert_one(&format!("{}{top}", module("b[0] = clk;")), "E0187", &["`b[1..4]`", "`M::<4>`"]);
    // the same module at a length one drive covers is clean, and a length of two names the one element left
    Refusals::assert_one(&format!("{}module Top(in clk: Bit) {{ let m = M::<2>(clk); }}", module("b[0] = clk;")), "E0187", &["`b[1]`", "`M::<2>`"]);
    CleanElaboration::elaborates(&format!("{}module Top(in clk: Bit) {{ let m = M::<1>(clk); }}", module("b[0] = clk;")));
    // an element handed to an `out` port of a child names its element too
    Refusals::assert_one(&format!("{CELL}{}{top}", module("let c = Cell(clk, b[0]);")), "E0187", &["`b[1..4]`", "`M::<4>`"]);
}

/// Asserts that a source elaborates with no diagnostic.
struct CleanElaboration;

impl CleanElaboration {
    /// Elaborates `src` and asserts it holds no diagnostic.
    fn elaborates(src: &str) {
        SourceElaboration::ir(src, "Top");
    }
}

#[test]
fn a_param_length_array_is_judged_per_element_at_each_variant() {
    // §3.3.4, §8.1.2: `[Bit; n]` folds per body variant, so `Wide~n=4` with only `b[0]` driven is E0187 naming `b[1..4]`
    let module = "module Wide(in clk: Bit) { n: u32 = 2; signal b: [Bit; n]; b[0] = clk; }\n";
    Refusals::assert_one(&format!("{module}module Top(in clk: Bit) {{ let w = Wide {{ n: 4 }}(clk); }}"), "E0187", &["`b[1..4]`", "`Wide~n=4`"]);
    CleanElaboration::elaborates(&format!("{module}module Top(in clk: Bit) {{ let w = Wide {{ n: 1 }}(clk); }}"));
}

#[test]
fn a_generation_index_names_the_elements_it_reaches() {
    // §8.2.23: `for k in 0..2 { Cell(clk, y[k]) }` over `[Bit; 4]` hands elements 0 and 1: E0187 names `y[2..4]`; a loop
    // over every element is clean
    let top = |range: &str| format!("{CELL}module Top(in clk: Bit) {{ signal y: [Bit; 4]; for k in {range} {{ let c = Cell(clk, y[k]); }} }}");
    Refusals::assert_one(&top("0..2"), "E0187", &["`y[2..4]`"]);
    CleanElaboration::elaborates(&top("0..4"));
    // a definition inside generation drives the elements its iterations name: E0187 names the two it leaves (the refusal it
    // was is gone, generics finding 14), and a loop over every element is clean
    Refusals::assert_one("module Top(in clk: Bit) { signal y: [Bit; 4]; for k in 0..2 { y[k] = clk; } }", "E0187", &["`y[2..4]`", "`Top`"]);
    CleanElaboration::elaborates("module Top(in clk: Bit) { signal y: [Bit; 4]; for k in 0..4 { y[k] = clk; } }");
    // and in a generic module, at its length
    let generic = "module M<const N: usize>(in clk: Bit) { signal y: [Bit; N]; for k in 0..2 { let c = Cell(clk, y[k]); } }\n";
    Refusals::assert_one(&format!("{CELL}{generic}module Top(in clk: Bit) {{ let m = M::<4>(clk); }}"), "E0187", &["`y[2..4]`", "`M::<4>`"]);
    CleanElaboration::elaborates(&format!("{CELL}{generic}module Top(in clk: Bit) {{ let m = M::<2>(clk); }}"));
}

#[test]
fn an_initial_value_over_elements_no_out_port_holds_is_clean_and_over_every_element_is_e0223() {
    // §5.2.6, §8.2.21: the initial value of an array is the value of the elements no `out` port holds, so it is E0223
    // only once every element is handed; a generic length is judged at each instance
    let module = |handed: &str| format!("module M<const N: usize>(in clk: Bit) {{ signal y: [Bit; N] = [false; N]; {handed} }}\n");
    let top = |length: u32| format!("module Top(in clk: Bit) {{ let m = M::<{length}>(clk); }}");
    CleanElaboration::elaborates(&format!("{CELL}{}{}", module("let c = Cell(clk, y[0]);"), top(2)));
    Refusals::assert_one(&format!("{CELL}{}{}", module("let c = Cell(clk, y[0]);"), top(1)), "E0223", &["`y`", "`M::<1>`"]);
}

#[test]
fn an_initial_value_beside_definitions_of_every_element_is_e0338_at_the_instance_that_folds_so() {
    // §8.2.21: an initial value is the value of the elements no undelayed definition names; with a generic length it is
    // E0338 only at the instance whose elements the definitions all name
    let src = |length: u32| format!("module M<const N: usize>(in clk: Bit) {{ signal b: [Bit; N] = [false; N]; b[0] = clk; b[1] = !clk; }}\nmodule Top(in clk: Bit) {{ let m = M::<{length}>(clk); }}");
    Refusals::assert_one(&src(2), "E0338", &["`b`", "`M::<2>`"]);
    CleanElaboration::elaborates(&src(4));
}

#[test]
fn a_nested_array_with_a_generic_inner_length_judges_shared_elements_per_instance() {
    // §8.2.20: `g[1][0]` and `g[0][1]` of `[[Bit; N]; 2]` are different elements once `N` folds: every element defined once is
    // clean at `M::<2>`; a second definition of `g[1][1]` is E0335 naming the element and the instance
    let module = |extra: &str| format!("module M<const N: usize>(in clk: Bit) {{ signal g: [[Bit; N]; 2]; g[1][0] = clk; g[0][1] = clk; g[0][0] = clk; g[1][1] = clk; {extra} }}\n");
    let top = "module Top(in clk: Bit) { let m = M::<2>(clk); }";
    CleanElaboration::elaborates(&format!("{}{top}", module("")));
    Refusals::assert_one(&format!("{}{top}", module("g[1][1] = !clk;")), "E0335", &["`g[1][1]`", "`M::<2>`"]);
    // §5.2, §8.2.20: a definition and a commit of different elements compose; of one element they are E0221 at the instance
    let committed = |element: &str| format!("module M<const N: usize>(in clk: Bit) {{ signal g: [[Bit; N]; 2] = [[false; N]; 2]; g[1][0] = clk; }}\ndigital<N> for M<N> {{ on clk.rise() {{ {element} <- true; }} }}\n{top}");
    CleanElaboration::elaborates(&committed("g[0][1]"));
    Refusals::assert_one(&committed("g[1][0]"), "E0221", &["`g[1][0]`", "`M::<2>`"]);
    // §5.2.6: an element handed to an `out` port and defined here is E0220 at the instance; a different element is clean
    let handed = |element: &str| format!("{CELL}module M<const N: usize>(in clk: Bit) {{ signal g: [[Bit; N]; 2]; let c = Cell(clk, g[1][0]); g[0][0] = clk; g[0][1] = clk; g[1][1] = clk; {element} = !clk; }}\n{top}");
    Refusals::assert_one(&handed("g[1][0]"), "E0220", &["`g[1][0]`", "`M::<2>`"]);
}

#[test]
fn drives_written_in_generation_are_judged_where_generation_is_unrolled() {
    // §8.2.20, §8.2.23: `for k in 0..2 { b[k] = a; }` defines `b[0]` and `b[1]`, so `b[2]` and `b[3]` defined beside it are
    // clean, and `b[1]` defined again is E0335 naming it
    let fixed = |extra: &str| format!("module Top(in clk: Bit) {{ signal b: [Bit; 4]; for k in 0..2 {{ b[k] = clk; }} b[3] = !clk; b[2] = clk; {extra} }}");
    CleanElaboration::elaborates(&fixed(""));
    Refusals::assert_one(&fixed("b[1] = !clk;"), "E0335", &["`b[1]`", "`Top`"]);
    // §8.2.24: two definitions in exclusive arms of an `if` are one drive; one in every iteration of a loop is two
    CleanElaboration::elaborates("module Top(in clk: Bit) { mode: usize = 2; signal y: Bit; if mode > 1 { y = clk; } else { y = !clk; } }");
    CleanElaboration::elaborates("module Top(in clk: Bit) { signal y: [Bit; 2]; for k in 0..2 { if k == 0 { y[k] = clk; } else { y[k] = !clk; } } }");
    Refusals::assert_one("module Top(in clk: Bit) { signal y: Bit; for k in 0..2 { y = clk; } }", "E0335", &["`y`", "`Top`"]);
    // §5.2.6: placements in a loop hand `y[0]` and `y[1]`; `y[2]` and `y[3]` defined here are clean, `y[1]` is E0220
    let handed = |extra: &str| format!("{CELL}module Top(in clk: Bit) {{ signal y: [Bit; 4]; for k in 0..2 {{ let c = Cell(clk, y[k]); }} y[3] = clk; y[2] = clk; {extra} }}");
    CleanElaboration::elaborates(&handed(""));
    Refusals::assert_one(&handed("y[1] = clk;"), "E0220", &["`y[1]`", "`Top`"]);
    // §5.2: a definition in a loop and a commit of another element compose; of the same element they are E0221
    let committed = |element: &str| format!("module Top(in clk: Bit) {{ signal y: [Bit; 2] = [false; 2]; for k in 0..1 {{ y[k] = clk; }} }}\ndigital for Top {{ on clk.rise() {{ {element} <- true; }} }}");
    CleanElaboration::elaborates(&committed("y[1]"));
    Refusals::assert_one(&committed("y[0]"), "E0221", &["`y[0]`", "`Top`"]);
    // §8.2.21, §8.2.24: an initial value beside a definition in an arm not taken stays the carrier's value (clean); in the
    // taken arm it is E0338 at the instance, and with no initial value an untaken definition leaves `y` undriven (E0187)
    let arm = |mode: u32, init: &str| format!("module Top(in clk: Bit) {{ mode: usize = {mode}; signal y: Bit{init}; if mode > 1 {{ y = clk; }} }}");
    CleanElaboration::elaborates(&arm(0, " = false"));
    Refusals::assert_one(&arm(2, " = false"), "E0338", &["`y`", "`Top~mode=2`"]);
    Refusals::assert_one(&arm(0, ""), "E0187", &["`y`", "`Top~mode=0`"]);
}

#[test]
fn a_run_time_element_read_in_a_definition_is_one_read_of_the_array() {
    // §5.1.8, ABI §7.1: `q = mem[at]` over 65 536 carriers is one read of `mem` at a run-time element (the array's view),
    // not one constant read per element: the drive's value holds no array literal, and the elaboration takes well under a
    // second for any length
    let src = "module Top(in at: Bit<u16>) { signal mem: [Bit<u8>; 65536] = [7; 65536]; signal q: Bit<u8>; q = mem[at]; }";
    let started = std::time::Instant::now();
    let ir = SourceElaboration::ir(src, "Top");
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "elaborated in {:?}", started.elapsed());
    let printed = ir.print_structural();
    let drive = printed.lines().find(|line| line.trim_start().starts_with("drive q")).expect("the drive of q");
    assert_eq!(drive.trim(), "drive q = mem[at]", "one read at the run-time element");
}

#[test]
fn a_loop_of_definitions_through_elements_is_e0339_naming_the_elements() {
    // §8.2.3: definitions that depend on each other with no reaction and no `after` between are a loop, an error through a
    // one-driver carrier, found at elaboration where elements fold (it was a bind cycle of the digital solver, after rustc,
    // naming internal functions): `b[1] = b[2] + 1; b[2] = b[1];` names both elements and the instance
    Refusals::assert_one("module Top(in clk: Bit<u8>) { signal b: [Bit<u8>; 3]; b[0] = clk; b[1] = b[2] + 1; b[2] = b[1]; }", "E0339", &["`b[1]`, `b[2]`", "`Top`"]);
    // a read at a run-time element may be the definition's own element: a loop
    Refusals::assert_one("module Top(in at: Bit<u8>) { signal b: [Bit<u8>; 3]; b[0] = at; b[1] = b[at] + 1; b[2] = 0; }", "E0339", &["`b[1]`", "`Top`"]);
    // a loop across two arrays, and one through a carrier defined in every iteration of a generation `for`
    Refusals::assert_one("module Top(in clk: Bit<u8>) { signal b: [Bit<u8>; 2]; signal c: [Bit<u8>; 2]; b[0] = clk; b[1] = c[1]; c[0] = clk; c[1] = b[1] + 1; }", "E0339", &["`b[1]`, `c[1]`"]);
    Refusals::assert_one("module Top(in clk: Bit<u8>) { signal y: Bit<u8>; for k in 0..1 { y = y + clk; } }", "E0339", &["`y`", "`Top`"]);
    // a chain through elements is no loop
    CleanElaboration::elaborates("module Top(in clk: Bit<u8>) { signal b: [Bit<u8>; 3]; b[0] = clk; b[1] = b[0] + 1; b[2] = b[1]; }");
}

#[test]
fn a_chain_of_instances_through_the_elements_of_an_array_is_no_loop() {
    // §5.1.8, §8.2.3: each element is a carrier, so an instance that reads element `k` and defines element `k + 1` depends on no
    // definition of its own, in place, through modules in between and by rows
    let not = "module Not(in a: Bit, out q: Bit) { q = !a; }\nmodule Outer(in a: Bit, out q: Bit) { let inner = Not(a, q); }\nmodule Outermost(in a: Bit, out q: Bit) { let outer = Outer(a, q); }\n\
               module Row(in a: [Bit; 2], out q: [Bit; 2]) { let low = Outer(a[1], q[0]); let high = Outer(q[0], q[1]); }\n";
    CleanElaboration::elaborates(&format!("{not}module Top(in a: Bit) {{ signal x: [Bit; 5]; x[0] = a; for k in 0..4 {{ let n = Not(x[k], x[k + 1]); }} }}"));
    CleanElaboration::elaborates(&format!("{not}module Top(in a: Bit) {{ signal x: [Bit; 3]; x[0] = a; let first = Outermost(x[0], x[1]); let second = Outermost(x[1], x[2]); }}"));
    CleanElaboration::elaborates(&format!("{not}module Top(in a: Bit) {{ signal g: [[Bit; 2]; 3]; g[0][0] = a; g[0][1] = a; for k in 0..2 {{ let r = Row(g[k], g[k + 1]); }} }}"));
    // the parent's read of an element is of that element too, and a read of the whole array is of no element that reads it
    CleanElaboration::elaborates(&format!(
        "{not}module Pick(in g: [Bit; 3], in at: Bit<u8>, out q: Bit) {{ q = g[at]; }}\n\
         module Top(in a: Bit, in at: Bit<u8>) {{ signal x: [Bit; 3]; signal y: Bit; signal z: Bit; x[0] = a; let one = Not(x[0], x[1]); let two = Not(x[1], x[2]); let pick = Pick(x, at, y); let last = Not(y, z); }}"
    ));
}

#[test]
fn a_loop_of_instances_through_the_elements_of_an_array_is_e0339_naming_the_drives() {
    // §8.2.3: the element is defined from itself through the instances between, however they are handed it
    let parts = "module Not(in a: Bit, out q: Bit) { q = !a; }\nmodule Outer(in a: Bit, out q: Bit) { let inner = Not(a, q); }\n\
                 module Pick(in g: [Bit; 3], in at: Bit<u8>, out q: Bit) { q = g[at]; }\n";
    // two elements that define each other; element 2, which reads one of them, is no part of the loop
    let ring = format!("{parts}module Top() {{ signal x: [Bit; 3]; let one = Outer(x[0], x[1]); let two = Outer(x[1], x[0]); let third = Not(x[1], x[2]); }}");
    Refusals::assert_one(&ring, "E0339", &["definitions of `Top.one.inner.q`, `Top.two.inner.q` depend"]);
    // a read at a run-time element may be of any element, and one of them is defined from what it gives
    let picked = format!(
        "{parts}module Top(in a: Bit, in at: Bit<u8>) {{ signal x: [Bit; 3]; signal y: Bit; x[0] = a; let one = Not(y, x[1]); let two = Not(a, x[2]); let pick = Pick(x, at, y); }}"
    );
    Refusals::assert_one(&picked, "E0339", &["definitions of `Top.one.q`, `Top.pick.q` depend"]);
}

#[test]
fn a_port_handed_down_stands_for_its_part_of_the_array() {
    // §8.1.10: a port is the carrier its placement connects, so what a port hands on whole is the same part, what it hands on in
    // part counts from its own first element, and a carrier read as `inst.name` is the child's
    let src = "module Leaf(in a: Bit, out q: Bit) { q = !a; }\n\
               module Middle(in a: Bit, out q: Bit) { pub let leaf = Leaf(a, q); }\n\
               module Row(out r: [Bit; 2], in a: Bit) { r[0] = a; let middle = Middle(a, r[1]); }\n\
               module Rows(out r: [Bit; 2], in a: Bit) { let row = Row(r, a); }\n\
               module Top(in a: Bit) {\n\
               signal g: [[Bit; 2]; 3] = [[false; 2]; 3];\n\
               signal seen: Bit;\n\
               let rows = Rows(g[2], a);\n\
               let middle = Middle(g[1][1], g[0][1]);\n\
               seen = middle.leaf.q;\n}";
    let ir = SourceElaboration::ir(src, "Top");
    let windows = piperine_ir::NetWindows::of(&ir);
    let window = |path: &str, carrier: &str| {
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("no instance `{path}`"));
        let at = instance.body().carriers().iter().position(|c| c.name == carrier).unwrap_or_else(|| panic!("no carrier `{carrier}` of `{path}`: {:?}", instance.body().carriers()));
        windows.window(instance, at).map(|window| (window.first, window.length))
    };
    assert_eq!(window("Top", "g"), None, "the array itself");
    assert_eq!((window("Top.rows", "r"), window("Top.rows.row", "r")), (Some((4, Some(2))), Some((4, Some(2)))), "`g[2]` is elements 4 and 5, handed on whole");
    assert_eq!((window("Top.rows.row.middle", "q"), window("Top.rows.row.middle.leaf", "q")), (Some((5, None)), Some((5, None))), "`r[1]` of `g[2]` is element 5");
    assert_eq!((window("Top.middle.leaf", "a"), window("Top.middle.leaf", "q")), (Some((3, None)), Some((1, None))), "`g[1][1]` and `g[0][1]`");
    assert_eq!(window("Top.rows.row", "a"), None, "a carrier that is no array has no part");
    let top = ir.top();
    let reached = top.body().reaches().iter().find_map(|reach| match reach.item {
        piperine_ir::ReachedItem::Carrier { carrier, .. } => windows.window(top, carrier as usize),
        piperine_ir::ReachedItem::Node { .. } => None,
    });
    assert_eq!(reached.map(|window| (window.first, window.length)), Some((1, None)), "`middle.leaf.q` is `g[0][1]`");
}

#[test]
fn an_array_expression_at_an_in_port_defines_each_element_of_a_carrier_of_the_parent() {
    // §8.1.12, §1.5.9: a range of elements is the array of their values, an expression: the port is given an array of carriers of the
    // parent, one definition for each element, each reading the element it is
    let parts = "module Pair(in r: [Bit; 2], out q: Bit) { q = r[0]; }\n";
    for given in ["x[1..3]", "[x[1], x[2]]"] {
        let ir = SourceElaboration::ir(&format!("{parts}module Top(in x: [Bit; 4]) {{ signal u: Bit; let pair = Pair({given}, u); }}"), "Top");
        let printed = ir.print_structural();
        let drives: Vec<&str> = printed.lines().map(str::trim).filter(|line| line.starts_with("drive pair.r")).collect();
        assert_eq!(drives, ["drive pair.r[0] = x[1u64]", "drive pair.r[1] = x[2u64]"], "{given}\n{printed}");
    }
    // an array no form takes apart is computed for each element, in a definition and at a port, and so is what an `if` or `match` asks
    let pick = "fn with_inverse(a: bool) -> [bool; 2] { [a, !a] }\n";
    for given in ["with_inverse(x[0])", "match x[0] { true => [x[1], x[2]], _ => with_inverse(x[3]) }", "{ let w = [x[0], !x[1], x[2]]; w[1..3] }"] {
        let ir = SourceElaboration::ir(&format!("{pick}{parts}module Top(in x: [Bit; 4]) {{ signal u: Bit; signal y: [Bit; 2]; y = {given}; let pair = Pair({given}, u); }}"), "Top");
        let printed = ir.print_structural();
        for place in ["y[0]", "y[1]", "pair.r[0]", "pair.r[1]"] {
            assert_eq!(printed.lines().filter(|line| line.trim_start().starts_with(&format!("drive {place} = "))).count(), 1, "{place} of {given}\n{printed}");
        }
    }
    // an `out` port takes a carrier, and a range of them is none (§8.1.11); a range of another length does not fit the port
    let fill = "module Fill(out r: [Bit; 2]) { r[0] = true; r[1] = false; }\n";
    let codes = |src: &str| ElaborationRefusals::of(src).into_iter().map(|(code, _)| code).collect::<Vec<_>>();
    assert_eq!(codes(&format!("{fill}module Top() {{ signal x: [Bit; 4] = [false; 4]; let fill = Fill(x[1..3]); }}")), ["E0314"]);
    assert_eq!(codes(&format!("{parts}module Top(in x: [Bit; 4]) {{ signal u: Bit; let pair = Pair(x[0..3], u); }}")), ["E0337"]);
    // a node port and a port of a resolved nature take no expression (§8.1.12)
    let wire = "nature AndWire;\nimpl Discrete<bool> for AndWire {}\nimpl Resolve<bool, bool> for AndWire { fn resolve<const N: usize>(drives: [bool; N]) -> bool { drives.iter().all(|d| d) } }\n";
    let refused = [
        "module Two(b: [AndWire; 2]) { }\nmodule Top() { signal b: [AndWire; 4]; let two = Two(b[1..3]); }",
        "module One(b: AndWire) { }\nmodule Top() { signal x: Bit = true; let one = One(!x); }",
    ];
    for text in refused {
        assert_eq!(codes(&format!("{wire}{text}")), ["E0315"], "{text}");
    }
    // a range of resolved carriers is read as values where values go; each is a carrier of its own, printed by its quoted name
    let read = SourceElaboration::ir(&format!("{wire}{parts}module Top(b: [AndWire; 4]) {{ signal u: Bit; signal y: [Bit; 2]; y = b[1..3]; let pair = Pair(b[1..3], u); }}"), "Top").print_structural();
    for drive in ["drive y[0] = \"b[1]\"", "drive y[1] = \"b[2]\"", "drive pair.r[0] = \"b[1]\"", "drive pair.r[1] = \"b[2]\""] {
        assert!(read.lines().any(|line| line.trim() == drive), "{drive}\n{read}");
    }
}

#[test]
fn a_range_of_elements_is_no_place() {
    // §1.5.9: a range index is the array of the values it covers and no place, so nothing writes one, wherever the range stands in
    // the place and whether the array is of carriers or a value one carrier holds; a carrier method finds no carrier there
    let refused = |src: &str| ElaborationRefusals::of(src);
    let signals = "struct Lane { out valid: Bit }\nmodule Top() { signal c: Bit = false; signal x: [Bit; 4] = [false; 4]; signal g: [[Bit; 2]; 4] = [[false; 2]; 4]; signal w: Bit<[bool; 4]> = [false; 4]; signal lanes: [Lane; 4];";
    for (place, value) in [("x[1..3]", "[true, true]"), ("x[..]", "[true; 4]"), ("g[1..3][0]", "[true, true]"), ("g[1][0..2]", "[true, true]"), ("w[1..=2]", "[true, true]"), ("lanes[0..2].valid", "[true, true]")] {
        for (way, text) in [("definition", format!("{signals} {place} = {value}; }}")), ("commit", format!("{signals} }}\ndigital for Top {{ on c.rise() {{ {place} <- {value}; }} }}"))] {
            let found = refused(&text);
            let wanted = format!("the target of a {way} is a range of elements, and a range index is not a place (§1.5.9): write each element it covers");
            assert!(found.contains(&("E0222".to_string(), wanted)), "{place}, {way}: {found:?}");
            assert!(found.iter().all(|(code, _)| code != "P0004" && code != "E0188"), "{place}, {way}: {found:?}");
        }
    }
    let through_a_let = refused(&format!("{signals} }}\ndigital for Top {{ on c.rise() {{ let r = x; r[1..3] <- [true, true]; }} }}"));
    assert!(through_a_let.iter().any(|(code, message)| code == "E0222" && message.contains("is not a place")), "{through_a_let:?}");
    let head = refused("module Top() { signal x: [Bit; 4] = [false; 4]; }\ndigital for Top { on x[1..3].changed() { } }");
    assert_eq!(head.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{head:?}");
}

#[test]
fn a_range_of_nodes_names_no_nodes() {
    // §1.5.9, §8.1.11: a range is an array of values, and a node has none: a port of nodes takes nodes by name or in `[a, b]`, and
    // no probe reads one through a range
    let parts = "module Pair(p: [Electrical; 2]) { }\nmodule One(p: Electrical) { }\n";
    let codes = |body: &str| ElaborationRefusals::of(&format!("{parts}module Top() {{ signal n: [Electrical; 4]; {body} }}")).into_iter().map(|(code, _)| code).collect::<Vec<_>>();
    assert_eq!(codes("let pair = Pair(n[1..3]);"), ["E0315"]);
    assert_eq!(codes("let one = One(n[1..3][0]);"), ["E0180"]);
    assert_eq!(codes("let r = n[1..3];"), ["E0180"]);
    assert_eq!(codes("let pair = Pair([n[1], n[2]]);"), Vec::<String>::new());
}

#[test]
fn an_analog_function_reads_the_carrier_an_element_of_an_array_is_given_to() {
    // §5.1.8, §3.3.6: a cell whose `analog` behavior reads its gate, given `gates[1]` of an array of carriers, elaborates: the
    // gate is a read of the cell's pin, which the placement binds to element 1 of the one carrier `gates` (no diagnostic, one
    // carrier of four elements, the cell's analog function reading it)
    let src = "module Cell(in gate: Bit, p: Electrical) { }\nanalog for Cell { i(p, gnd) +> v(p) / (if gate { 1k } else { 2k }) - 1m; }\nmodule Top() { signal gates: [Bit; 4] = [false, true, false, true]; signal a: Electrical; let c = Cell(gates[1], a); }";
    let ir = SourceElaboration::ir(src, "Top");
    let read = Read { ir: &ir };
    let carriers = read.carriers("Top");
    assert_eq!(carriers.iter().filter(|(name, count, _, _)| name == "gates" && *count == Some(4)).count(), 1, "one carrier of four elements: {carriers:?}");
}

#[test]
fn a_run_time_index_among_more_than_4096_elements_of_a_value_is_refused() {
    // §12.1.7: a commit at a run-time index is one commit of each position it may name; past 4096 of them it is refused by name
    let source = |length: u32| {
        format!(
            "module M(in clk: Bit, out v: Bit<[u8; {length}]> = [0; {length}]) {{ signal k: Bit<u32> = 0; }}\n\
             digital for M {{ on clk.rise() {{ v[k as usize] <- 7; }} }}\n\
             module Top() {{ signal clk: Bit = false; signal v: Bit<[u8; {length}]>; let m = M(clk, v); }}"
        )
    };
    SourceElaboration::ir(&source(4096), "Top");
    let refused = SourceElaboration::run(&source(4097), "Top").expect_err("4097 positions");
    assert_eq!(SourceElaboration::codes(&refused), ["P0001"]);
    assert!(refused[0].diagnostic.message.contains("4097 elements"), "{refused:?}");
}

#[test]
fn a_loop_of_definitions_is_judged_for_each_field_of_a_struct() {
    // §8.2.3 (question 4): `st.m = st.n + 1; st.n = x;` is a chain, whatever the order it is written in, through nested fields, elements of
    // an array value and elements of an array of carriers
    let module = |body: &str| format!("#[derive(Repr)] struct S {{ n: u8, m: u8 }}\n#[derive(Repr)] struct Outer {{ low: S, high: S }}\nmodule Sink(in s: Bit<S>, out q: Bit<u8>) {{ q = s.n; }}\nmodule Top(in x: Bit<u8>) {{ {body} }}\n");
    for chain in [
        "signal st: Bit<S>; st.m = st.n + 1; st.n = x;",
        "signal st: Bit<S>; st.n = x; st.m = st.n + 1;",
        "signal o: Bit<Outer>; o.high.n = o.low.m; o.low.m = o.low.n; o.low.n = x; o.high.m = x;",
        "signal o: Bit<Outer>; o.high = o.low; o.low.m = o.low.n; o.low.n = x;",
        "signal w: Bit<[u8; 3]>; w[0] = x; w[1] = w[0] + 1; w[2] = w[1] + 1;",
        "signal st: [Bit<S>; 2]; st[0].n = x; st[0].m = st[1].n; st[1].n = st[0].n; st[1].m = st[0].m;",
        "signal st: Bit<S>; signal y: Bit<u8>; st.n = x; y = st.n; st.m = y;",
        // two fields that no definition names keep what the carrier starts at, each read on its own
        "signal t: Bit<[u8; 4]> = [7; 4]; t[0] = x;",
        "signal t: Bit<[u8; 4]> = [7; 4]; signal y: Bit<[u8; 4]>; t[0] = x; t[1] = t[0] + t[2] + t[3]; y = t;",
        "signal o: [Bit<Outer>; 2] = [Outer { low: S { n: 1, m: 2 }, high: S { n: 3, m: 4 } }; 2]; o[0].low.n = x; o[1].low = o[0].high;",
    ] {
        CleanElaboration::elaborates(&module(chain));
    }
    // a field that depends on itself, and a read of the whole value, are loops still, named by field
    Refusals::assert_one(&module("signal st: Bit<S>; st.m = st.n; st.n = st.m;"), "E0339", &["`st.m`, `st.n`", "`Top`"]);
    Refusals::assert_one(&module("signal st: Bit<S>; st.n = x; st.m = st.m + 1;"), "E0339", &["`st.m`", "`Top`"]);
    Refusals::assert_one(&module("signal o: Bit<Outer>; o.high = o.low; o.low.m = o.high.n; o.low.n = x;"), "E0339", &["`o.high`, `o.low.m`"]);
    Refusals::assert_one(&module("fn sum(s: S) -> u8 { s.n + s.m }\nsignal st: Bit<S>; st.n = x; st.m = sum(st);").replace("module Top(in x: Bit<u8>) { fn sum(s: S) -> u8 { s.n + s.m }", "fn sum(s: S) -> u8 { s.n + s.m }\nmodule Top(in x: Bit<u8>) {"), "E0339", &["`st.m`"]);
    // a connection reads the whole value (§8.2.3)
    Refusals::assert_one(&module("signal st: Bit<S>; signal y: Bit<u8>; st.n = x; st.m = y; let sink = Sink(st, y);"), "E0339", &["`Top.sink.q`, `Top.st`"]);
}
