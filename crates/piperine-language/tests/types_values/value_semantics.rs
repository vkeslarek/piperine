//! Places and copies in `piperine_language::types` (docs/spec Part I §1.5.12, §1.6.9, §1.7.5, §1.7.7, §3.1.10). Each test states the rule it proves; every source is
//! a design of `Top` over an empty standard library.



use piperine_language::pom::Design;
use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

#[test]
fn a_let_without_mut_is_assigned_with_every_operator() {
    // §1.5.12, §1.7.7 (VS-03 AC 1): a `let` with no marker is a place for `=` and every compound operator,
    // and so is a field or an element of it.
    CheckedSource::assert_clean(&CheckedSource::source("", "let x = 1.0; x = 2.0; x += 1.0; x -= 1.0; x *= 2.0; x /= 2.0;"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let n = 6u32; n %= 4; n &= 3; n |= 8; n ^= 1; n <<= 1; n >>= 1;"));
    CheckedSource::assert_clean(&CheckedSource::source("struct P { a: f64 }", "let p = P { a: 1.0 }; p.a = 2.0; p.a += 1.0;"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let t = [1.0, 2.0]; t[0] = 3.0; t[1] += 1.0;"));
}

#[test]
fn a_parameter_a_capture_and_a_body_let_are_not_places() {
    // §1.5.12, §3.1.10 (VS-03 AC 2): a parameter of a function or of a closure, a name a closure captures, a
    // body `let`, a `const`, a param, a carrier: each is `E0183`, naming the target and what it is.
    let items = "const K: f64 = 1.0;";
    let top = |body: &str| format!("{items}\nmodule Top() {{ r: f64; let w = 1.0; }}\nanalog for Top {{ {body} }}");
    CheckedSource::assert_refused(&CheckedSource::source("fn f(p: f64) -> f64 { p = 1.0; p }", "let y = f(1.0);"), "E0183", "cannot assign to `p`: it is a function parameter");
    CheckedSource::assert_refused(&CheckedSource::source("", "let f = |p: f64| { p = 1.0; p }; let y = f(1.0);"), "E0183", "cannot assign to `p`: it is a closure parameter");
    CheckedSource::assert_refused(&CheckedSource::source("", "let c = 1.0; let f = |d: f64| { c = d; d }; let y = f(2.0);"), "E0183", "cannot assign to `c`: it is a name a closure captures");
    CheckedSource::assert_refused(&top("w = 2.0;"), "E0183", "cannot assign to `w`: it is a body `let`");
    CheckedSource::assert_refused(&top("r = 2.0;"), "E0183", "cannot assign to `r`: it is a param");
    CheckedSource::assert_refused(&top("K = 2.0;"), "E0183", "cannot assign to `K`: it is a `const`");
    // a carrier, written in a reaction body (`Bit` is in the standard library): VS-03 AC 2 names it too. `self` is the
    // eighth target; it cannot be written until `generics` brings methods, and that feature proves it then.
    let carrier = "module Top(in clk: Bit, out q: Bit<bool> = false) { }\ndigital for Top { on clk.rise() { q = true; } }";
    let found = Types::check(&CheckedSource::standard_design_of(carrier), "Top").err().unwrap_or_default();
    assert!(found.iter().any(|d| d.diagnostic.code == "E0183" && d.diagnostic.message.contains("cannot assign to `q`: it is a carrier")), "{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
}

#[test]
fn a_pattern_bound_name_is_a_place() {
    // §1.6.9 (VS-03 AC 3): the names a `match` arm, an `if let`, a `while let` and a `for` bind are places.
    CheckedSource::assert_clean(&CheckedSource::source("", "let o = Some(1.0); match o { Some(v) => { v += 1.0; } None => {} }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let o = Some(1.0); if let Some(v) = o { v *= 2.0; }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let o = Some(1u32); while let Some(v) = o { v += 1; break; }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "for i in 0..3 { i += 1; }"));
}

#[test]
fn a_deferred_let_is_assigned_twice_and_never_read_first() {
    // §1.7.5 (VS-03 AC 4): `let x;` takes any number of assignments; a read before an assignment on some path
    // stays `E0183`.
    CheckedSource::assert_clean(&CheckedSource::source("", "let x; x = 1.0; x = 2.0; let y = x;"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let x: f64; while true { x = 1.0; break; }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let x: f64; let c = true; if c { x = 1.0; } else { x = 2.0; } x = 3.0; let y = x;"));
    CheckedSource::assert_refused(&CheckedSource::source("", "let x: f64; let y = x;"), "E0183", "`x` is read before it is assigned");
    CheckedSource::assert_refused(&CheckedSource::source("", "let x: f64; let c = true; if c { x = 1.0; } let y = x;"), "E0183", "`x` is read before it is assigned");
}

#[test]
fn str_is_a_value_type_in_every_position() {
    // §1.2.9 (VS-07 AC 1): `str` is the type of a parameter, a `const`, a local, the payload of an `Option`, a
    // struct field and a record field; two strings compare with `==` and `!=`; a derive of `Repr` over a `str`
    // field is `E0110`.
    CheckedSource::assert_clean(&CheckedSource::source("fn tag(name: str) -> bool { name == \"a\" }", "let t = tag(\"a\");"));
    CheckedSource::assert_clean(&CheckedSource::source("const NAME: str = \"a\";\nfn same(name: str) -> bool { name != NAME }", "let t = same(\"b\");"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let s = \"abc\"; let t = s == \"abc\"; let u = s != \"x\";"));
    CheckedSource::assert_clean(&CheckedSource::source("fn pick(name: Option<str>) -> bool { true }", "let t = pick(Some(\"a\")); let u = pick(None);"));
    CheckedSource::assert_clean(&CheckedSource::source("struct Tagged { name: str, level: f64 }", "let t = Tagged { name: \"a\", level: 1.0 }; let s = t.name == \"a\";"));
    // `emit` is a `std` function: this one is checked over the standard library
    CheckedSource::assert_standard_top_clean("module Top() { }\ndigital for Top { on at(1u) { emit(\"log\", name: \"a\", level: 1.0); } }", "Top");
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(Repr)] struct Tagged { name: str }", "let t = Tagged { name: \"a\" };"), "E0110", "the field `name` has type `str`");
}

#[test]
fn a_range_index_is_an_array_of_the_folded_length() {
    // §1.5.9 (VS-06 AC 1): `e[a..b]`, `e[a..=b]`, `e[..b]`, `e[a..]` and `e[..]` give `[T; b - a]`; a bound folds
    // through a `const` and arithmetic. The result is passed where an array of that length is wanted.
    let items = "const TAPS: [f64; 4] = [0.25, 0.5, 0.5, 0.25];\nconst LOW: usize = 1;\nfn pair(xs: [f64; 2]) -> f64 { xs[0] + xs[1] }\nfn all(xs: [f64; 4]) -> f64 { xs[0] }\nfn tail(xs: [f64; 3]) -> f64 { xs[0] }\nfn head(xs: [f64; 3]) -> f64 { xs[0] }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = pair(TAPS[1..3]); let b = pair(TAPS[LOW..=LOW + 1]); let c = all(TAPS[..]); let d = tail(TAPS[1..]); let e = head(TAPS[..3]);"));
    CheckedSource::assert_refused(&CheckedSource::source(items, "let a = pair(TAPS[1..4]);"), "E0180", "[f64; 3]");
}

#[test]
fn a_range_bound_that_is_not_const_is_e0188() {
    // §1.5.9 (VS-06 AC 2): a bound that is a local is no const expression, and the diagnostic names it.
    let items = "const TAPS: [f64; 4] = [0.25, 0.5, 0.5, 0.25];";
    CheckedSource::assert_refused(&CheckedSource::source(items, "let n = 2u8; let a = TAPS[0..n];"), "E0188", "the bound `n` of a range index");
}

#[test]
fn a_range_index_out_of_the_array_is_refused() {
    // §1.5.25 (VS-06 AC 3): a range that ends beyond the length, or starts after its end, is `E0104`.
    let items = "const TAPS: [f64; 4] = [0.25, 0.5, 0.5, 0.25];";
    CheckedSource::assert_refused(&CheckedSource::source(items, "let a = TAPS[2..5];"), "E0104", "outside an array of 4 elements");
    CheckedSource::assert_refused(&CheckedSource::source(items, "let a = TAPS[3..1];"), "E0104", "outside an array of 4 elements");
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = TAPS[4..];"));
}

#[test]
fn an_array_rest_pattern_binds_an_array() {
    // §1.6.7 (VS-06 AC 4): `name @ ..` binds `[T; N - k]`; more sub-patterns than elements is `E0180`.
    let items = "fn sum2(xs: [f64; 2]) -> f64 { xs[0] + xs[1] }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = [1.0, 2.0, 3.0, 4.0]; let [first, rest @ ..] = a; let [x, y, z] = rest; let [.., last] = a; let r = sum2([first, last]);"));
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = [1.0, 2.0, 3.0, 4.0]; let [head, mid @ .., tail] = a; let s = sum2(mid);"));
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = [1.0, 2.0]; let [p, q, r, ..] = a;"), "E0180", "a pattern of at most 2 elements");
}

#[test]
fn an_array_is_passed_as_itself() {
    // §1.2.4 (VS-06 AC 5): `fn f(xs: [f64; 3])` takes the array, with no `&`; `[x; N]` takes an `x` of any type.
    let items = "fn first(xs: [f64; 3]) -> f64 { xs[0] }\n#[derive(PartialEq)] enum Mode { Off, On }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = [1.0, 2.0, 3.0]; let b = first(a); let c = first([0.5; 3]); let m = [(1.0, true); 2];"));
    CheckedSource::assert_refused(&CheckedSource::source(items, "let a = [1.0, 2.0]; let b = first(a);"), "E0180", "[f64; 3]");
}

#[test]
fn clone_and_copy_are_e0161_with_a_help() {
    // VS-05 AC 1 (§1.4.6, H.8 rule 1): `Clone` and `Copy` are no names of the language; in a derive or a
    // bound each is `E0161` at the name, and the help says every value is copied.
    for src in [
        "#[derive(Clone)]\nstruct S { a: f64 }\nmodule Top() { }",
        "#[derive(Copy, PartialEq)]\nenum E { A, B }\nmodule Top() { }",
        "fn f<T: Clone>(x: T) -> T { x }\nmodule Top() { }",
        "fn f<T: Copy>(x: T) -> T { x }\nmodule Top() { }",
    ] {
        let design: Design = PomSource::with_traits(src);
        let found: Vec<_> = design.diagnostics().iter().filter(|d| d.diagnostic.code == "E0161").collect();
        assert_eq!(found.len(), 1, "{src}: {:?}", PomSource::codes(&design));
        let name = if src.contains("Clone") { "Clone" } else { "Copy" };
        assert!(found[0].diagnostic.message.contains(name), "{src}: {}", found[0].diagnostic.message);
        assert_eq!(found[0].diagnostic.help.as_deref(), Some("every value is copied; delete the name"), "{src}");
    }
}

#[test]
fn clone_as_a_method_is_e0161() {
    // VS-05 AC 3 (§1.4.6): a value is copied where it is used, so `clone()` names no method: `E0161` naming
    // the method and the type of the receiver.
    for (items, body, ty) in [
        ("", "let x = 1.0; let y = x.clone();", "f64"),
        ("struct S { a: f64 }", "let s = S { a: 1.0 }; let t = s.clone();", "S"),
        ("", "let a = [1.0, 2.0]; let b = a.clone();", "[f64; 2]"),
    ] {
        let src = CheckedSource::source(items, body);
        let design: Design = PomSource::with_traits(&src);
        let found = Types::check(&design, "Top").expect_err(&src);
        let found: Vec<_> = found.iter().filter(|d| d.diagnostic.code == "E0161").collect();
        assert_eq!(found.len(), 1, "{src}");
        let message = &found[0].diagnostic.message;
        assert!(message.contains("`clone`") && message.contains(ty), "{message}");
        assert_eq!(found[0].diagnostic.help.as_deref(), Some("every value is copied; delete the name"), "{src}");
    }
}

#[test]
fn a_generic_function_held_and_never_called_is_e0181() {
    // T599: nothing gives `T`: one `E0181`, at the name
    CheckedSource::assert_refused(&CheckedSource::source("fn idf<T>(x: T) -> T { x }", "let g = idf;"), "E0181", "never called");
}

#[test]
fn a_generic_function_given_to_a_method_of_an_open_literal_takes_its_arguments_from_the_bound() {
    // §1.4.4, §3.8.6: `F: Fn(T) -> U` of `map` gives `idf` its `T`, whatever the width of the literal the receiver holds is still to
    // be; one with its argument written fixes that width instead, as a function that is not generic does
    let items = "fn idf<T>(x: T) -> T { x }";
    for (value, width) in [("Some(3.0).map(idf)", 64), ("Some(3.0f32).map(idf)", 32), ("Some(3.0).map(idf::<f64>)", 64), ("Some(3.0).map(idf::<f32>)", 32)] {
        let found = CheckedSource::standard_local_types(items, &format!("let k = {value}.unwrap_or(0.0);"), &["k"]);
        assert_eq!(found.into_iter().map(Some).collect::<Vec<_>>(), [CheckedType::float(width)], "{value}");
    }
}
