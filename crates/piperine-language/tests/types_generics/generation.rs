//! Scope: the checker's generation (part III §8.2.7, §8.2.23, §8.2.24): the range or condition of a
//! generation `for`/`if` is a const expression (`E0340`), a param inside generation is `E0322`, and an item declared in a
//! generation `for` has the array type of its element, one level per `for` around it, indexed by ordinal.


use piperine_language::pom::{DeclarationKind, Design};
use piperine_language::types::Types;
use piperine_language_fixtures::generic_sources::GenericSources;

/// The types the check gives the items a generation declares.
struct GeneratedTypes;

impl GeneratedTypes {
    /// The codes and messages of the whole-model check of `src` that writes generation.
    fn pairs(src: &str) -> Vec<(String, String)> {
        GenericSources::standard_found(src).iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }

    /// The type the check gives the binding `name` of `src` after the natures, as the checker writes it.
    fn local(src: &str, name: &str) -> String {
        let design = Design::builder().source("top.msl", format!("{}{src}", GenericSources::HEAD)).build();
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
        let binding = GenericSources::binding(&design, name);
        types.local(binding).map_or_else(|| "?".to_string(), |ty| ty.name(&design))
    }

    /// The type the check gives the carrier or node array `name` of `Top` in `src`.
    fn carrier(src: &str, name: &str) -> String {
        let design = Design::builder().source("top.msl", format!("{}{src}", GenericSources::HEAD)).build();
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
        let decl = (0..design.declaration_count()).map(|i| piperine_language::pom::DeclarationId(i as u32)).find(|d| matches!(design.declaration_data(*d).kind, DeclarationKind::Signal(_)) && design.declaration_data(*d).name.as_ref().is_some_and(|n| n.text == name)).expect("a signal of that name");
        types.carrier(decl).map_or_else(|| "?".to_string(), |ty| ty.name(&design))
    }
}

/// The resistor every source places.
const PARTS: &str = "module Resistor(p: E, n: E) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";

#[test]
fn generated_items_are_typed_as_arrays_by_ordinal() {
    // §8.2.23: one array level per generation `for`, the element type inside; an `if` adds no level. A generated carrier is
    // judged like any (§3.3.4): `flag` has its initial value, so the source holds no other error
    let one = format!("{PARTS}module Top() {{\n  signal a: E;\n  signal b: E;\n  for k in 0..3 {{ let rk = Resistor(a, b) {{ r: 1k }}; }}\n}}\n");
    assert_eq!(GeneratedTypes::local(&one, "rk"), "[module `Resistor`; 3]");
    let nested = format!("{PARTS}module Top() {{\n  signal a: E;\n  signal b: E;\n  for i in 0..2 {{ for j in 0..3 {{ let rk = Resistor(a, b) {{ r: 1k }}; }} }}\n}}\n");
    assert_eq!(GeneratedTypes::local(&nested, "rk"), "[[module `Resistor`; 3]; 2]");
    let values = format!("{PARTS}module Top() {{\n  signal a: E;\n  for k in 0..4 {{ let half = k * 2; signal mid: E; signal flag: Bit = false; let rk = Resistor(a, mid) {{ r: 1k }}; }}\n}}\n");
    assert_eq!(GeneratedTypes::local(&values, "half"), "[i32; 4]");
    assert_eq!(GeneratedTypes::carrier(&values, "mid"), "[node of nature E; 4]");
    assert_eq!(GeneratedTypes::carrier(&values, "flag"), "[Bit<bool>; 4]");
    let arm = format!("{PARTS}module Top() {{\n  signal a: E;\n  for k in 0..2 {{ if k == 0 {{ let rk = Resistor(a, gnd) {{ r: 1k }}; }} else {{ let rl = Resistor(a, gnd) {{ r: 2k }}; }} }}\n}}\n");
    assert_eq!(GeneratedTypes::pairs(&arm), vec![], "an item of an `if` arm is typed whatever the arm");
    // the element is what the iteration reads: a node of the loop is read as one node, outside as the array
    let reads = format!("{PARTS}module Top() {{\n  signal a: E;\n  for k in 0..3 {{ signal mid: E; let rk = Resistor(a, mid) {{ r: 1k }}; let sk = Resistor(mid, gnd) {{ r: 1k }}; }}\n}}\n");
    assert_eq!(GeneratedTypes::pairs(&reads), vec![], "{:?}", GeneratedTypes::pairs(&reads));
}

#[test]
fn a_generation_range_that_is_not_const_is_e0340() {
    // §8.2.7: a signal, a port or a probe in the range or the condition
    let range = format!("{PARTS}module Top() {{\n  signal a: E;\n  signal count: E;\n  for k in 0..count {{ let rk = Resistor(a, gnd) {{ r: 1k }}; }}\n}}\n");
    let found = GeneratedTypes::pairs(&range);
    assert!(found.iter().any(|(code, message)| code == "E0340" && message.contains("`count`")), "{found:?}");
    let condition = format!("{PARTS}module Top() {{\n  signal a: E;\n  if v(a) > 0.5 {{ let rk = Resistor(a, gnd) {{ r: 1k }}; }}\n}}\n");
    assert!(GeneratedTypes::pairs(&condition).iter().any(|(code, _)| code == "E0340"), "{:?}", GeneratedTypes::pairs(&condition));
    let clean = format!("{PARTS}module Top() {{\n  size: usize = 3;\n  signal a: E;\n  for k in 0..size {{ let rk = Resistor(a, gnd) {{ r: 1k }}; }}\n  if size > 2 {{ let rg = Resistor(a, gnd) {{ r: 1k }}; }}\n}}\n");
    assert_eq!(GeneratedTypes::pairs(&clean), vec![], "a param is a const expression");
}

#[test]
fn a_signal_whose_type_reads_the_index_of_its_loop_is_refused_naming_why() {
    // §8.2.23: what a loop declares is an array, whose elements have one type; the index is named whether the type reads it in a width, a
    // length, an argument of a struct or of a bundle, by its name, through a `let` or from a loop further out
    let items = "#[derive(Repr)] struct Word<const N: usize> { bits: [bool; N] }\nstruct Lane<const N: usize> { in data: Bit<UInt<N>> = 0 }\n";
    let top = |body: &str| format!("{items}module Top() {{ {body} }}\n");
    for written in [
        "for i in 1..3 { signal s: Bit<UInt<{ i }>> = 0; }",
        "for i in 1..3 { signal s: [Bit; i] = [false; i]; }",
        "for i in 1..3 { signal s: [E; i]; }",
        "for i in 1..3 { signal s: Bit<Word<{ i }>> = Word { bits: [false; i] }; }",
        "for i in 1..3 { signal s: Lane<{ i }>; }",
        "for i in 1..3 { let n = i + 1; signal s: Bit<UInt<{ n }>> = 0; }",
        "for i in 1..3 { for j in 0..2 { signal s: Bit<UInt<{ i }>> = 0; } }",
    ] {
        let found = GeneratedTypes::pairs(&top(written));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0188"], "{written}: {found:?}");
        assert!(found[0].1.contains("the type of `s` reads `i`") && found[0].1.contains("an array, whose elements have one type"), "{written}: {found:?}");
    }
    // one type for every iteration: a number, a param of the module, and what another loop declared, read whole
    for clean in [
        "for i in 1..3 { signal s: Bit<u8> = i as u8; }",
        "n: usize = 3; for i in 1..3 { signal s: [Bit<UInt<{ n }>>; n] = [0; n]; }",
        "for i in 1..3 { let half = 4; signal s: [Bit; half] = [false; half]; }",
        "for i in 0..2 { let width = i + 2; } for j in 0..2 { signal s: Bit<UInt<{ width[1] }>> = 0; }",
    ] {
        assert_eq!(GeneratedTypes::pairs(&top(clean)), vec![], "{clean}");
    }
}

#[test]
fn a_let_of_a_loop_is_read_before_the_loop_in_the_source() {
    // §8.2: the items of a body appear in any order, a `let` inside a generation among them, which is an array outside its loop (§8.2.23)
    for clean in [
        "signal s: Bit<UInt<{ w[1] }>> = 0; for i in 0..2 { let w = i + 2; }",
        "let t = w[1]; for i in 0..2 { let w = i + 2; }",
        "signal s: Bit<UInt<{ w[1][0] }>> = 0; for i in 0..2 { for j in 0..2 { let w = i + j + 1; } }",
    ] {
        assert_eq!(GeneratedTypes::pairs(&format!("module Top() {{ {clean} }}\n")), vec![], "{clean}");
    }
    // a range that is refused is refused once, whoever reads it first
    let found = GeneratedTypes::pairs("module Top() { signal count: Bit<u8> = 2; let t = w[1]; for i in 0..count { let w = i; } }\n");
    assert_eq!(found.iter().filter(|(code, _)| code == "E0340").count(), 1, "{found:?}");
}

#[test]
fn a_param_inside_generation_is_e0322() {
    // §8.1.20: params are declared at the top level of the body
    let src = format!("{PARTS}module Top() {{\n  signal a: E;\n  for k in 0..2 {{ extra: f64 = 1.0; let rk = Resistor(a, gnd) {{ r: 1k }}; }}\n}}\n");
    let found = GeneratedTypes::pairs(&src);
    assert!(found.iter().any(|(code, message)| code == "E0322" && message.contains("extra")), "{found:?}");
}

#[test]
fn generation_in_a_digital_block_is_typed_per_iteration() {
    // GN-19 AC 1 (§12.1.14): one reaction per iteration, `k` a constant of the range's integer type, the event over the element of
    // an array of carriers; a range that reads a carrier is `E0340`
    let src = "module Top() {\n  signal lines: [Bit; 3] = [false; 3];\n  signal hits: [Bit<u8>; 3] = [0; 3];\n}\ndigital for Top {\n  for k in 0..3 { on lines[k].rise() { hits[k] <- (k as u8) + 1; } }\n}\n";
    assert_eq!(GeneratedTypes::pairs(src), vec![], "{:?}", GeneratedTypes::pairs(src));
    let nested = "module Top() {\n  signal lines: [Bit; 2] = [false; 2];\n  count: usize = 2;\n}\ndigital for Top {\n  for k in 0..count { if k == 0 { on lines[k].rise() { } } else { on lines[k].fall() { } } }\n}\n";
    assert_eq!(GeneratedTypes::pairs(nested), vec![], "{:?}", GeneratedTypes::pairs(nested));
    let runtime = "module Top() {\n  signal lines: [Bit; 2] = [false; 2];\n  signal count: Bit<u8> = 2;\n}\ndigital for Top {\n  for k in 0..count { on lines[k].rise() { } }\n}\n";
    assert!(GeneratedTypes::pairs(runtime).iter().any(|(code, message)| code == "E0340" && message.contains("`count`")), "{:?}", GeneratedTypes::pairs(runtime));
}
