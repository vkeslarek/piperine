//! Scope: the forms the `Value` family of the refusal table held (spec-closure): what the specification accepts elaborates, and
//! what it forbids has the code of its rule, never `P0001`.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// The sources of the family's rows.
struct ValueRows;

impl ValueRows {
    /// A `Top` with a node `a`, the items `items` before it and `body` as its `analog` block.
    fn analog(items: &str, body: &str) -> String {
        format!("{items}\nmodule Top() {{ signal a: Electrical; }}\nanalog for Top {{ {body} v(a, gnd) +> 1.0; }}")
    }

    /// Elaborating `Top` of `src` is refused with the one code `code`, whose message holds each of `named`.
    fn refused(src: &str, code: &str, named: &[&str]) {
        let found = ElaborationRefusals::of(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}\n{found:?}");
        for text in named {
            assert!(found[0].1.contains(text), "`{text}` is named: {}", found[0].1);
        }
    }

    /// Every one of `sources` elaborates.
    fn run(sources: &[&str]) {
        for src in sources {
            assert_eq!(ElaborationRefusals::of(src), [], "{src}");
        }
    }
}

#[test]
fn control_forms_run_or_have_their_codes() {
    // §1.7, §1.8.6: a `let` takes every irrefutable pattern, and a `match` covers every value with the arms that have no guard
    for body in [
        "let _ = 1.0;",
        "let x @ (y, z) = (1.0, 2.0);",
        "let (first, ..) = (1.0, 2.0, 3.0);",
        "let One::A = One::A;",
        "let x = match v(a) > 0.0 { true => 1.0, false => 3.0, _ if v(a) < 2.0 => 2.0 };",
        "let f = |(x, y): (f64, f64)| x + y; let z = f((1.0, 2.0));",
        "let f = |x @ (_, y): (f64, f64)| x.0 + y; let z = f((1.0, 2.0));",
    ] {
        ValueRows::run(&[&ValueRows::analog("enum One { A }", body)]);
    }
    // §1.7.5, §1.6.11: a pattern takes a value, and one a value may miss binds none
    ValueRows::refused(&ValueRows::analog("", "let (x, y);"), "E0183", &[]);
    ValueRows::refused(&ValueRows::analog("", "let f = |Some(x): f64?| x; let z = f(Some(1.0));"), "E0184", &[]);
    // the argument of an event binds its locals in the table of the definitions (§13 rule 4)
    let timed = "module Top() { signal s: Bit<u8> = 0; }\ndigital for Top { on at({ let t = 1n; t = t + 2n; t }) { s <- 1; } }";
    let ir = SourceElaboration::ir(timed, "Top");
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of Top");
    assert_eq!(top.drive_locals().iter().map(|local| local.name.as_str()).collect::<Vec<_>>(), ["t"]);
    assert!(top.locals().is_empty(), "the `analog` block has no local");
}

#[test]
fn syntax_forms_run_or_have_their_codes() {
    // §1.3.3: a struct expression names a struct or a variant, and only one of them
    ValueRows::refused(&ValueRows::analog("fn g(x: f64) -> f64 { x }", "let s = g { x: 1.0 };"), "E0186", &["fn"]);
    ValueRows::refused(&ValueRows::analog("const K: f64 = 1.0;", "let s = K { x: 1.0 };"), "E0186", &["const"]);
    // §1.5: a type and a nature are no value; a module of names and a trait name none
    ValueRows::refused(&ValueRows::analog("", "let z = u8;"), "E0180", &["`u8`"]);
    ValueRows::refused(&ValueRows::analog("enum K { A }", "let z = K;"), "E0180", &["`K`"]);
    ValueRows::refused(&ValueRows::analog("", "let z = Electrical;"), "E0180", &["`Electrical`"]);
    ValueRows::refused(&ValueRows::analog("mod k { pub const A: f64 = 1.0; }", "let z = k;"), "E0161", &["`k`"]);
    ValueRows::refused(&ValueRows::analog("trait K { fn f(self) -> f64; }", "let z = K;"), "E0161", &["`K`"]);
    // §2: the constants of `Repr` are those of a type that implements it
    ValueRows::refused(&ValueRows::analog("struct S { x: f64 }", "let z = S::WIDTH;"), "E0112", &["`Repr`"]);
    // §7 rule 3: `flip` is the view of a bundle port
    ValueRows::refused(&ValueRows::analog("", "let x: flip f64 = 1.0;"), "E0180", &["`flip`"]);
}

#[test]
fn elaboration_values_forms_run_or_have_their_codes() {
    // §1.2.13, §1.8.6: ranges and iterators are parts of values, and a `match` takes any value
    for body in [
        "let z = [0..2, 1..3];",
        "let z = ([1.0].iter(), 1.0);",
        "let z = match 0..2 { _ => 1.0 };",
        "let z = match g { _ => 1.0 };",
        "let z = match () { () => 1.0 };",
        "let x = (0..).is_empty();",
        "let r = 0..; let x = r.is_empty();",
        "let x: str = if true { \"a\" } else { \"b\" }; let y = if x == \"a\" { 1.0 } else { 2.0 };",
    ] {
        ValueRows::run(&[&ValueRows::analog("fn g(x: f64) -> f64 { x }", body)]);
    }
    // §3.1.5: hardware is aggregated by a bundle or an array of carriers, never by a tuple
    ValueRows::refused(&ValueRows::analog("", "let z = (a, 1.0);"), "E0112", &["a part of a tuple"]);
    // §1.4.7: a node holds nothing a pattern reads
    ValueRows::refused(&ValueRows::analog("", "let z = match a { _ => 1.0 };"), "E0180", &["a value to match"]);
    // §3 rule 8: the `where` of a `fn` reads no parameter
    ValueRows::refused(&ValueRows::analog("fn f(x: f64) -> f64 where x > 0.0 { x }", "let z = f(1.0);"), "E0188", &["`where`"]);
    // §8.4.1: a template is held by a field or a part, and placed from there, in place or through a `let`
    let placed = "module Cell(p: Electrical) { n: usize = 1; }\nstruct Kit { cell: Cell, gain: f64 }\nstruct Case { kit: Kit }\n\
        module Fielded(q: Electrical) { kit: Kit; let c = (kit.cell)(q); }\nmodule Named(q: Electrical) { kit: Kit; let t = kit.cell; let c = t(q); }\n\
        module Paired(q: Electrical) { pair: (Cell, f64); let c = (pair.0)(q); }\nmodule PairedNamed(q: Electrical) { pair: (Cell, f64); let t = pair.0; let c = t(q); }\n\
        module Listed(q: Electrical) { cells: [Cell; 2]; let c = (cells[1])(q); }\nmodule ListedNamed(q: Electrical) { cells: [Cell; 2]; let t = cells[1]; let c = t(q); }\n\
        module Deep(q: Electrical) { case: Case; let c = (case.kit.cell)(q); }\nmodule DeepNamed(q: Electrical) { case: Case; let k = case.kit; let c = (k.cell)(q); }\n\
        module Top() { signal x: Electrical; let a = Fielded(x) { kit: Kit { cell: Cell { n: 2 }, gain: 1.0 } }; let b = Named(x) { kit: Kit { cell: Cell { n: 3 }, gain: 1.0 } };\n\
        let c = Paired(x) { pair: (Cell { n: 4 }, 1.0) }; let d = PairedNamed(x) { pair: (Cell { n: 5 }, 1.0) };\n\
        let e = Listed(x) { cells: [Cell { n: 6 }, Cell { n: 7 }] }; let f = ListedNamed(x) { cells: [Cell { n: 6 }, Cell { n: 8 }] };\n\
        let g = Deep(x) { case: Case { kit: Kit { cell: Cell { n: 9 }, gain: 1.0 } } }; let h = DeepNamed(x) { case: Case { kit: Kit { cell: Cell { n: 10 }, gain: 1.0 } } }; }";
    let ir = SourceElaboration::ir(placed, "Top");
    for (path, value) in [("Top.a.c", "2"), ("Top.b.c", "3"), ("Top.c.c", "4"), ("Top.d.c", "5"), ("Top.e.c", "7"), ("Top.f.c", "8"), ("Top.g.c", "9"), ("Top.h.c", "10")] {
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("no instance `{path}`"));
        assert_eq!(instance.params().first().map(|held| held.to_string()).as_deref(), Some(value), "{path}");
    }
}

#[test]
fn types_forms_run_or_have_their_codes() {
    // §1.2.13, §13 rule 8: ranges and events are parts of a type (an array of carriers as a parameter runs in `piperine-parity`,
    // `source_values/fixes.rs`)
    for items in [
        "fn f(e: [Range<i32>; 2]) -> f64 { 1.0 }",
        "struct P { x: Range<i32> }\nfn f(p: P) -> f64 { 1.0 }",
        "struct P { x: Event }\nfn f(p: P) -> f64 { 1.0 }",
        "enum Zero { }\nfn f(o: Zero) -> f64 { 1.0 }",
    ] {
        ValueRows::run(&[&ValueRows::analog(items, "let h = f;")]);
    }
    // §3.1.5: a tuple holds no reference; §3.8.5: a plain type takes no argument; §3.4.1: a type names a type
    ValueRows::refused(&ValueRows::analog("fn f(p: (Bit, f64)) -> f64 { 1.0 }", "let h = f;"), "E0112", &["a part of a tuple"]);
    ValueRows::refused(&ValueRows::analog("struct P { x: f64 }\nfn f(p: P<4>) -> f64 { p.x }", "let h = f;"), "E0187", &["`P`"]);
    ValueRows::refused(&ValueRows::analog("const K: f64 = 1.0;\nfn f(x: K) -> f64 { 1.0 }", "let h = f;"), "E0161", &["`K`"]);
    ValueRows::refused(&ValueRows::analog("fn g(x: f64) -> f64 { x }\nfn f(x: g) -> f64 { 1.0 }", "let h = f;"), "E0161", &["`g`"]);
    ValueRows::refused(&ValueRows::analog("mod k { pub const A: f64 = 1.0; }\nfn f(x: k) -> f64 { 1.0 }", "let h = f;"), "E0161", &["`k`"]);
    // H.9: `Range` takes the type of its elements; §1.4.4: `..` alone gives none
    ValueRows::refused(&ValueRows::analog("", "let x: Range<i32, i32> = 0..2;"), "E0187", &["`Range`"]);
    ValueRows::refused(&ValueRows::analog("", "let x = ..;"), "E0181", &[]);
}

#[test]
fn places_forms_run_or_have_their_codes() {
    // §1.5.12: a local, its fields and its elements are places, a loop variable one of its pass; every type is assigned
    for items in [
        "fn f() -> f64 { let x = 1.0; (x) = 3.0; x }",
        "fn f() -> f64 { let (x, y) = (1.0, 2.0); x = 3.0; x + y }",
        "fn f() -> f64 { let x = 0..2; x = 1..3; 1.0 }",
        "fn f() -> f64 { let x = \"a\"; x = \"b\"; 1.0 }",
        "fn f() -> f64 { let x = (); x = (); 1.0 }",
        "fn f() -> f64 { let x = [1.0, 2.0]; x[1] = 3.0; let p = (1.0, [2.0]); p.1[0] = 4.0; x[1] + p.1[0] }",
        "fn f() -> f64 { let s = 0; for k in 0..2 { k += 1; s += k; } s as f64 }",
    ] {
        ValueRows::run(&[&ValueRows::analog(items, "let z = f();")]);
    }
    ValueRows::run(&[&ValueRows::analog("", "for k in 0..2 { k += 1; i(gnd, a) +> k as f64; }").replace("v(a, gnd) +> 1.0;", "i(a, gnd) +> v(a);")]);
    // anything else is `E0183`
    for (items, body) in [
        ("fn g(x: f64) -> f64 { x }", "g(1.0) = 2.0;"),
        ("const K: f64 = 1.0;", "K = 2.0;"),
        ("fn f(x: f64) -> f64 { x = 2.0; x }", "let z = f(1.0);"),
        ("", "let x = [1.0, 2.0, 3.0]; x[0..2] = [3.0, 4.0];"),
    ] {
        ValueRows::refused(&ValueRows::analog(items, body), "E0183", &[]);
    }
    // §1.3.4: a field the type has not
    ValueRows::refused(&ValueRows::analog("", "let x = 1.0; x.foo = 2.0;"), "E0186", &["`foo`"]);
}

#[test]
fn named_forms_run_or_have_their_codes() {
    // H.8: any two values compare whose type implements the trait, and the core gives none to a node, a template or a range
    ValueRows::run(&[&ValueRows::analog("", "let z = \"a\" == \"b\";")]);
    for body in ["let z = a == a;", "let z = M == M;", "let z = (0..2) == (0..2);"] {
        ValueRows::refused(&ValueRows::analog("module M(p: Electrical) { }", body), "E0180", &["`PartialEq`"]);
    }
    // §1.3.3, §1.3.6: a value with named fields is built by a struct expression, and the name of one with fields is no value
    ValueRows::refused(&ValueRows::analog("struct P { x: f64 }", "let z = P(1.0);"), "E0186", &["fields"]);
    ValueRows::refused(&ValueRows::analog("struct P { x: f64 }", "let z = P;"), "E0186", &["has fields"]);
    // §1.5: what is indexed is an array, and a method is one of the type
    ValueRows::refused(&ValueRows::analog("", "let x = (1.0, 2.0); let y = x[0];"), "E0180", &["an array"]);
    ValueRows::refused(&ValueRows::analog("", "let z = 1.0.foo();"), "E0161", &["`foo`"]);
    ValueRows::refused(&ValueRows::analog("", "let z = a.foo();"), "E0161", &["`foo`"]);
    // §5.1.11: the `where` of a param is a `bool`
    ValueRows::refused("module M(a: Electrical) { r: f64 = 1.0 where r; }\nmodule Top() { signal a: Electrical; let m = M(a); }", "E0318", &["`bool`"]);
}

#[test]
fn ref04_ac1_row_value_family_names_form_spec_makes() {
    // REF-04 AC 1: one form per sub-family that runs, and one the specification forbids, with its code
    for (sub_family, items, runs, forbidden, code) in [
        ("syntax", "struct P { x: f64 }", "let s = P { x: 1.0 };", "let s = f64;", "E0180"),
        ("control", "", "let _ = 1.0;", "break;", "E0185"),
        ("elaboration values", "", "let z = [0..2, 1..3];", "let z = (a, 1.0);", "E0112"),
        ("types", "struct P { x: Range<i32> }", "let z = P { x: 0..2 };", "let z: P<4> = P { x: 0..2 };", "E0187"),
        ("places", "const K: f64 = 1.0;", "let x = [1.0]; x[0] = K;", "K = 2.0;", "E0183"),
        ("named", "struct P(f64);", "let z = P(1.0);", "let z = P;", "E0186"),
    ] {
        assert_eq!(ElaborationRefusals::of(&ValueRows::analog(items, runs)), [], "{sub_family}");
        ValueRows::refused(&ValueRows::analog(items, forbidden), code, &[]);
    }
}
