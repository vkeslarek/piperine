//! Scope: bundle ports of a module with a result (§7 rules 7, 8 and 14, §8.3): each field is a port of its own direction, given what the
//! named bundle, the element of an array of bundles or the literal holds at it, as at a placement that keeps its body.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// Designs that place an operator with a bundle port beside the same operator with a port for each field.
struct HoistedBundles;

impl HoistedBundles {
    /// The bundles of the designs.
    const ITEMS: &str = "struct P { in a: Bit<u8>, out b: Bit<u8> }\nstruct O { i: P, in c: Bit<u8> }\nstruct N { a: Electrical, b: [Electrical; 2], in g: Bit<f64> }\n";

    /// The IR of the `Top` of `source`, over the bundles.
    fn ir(source: &str) -> String {
        SourceElaboration::ir(&format!("{}{source}", Self::ITEMS), "Top").print_structural()
    }

    /// Asserts that `bundled` and `apart`, placed by the same `top`, whose `ARGUMENTS` are `given` and `fields`, make the same IR once each
    /// field of the port of `k` in `renamed` has the name of the port that stands for it.
    fn same((bundled, given): (&str, &str), (apart, fields): (&str, &str), top: &str, renamed: &[(&str, &str)]) {
        let mut found = Self::ir(&format!("{bundled}\n{}", top.replace("ARGUMENTS", given)));
        for (field, port) in renamed {
            found = found.replace(field, port);
        }
        assert_eq!(found, Self::ir(&format!("{apart}\n{}", top.replace("ARGUMENTS", fields))), "{bundled} {given}");
    }

    /// The codes `source`, over the bundles, is refused with at elaboration.
    fn refused(source: &str) -> Vec<String> {
        SourceElaboration::codes(&SourceElaboration::run(&format!("{}{source}", Self::ITEMS), "Top").expect_err(source))
    }
}

/// `R` of a bundle, and of a port for each field of it.
const COPY: &str = "module R(p: P) -> u8 { p.b = p.a; p.a }";
/// [`COPY`] with a port for each field.
const COPY_APART: &str = "module R(in p_a: Bit<u8>, out p_b: Bit<u8>) -> u8 { p_b = p_a; p_a }";
/// The names of the fields of [`COPY`] as the ports of [`COPY_APART`].
const COPY_NAMES: [(&str, &str); 2] = [("k.p.a", "k.p_a"), ("k.p.b", "k.p_b")];

#[test]
fn a_bundle_port_of_an_operator_is_a_port_for_each_field() {
    let named = "module Top() { signal s: P; s.a = 3; let k = R(ARGUMENTS); signal q: Bit<u8>; q = k; }";
    HoistedBundles::same((COPY, "s"), (COPY_APART, "s.a, s.b"), named, &COPY_NAMES);
    let literal = "module Top() { signal x: Bit<u8> = 3; signal y: Bit<u8>; let k = R(ARGUMENTS); signal q: Bit<u8>; q = k; }";
    HoistedBundles::same((COPY, "P { a: x, b: y }"), (COPY_APART, "x, y"), literal, &COPY_NAMES);
    HoistedBundles::same((COPY, "P { b: y, a: (x) }"), (COPY_APART, "x, y"), literal, &COPY_NAMES);
    // a field is given a carrier and no expression (§7 rule 8)
    assert_eq!(HoistedBundles::refused(&format!("{COPY}\n{}", literal.replace("ARGUMENTS", "P { a: x + 1, b: y }"))), ["E0263"]);
    let element = "module Top() { signal l: [P; 2]; l[0].a = 3; l[1].a = 4; l[0].b = 5; let k = R(ARGUMENTS); signal q: Bit<u8>; q = k; }";
    HoistedBundles::same((COPY, "l[1]"), (COPY_APART, "l[1].a, l[1].b"), element, &COPY_NAMES);
}

#[test]
fn a_nested_bundle_and_an_array_of_bundles_are_ports_of_an_operator() {
    let bundled = "module R(o: O) -> u8 { o.i.b = o.i.a; o.c }";
    let apart = "module R(in o_i_a: Bit<u8>, out o_i_b: Bit<u8>, in o_c: Bit<u8>) -> u8 { o_i_b = o_i_a; o_c }";
    let names = [("k.o.i.a", "k.o_i_a"), ("k.o.i.b", "k.o_i_b"), ("k.o.c", "k.o_c")];
    let named = "module Top() { signal t: O; t.i.a = 3; t.c = 4; let k = R(ARGUMENTS); signal q: Bit<u8>; q = k; }";
    HoistedBundles::same((bundled, "t"), (apart, "t.i.a, t.i.b, t.c"), named, &names);
    HoistedBundles::same((bundled, "O { i: t.i, c: t.c }"), (apart, "t.i.a, t.i.b, t.c"), named, &names);
    HoistedBundles::same((bundled, "O { i: P { a: t.i.a, b: t.i.b }, c: t.c }"), (apart, "t.i.a, t.i.b, t.c"), named, &names);
    // the group of a nested bundle is a bundle too
    HoistedBundles::same((COPY, "t.i"), (COPY_APART, "t.i.a, t.i.b"), named, &COPY_NAMES);
    // `HoistedBundles::ir` holds the IR to its check: each element of `ps.b` is driven once
    let array = HoistedBundles::ir("module R(ps: [P; 2]) -> u8 { ps[0].b = ps[1].a; ps[1].b = ps[0].a; ps[0].a }\nmodule Top() { signal l: [P; 2]; l[0].a = 3; l[1].a = 4; let k = R(l); signal q: Bit<u8>; q = k; }");
    assert!(array.contains("k.ps.a"), "the values the caller gives are a carrier of the operator: {array}");
    assert!(!array.contains("k.ps.b"), "what the operator drives is the caller's: {array}");
}

#[test]
fn a_flipped_bundle_port_of_an_operator_drives_the_other_fields() {
    let bundled = "module R(p: flip P) -> u8 { p.a = p.b; p.b }";
    let apart = "module R(out p_a: Bit<u8>, in p_b: Bit<u8>) -> u8 { p_a = p_b; p_b }";
    HoistedBundles::same((bundled, "s"), (apart, "s.a, s.b"), "module Top() { signal s: P; s.b = 3; let k = R(ARGUMENTS); signal q: Bit<u8>; q = k; }", &COPY_NAMES);
}

#[test]
fn the_nodes_of_a_bundle_port_of_an_operator_are_the_caller_s() {
    let bundled = "module R(p: N) -> f64 { v(p.a, p.b[1]) }\nanalog for R { i(p.a, p.b[0]) +> p.g * v(p.a, p.b[1]); }";
    let apart = "module R(p_a: Electrical, p_b: [Electrical; 2], in p_g: Bit<f64>) -> f64 { v(p_a, p_b[1]) }\nanalog for R { i(p_a, p_b[0]) +> p_g * v(p_a, p_b[1]); }";
    let names = [("k.p.a", "k.p_a"), ("k.p.b", "k.p_b"), ("k.p.g", "k.p_g")];
    let top = "module Top() { signal n: N; n.g = 2.0; signal o: Electrical; let k = R(ARGUMENTS); }\nanalog for Top { i(o, gnd) +> k; }";
    HoistedBundles::same((bundled, "n"), (apart, "n.a, n.b, n.g"), top, &names);
    HoistedBundles::same((bundled, "N { a: o, b: [n.a, gnd], g: n.g }"), (apart, "o, [n.a, gnd], n.g"), top, &names);
    HoistedBundles::same((bundled, "N { a: gnd, b: n.b, g: n.g }"), (apart, "gnd, n.b, n.g"), top, &names);
}

#[test]
fn a_resolved_field_of_a_bundle_port_of_an_operator_is_the_caller_s_net() {
    let wire = "nature AndWire;\nimpl Discrete<bool> for AndWire {}\nimpl Resolve<bool, bool> for AndWire { fn resolve<const N: usize>(drives: [bool; N]) -> bool { drives.iter().all(|d| d) } }\n\
                struct W { line: AndWire, pair: [AndWire; 2] }\n";
    let bundled = format!("{wire}module R(w: W) -> bool {{ w.line = false; w.pair[1] = true; w.line }}");
    let apart = format!("{wire}module R(w_line: AndWire, w_pair: [AndWire; 2]) -> bool {{ w_line = false; w_pair[1] = true; w_line }}");
    let names = [("k.w.line", "k.w_line"), ("k.w.pair", "k.w_pair")];
    let top = "module Top() { signal n: W; signal line: AndWire; let k = R(ARGUMENTS); }";
    HoistedBundles::same((&bundled, "n"), (&apart, "n.line, n.pair"), top, &names);
    HoistedBundles::same((&bundled, "W { line: line, pair: n.pair }"), (&apart, "line, n.pair"), top, &names);
}

#[test]
fn the_ports_of_an_operator_are_held_to_the_rules_of_every_placement() {
    // §8.1.10: a length only elaboration knows, of an array of values, of carriers it drives and of an array of bundles
    for (module, held) in [
        ("module R(in a: [Bit<u8>; 3]) -> u8 { a[0] }", "signal e: [Bit<u8>; n] = [1; n];"),
        ("module R(out a: [Bit<u8>; 3]) -> u8 { a = [1, 2, 3]; 1 }", "signal e: [Bit<u8>; n];"),
        ("struct V { in a: Bit<u8> = 1 }\nmodule R(p: [V; 3]) -> u8 { p[2].a }", "signal e: [V; n];"),
        ("struct V { in a: Bit<u8> = 1 }\nmodule R(p: [V; 3]) { signal z: Bit<u8>; z = p[2].a; }", "signal e: [V; n];"),
    ] {
        assert_eq!(HoistedBundles::refused(&format!("{module}\nmodule Top() {{ n: usize = 2; {held} let k = R(e); }}")), ["E0313"], "{module}");
    }
    // §8.1.11: the direction of the port of a module only a template names
    let through = "module R(out a: Bit<u8>, in c: Bit<u8>) -> u8 { a = c; c }\nmodule Use<C: Fn(Bit<u8>, Bit<u8>) -> u8>(in i: Bit<u8>, in j: Bit<u8>) { t: C; signal q: Bit<u8>; q = t(i, j); }\n\
                   module Top() { signal i: Bit<u8> = 1; signal j: Bit<u8> = 2; let u = Use { t: R }(i, j); }";
    assert_eq!(HoistedBundles::refused(through), ["E0314"]);
}

#[test]
fn an_out_port_of_no_element_binds_nothing() {
    // §1.2.3: a length of zero is legal, written or folded, of an operator and of a module that keeps its body
    let top = |placed: &str| format!("module Top() {{ signal o: [Bit<u8>; 0]; signal c: Bit<u8> = 1; let k = {placed}; }}");
    for (module, placed) in [
        ("module R(out o: [Bit<u8>; 0], in c: Bit<u8>) -> u8 { c }", "R(o, c)"),
        ("module R<const M: usize>(out o: [Bit<u8>; M] = [1; M], in c: Bit<u8>) -> u8 { c }", "R(o, c)"),
        ("module R<const M: usize>(out o: [Bit<u8>; M] = [1; M], in c: Bit<u8>) { }", "R(o, c)"),
        ("module R(out o: [Bit<u8>; m] = [1; m], in c: Bit<u8>) { m: usize = 1; }", "R { m: 0 }(o, c)"),
    ] {
        HoistedBundles::ir(&format!("{module}\n{}", top(placed)));
    }
}
