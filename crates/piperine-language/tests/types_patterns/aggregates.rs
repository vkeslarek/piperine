//! Aggregate types in `piperine_language::types` (docs/spec Part I §1.2 to §1.6, §1.3, §2): structs, tuples, arrays, slices and borrows as value types,
//! struct and tuple expressions, payload enums with `#[repr]` and discriminants, indexing and
//! slicing, and the codes of their errors. Each test states the rule it proves; every source is a
//! design of `Top` over an empty standard library.



use piperine_language::types::{GenericValue, Nominal, CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

#[test]
fn every_struct_form_is_a_value_type() {
    // §1.3.1: a struct has named fields, positional fields or none, and each declaration is a type
    // of its own; §1.2.4 and §1.2.5 add tuples and arrays. A function takes each as a value.
    let items = "struct Named { x: f64, y: u8 }\nstruct Pair(f64, bool);\nstruct Marker;\n\
                 fn f(a: Named, b: Pair, c: Marker, d: (f64, u8), e: [f64; 3], i: (u8,), j: [[bool; 2]; 4]) -> f64 { 1.0 }";
    let src = CheckedSource::source(items, "let h = f;");
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "a"), CheckedType::structure(CheckedSource::type_declaration(&src, "Named")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "b"), CheckedType::structure(CheckedSource::type_declaration(&src, "Pair")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "c"), CheckedType::structure(CheckedSource::type_declaration(&src, "Marker")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "d"), CheckedType::Tuple(vec![CheckedType::F64, CheckedType::UnsignedInteger(8)]));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "e"), CheckedType::array(CheckedType::F64, 3), "§1.2.5: the length is part of the type");
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "i"), CheckedType::Tuple(vec![CheckedType::UnsignedInteger(8)]), "a tuple of one field is written `(T,)`");
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "j"), CheckedType::array(CheckedType::array(CheckedType::Bool, 2), 4));
    // §1.3.1: two structs with the same fields are different types, and a length folds from a `const`
    let src = CheckedSource::source("struct A { x: f64 }\nstruct B { x: f64 }\nconst N: usize = 2 + 1;\nfn f(a: A, v: [u8; N]) {}", "let h = f;");
    assert_ne!(CheckedSource::binding_or_parameter_type(&src, "a"), CheckedType::structure(CheckedSource::type_declaration(&src, "B")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "v"), CheckedType::array(CheckedType::UnsignedInteger(8), 3));
    // §1.4.8: tuples and arrays are equal by their parts, structs by their declaration
    CheckedSource::assert_clean(&CheckedSource::source("fn same(a: (f64, [u8; 2])) -> (f64, [u8; 2]) { a }", "let h = same;"));
    // §3.8: a generic struct is written with its arguments, and the type holds them (generics T17, which
    // replaces the `P0001` this line pinned)
    let src = CheckedSource::source("struct G<T> { t: f64 }\nfn f(g: G<f64>) {}", "let h = f;");
    let generic = CheckedType::Struct(Nominal { declaration: CheckedSource::type_declaration(&src, "G"), arguments: vec![GenericValue::Type(CheckedType::F64)] });
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "g"), generic);
    // §1.2.5: the length of an array type is a constant
    CheckedSource::assert_refused(&CheckedSource::source("const F: f64 = 1.0;\nfn f(v: [u8; F]) {}", "let h = f;"), "E0188", "constant");
}

#[test]
fn a_self_containing_type_is_e0186() {
    // §1.3.8: a type contains no copy of itself, directly or through structs, tuples, arrays and Option.
    for items in [
        "struct A { a: A }\nfn f(x: A) {}",
        "struct B { c: C }\nstruct C { b: B }\nfn f(x: B) {}",
        "struct D { d: Option<D> }\nfn f(x: D) {}",
        "struct E { e: [E; 2] }\nfn f(x: E) {}",
        "struct F { e: (u8, F) }\nfn f(x: F) {}",
    ] {
        let found = CheckedSource::outcome(&CheckedSource::source(items, "let h = f;"));
        assert!(found.iter().any(|(code, message)| code == "E0186" && message.contains("contains itself")), "{items}: {found:?}");
    }
    // §1.3.2: the field names of a struct are distinct
    CheckedSource::assert_refused(&CheckedSource::source("struct H { x: f64, x: u8 }\nfn f(a: H) {}", "let h = f;"), "E0186", "declared twice");
}

#[test]
fn struct_expressions_and_field_reads_type_check() {
    // §1.3.3: named fields in any order, shorthand, a tuple struct built by a call, a unit struct by
    // its name; §1.3.4: `s.x`, `t.0` and nested reads .
    let items = "struct P { x: f64, y: u8 }\nstruct Pair(f64, bool);\nstruct Marker;\nstruct Line { from: P, to: P }";
    let body = "let y: u8 = 3; \
                let p = P { y, x: 1.0 }; \
                let q = Pair(2.0, true); \
                let m = Marker; \
                let l = Line { from: P { x: 0.0, y: 1 }, to: p }; \
                let a: f64 = p.x; let b: u8 = l.to.y; let c: bool = q.1; let d: f64 = q.0;";
    let src = CheckedSource::source(items, body);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "p"), CheckedType::structure(CheckedSource::type_declaration(&src, "P")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "q"), CheckedType::structure(CheckedSource::type_declaration(&src, "Pair")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "m"), CheckedType::structure(CheckedSource::type_declaration(&src, "Marker")));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "a"), CheckedType::F64);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "b"), CheckedType::UnsignedInteger(8), "nested reads give the innermost field");
    // a tuple field of a tuple value
    assert_eq!(CheckedSource::binding_or_parameter_type(&CheckedSource::source("", "let t = (1.0, (2u8, true)); let u = t.1.0; let v = t.1.1;"), "u"), CheckedType::UnsignedInteger(8));
}

#[test]
fn a_bad_struct_expression_is_e0186_naming_the_field() {
    // §1.3.3: every field exactly once; §1.3.4: a field access the type does not have.
    let items = "struct P { x: f64, y: f64 }";
    CheckedSource::assert_refused(&CheckedSource::source(items, "let p = P { x: 1.0 };"), "E0186", "`y`");
    CheckedSource::assert_refused(&CheckedSource::source(items, "let p = P { x: 1.0, y: 2.0, x: 3.0 };"), "E0186", "`x` is named twice");
    // an unknown field of a struct literal is found where names resolve (the pom classifier)
    assert_eq!(PomSource::codes(&PomSource::with_traits(&CheckedSource::source(items, "let p = P { x: 1.0, y: 2.0, z: 3.0 };"))), ["E0186"]);
    CheckedSource::assert_refused(&CheckedSource::source(items, "let p = P { x: 1.0, y: 2.0 }; let z = p.z;"), "E0186", "no field `z`");
    CheckedSource::assert_refused(&CheckedSource::source("", "let t = (1.0, 2.0); let z = t.2;"), "E0186", "no field `2`");
    // a field is checked against its type
    CheckedSource::assert_refused(&CheckedSource::source(items, "let p = P { x: true, y: 2.0 };"), "E0180", "expected `f64`, found `bool`");
}

#[test]
fn struct_update_syntax_is_a_parse_error() {
    // §1.3.3 and B.3.7: there is no form that copies the remaining fields from another value (D3).
    let src = CheckedSource::source("struct P { x: f64, y: f64 }", "let a = P { x: 1.0, y: 2.0 }; let b = P { x: 3.0, ..a };");
    let design = PomSource::with_traits(&src);
    assert!(!design.diagnostics().is_empty(), "`..base` must not parse");
}

#[test]
fn tuples_and_tuple_patterns_type_check() {
    // §1.2.4 and §1.6.5: a tuple is built, returned, passed and nested anywhere a value is, and a
    // tuple pattern binds each field in a `let`, a `match`, an `if let` and a closure parameter.
    let items = "fn swap(p: (f64, u8)) -> (u8, f64) { let (a, b) = p; (b, a) }\n\
                 fn first(p: ((u8, bool), f64)) -> u8 { let ((n, _), _) = p; n }";
    let body = "let t = swap((1.0, 2)); let n: u8 = t.0; \
                let (x, y) = (1.0, true); \
                let u = match t { (0, f) => f, (_, f) => f + 1.0 }; \
                let w = first(((1, false), 0.5)); \
                let one = (3u8,); let z = one.0;";
    let src = CheckedSource::source(items, body);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "t"), CheckedType::Tuple(vec![CheckedType::UnsignedInteger(8), CheckedType::F64]));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "x"), CheckedType::F64);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "y"), CheckedType::Bool);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "u"), CheckedType::F64);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "w"), CheckedType::UnsignedInteger(8));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "z"), CheckedType::UnsignedInteger(8));
    // §1.6.5: `..` stands for the fields between; the arity is the type's
    CheckedSource::assert_clean(&CheckedSource::source("fn f(t: (u8, u8, u8)) -> u8 { let (a, .., c) = t; a + c }", "let h = f;"));
    CheckedSource::assert_refused(&CheckedSource::source("", "let (a, b) = (1.0, 2.0, 3.0);"), "E0180", "a pattern of 3 fields");
    // §1.6.11: a refutable pattern in a `let` is E0184; §1.6.10: a name is bound once
    CheckedSource::assert_refused(&CheckedSource::source("", "let (a, 1) = (true, 2u8);"), "E0184", "irrefutable");
    CheckedSource::assert_refused(&CheckedSource::source("", "let (a, a) = (1.0, 2.0);"), "E0184", "bound twice");
    // an `if let` over a tuple and an exhaustive `match` over a tuple of `bool`s
    CheckedSource::assert_clean(&CheckedSource::source("", "let t = (true, 2u8); if let (true, n) = t { let m: u8 = n; } let r = match (true, false) { (true, _) => 1, (false, true) => 2, (false, false) => 3 };"));
    CheckedSource::assert_refused(&CheckedSource::source("", "let r = match (true, false) { (true, _) => 1, (false, true) => 2 };"), "E0184", "(false, false)");
}

#[test]
fn payload_enums_build_and_match() {
    // §1.3.5 and §1.3.6: a variant has no field, positional fields or named fields, and is built by its
    // name, a call or a struct expression; the arms bind the fields and join the exhaustiveness of §1.8.6.
    let items = "#[derive(Repr, PartialEq)]\nenum Tx { Idle, Data(u8), Frame { n: u3, last: bool } }\n\
                 fn size(t: Tx) -> u8 { match t { Tx::Idle => 0, Tx::Data(b) => b, Tx::Frame { n, last: true } => n as u8, Tx::Frame { n, .. } => 1 } }";
    let src = CheckedSource::source(items, "let va = Tx::Idle; let vb = Tx::Data(3); let vc = Tx::Frame { n: 2, last: false }; let s = size(vc);");
    for name in ["va", "vb", "vc"] {
        assert_eq!(CheckedSource::binding_or_parameter_type(&src, name), CheckedType::enumeration(CheckedSource::type_declaration(&src, "Tx")), "{name}");
    }
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "s"), CheckedType::UnsignedInteger(8));
    // §1.8.6: a variant left out is named, with its fields as wildcards
    let missing = "#[derive(Repr)]\nenum Tx { Idle, Data(u8) }\nfn f(t: Tx) -> u8 { match t { Tx::Idle => 0 } }";
    CheckedSource::assert_refused(&CheckedSource::source(missing, "let h = f;"), "E0184", "Tx::Data(0..=255)");
    // `Option` of an aggregate behaves as an enum with a payload
    CheckedSource::assert_clean(&CheckedSource::source("struct P { x: f64 }\nfn f(o: Option<P>) -> f64 { match o { Some(P { x }) => x, None => 0.0 } }", "let h = f;"));
    // a fieldless enum converts to an integer (its discriminant), a payload enum does not
    CheckedSource::assert_clean(&CheckedSource::source("#[derive(Repr)]\nenum M { A, B }\nfn f(m: M) -> u8 { m as u8 }", "let h = f;"));
    // a variant with fields used as a bare name needs its fields
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(Repr)]\nenum Tx { Idle, Data(u8) }", "let t = Tx::Data;"), "E0186", "has fields");
    // a field the variant lacks, and a payload that does not contain the enum (§1.3.8)
    assert_eq!(PomSource::codes(&PomSource::with_traits(&CheckedSource::source("#[derive(Repr)]\nenum Tx { Idle, Frame { n: u3 } }", "let t = Tx::Frame { m: 1 };"))), ["E0186"]);
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(Repr)]\nenum L { Nil, Cons(u8, L) }\nfn f(l: L) {}", "let h = f;"), "E0186", "contains itself");
}

#[test]
fn a_discriminant_that_does_not_fit_or_repeats_is_e0111() {
    // §1.3.7 and §2 rule 5: explicit discriminants count from 0 in order unless written, must fit the
    // levels of `#[repr(uN)]` (without it the tag holds the largest) and are never repeated.
    let clean = "#[derive(Repr)]\n#[repr(u8)]\nenum Op { Add = 0, Sub = 1, Mul = 0x80 }\nfn f(o: Op) -> u8 { o as u8 }";
    CheckedSource::assert_clean(&CheckedSource::source(clean, "let h = f;"));
    let narrow = "#[derive(Repr)]\n#[repr(u2)]\nenum Op { A = 0, B = 4 }\nfn f(o: Op) {}";
    CheckedSource::assert_refused(&CheckedSource::source(narrow, "let h = f;"), "E0111", "does not fit");
    let repeated = "#[derive(Repr)]\n#[repr(u8)]\nenum Op { A = 1, B = 1 }\nfn f(o: Op) {}";
    CheckedSource::assert_refused(&CheckedSource::source(repeated, "let h = f;"), "E0111", "`B` has the discriminant 1");
    // an implicit discriminant is the one before plus one: `B = 0` then `C` is 1 again
    let implicit = "#[derive(Repr)]\n#[repr(u8)]\nenum Op { A = 1, B = 0, C }\nfn f(o: Op) {}";
    CheckedSource::assert_refused(&CheckedSource::source(implicit, "let h = f;"), "E0111", "`C` has the discriminant 1");
    // re-pinned by T257 (EVAL-04 AC 4, CD-48): a discriminant is sparse or negative only under `#[repr(uN)]`, so without it `B = 2`
    // after `A` (the discriminants are 0 and 2, not 0 and 1) is `E0111`, where it widened the tag to two levels and fitted before
    let tag = "#[derive(Repr)]\nenum Op { A, B = 2 }\nfn f(o: Op) {}";
    CheckedSource::assert_refused(&CheckedSource::source(tag, "let h = f;"), "E0111", "`B` is sparse");
    // §1.3.7: a discriminant only where no variant has a field
    let fields = "#[derive(Repr)]\nenum Op { A = 0, B(u8) }\nfn f(o: Op) {}";
    CheckedSource::assert_refused(&CheckedSource::source(fields, "let h = f;"), "E0186", "has a discriminant");
    // §1.3.2: variant names are distinct
    let twice = "#[derive(Repr)]\nenum Op { A, A }\nfn f(o: Op) {}";
    CheckedSource::assert_refused(&CheckedSource::source(twice, "let h = f;"), "E0186", "declared twice");
    // a one-variant enum has a tag of no levels, its only discriminant is 0
    CheckedSource::assert_clean(&CheckedSource::source("#[derive(Repr)]\nenum One { Only }\nfn f(o: One) {}", "let h = f;"));
}

#[test]
fn arrays_and_indexing_type_check() {
    // §1.2.5: `[a, b, c]` has one element type, `[x; N]` repeats a value, `e[i]` takes any integer
    // type, an element is assigned, arrays nest; §1.6.7: array patterns. A range index is an array of
    // its own (`types_value_semantics.rs`).
    let items = "fn pick(a: [[u8; 2]; 2]) -> u8 { a[1][0] }";
    let body = "let arr = [1.0, 2.0, 3.0]; let r = [0u8; 4]; let i: u16 = 2; let x = arr[i]; let y: f64 = arr[0]; \
                let m = [[1u8, 2], [3, 4]]; m[1][0] = 9; let p = pick(m);";
    let src = CheckedSource::source(items, body);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "arr"), CheckedType::array(CheckedType::F64, 3));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "r"), CheckedType::array(CheckedType::UnsignedInteger(8), 4));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "x"), CheckedType::F64);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "m"), CheckedType::array(CheckedType::array(CheckedType::UnsignedInteger(8), 2), 2));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "p"), CheckedType::UnsignedInteger(8));
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = [1.0, true];"), "E0180", "expected `f64`, found `bool`");
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = [1.0, 2.0]; let x = a[1.5];"), "E0180", "an integer type");
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = 3.0; let x = a[0];"), "E0180", "an array");
    // an empty array has no element type of its own (§1.4.4), unless the position gives one
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = [];"), "E0181", "element type");
    CheckedSource::assert_clean(&CheckedSource::source("", "let a: [u8; 0] = [];"));
    CheckedSource::assert_clean(&CheckedSource::source("fn f(a: [u8; 4]) -> u8 { let [x, .., z] = a; let [h, rest @ ..] = a; x + z + h + rest[0] }", "let h = f;"));
    CheckedSource::assert_refused(&CheckedSource::source("fn f(a: [u8; 2]) { let [x, y, z] = a; }", "let h = f;"), "E0180", "a pattern of 2 elements");
    CheckedSource::assert_clean(&CheckedSource::source("fn f(a: [bool; 2]) -> u8 { match a { [true, _] => 1, [false, true] => 2, [false, false] => 3 } }", "let h = f;"));
}

#[test]
fn a_non_constant_array_length_is_refused_naming_it() {
    // §1.2.5: `N` of `[x; N]` is a const expression, an array length of row 1 of T1 (Appendix B.2.1)
    // re-pinned: an integer that does not fold is `E0188` there, as it is for the length of an array type; what is no integer is a
    // mismatch that names the length
    CheckedSource::assert_refused(&CheckedSource::source("", "let n: u8 = 3; let a = [0u8; n];"), "E0188", "`n`");
    CheckedSource::assert_refused(&CheckedSource::source("const F: f64 = 2.0;", "let a = [0u8; F];"), "E0180", "`F`");
    // a `const` folds, and so does arithmetic of constants
    CheckedSource::assert_clean(&CheckedSource::source("const N: usize = 2;", "let a = [0u8; N * 2 + 1];"));
}


#[test]
fn derived_traits_give_comparison_and_default() {
    // CV-12 AC 1, H.8 rules 2 to 4: a derived `PartialEq` gives `==` and `!=`, `PartialOrd` gives the
    // four orderings, `Default` gives `T::default()`; the built-in types implement them by rule 7
    // (tuples, arrays and `Option` per part).
    // `Key` orders by two integers: `bool` has no `PartialOrd` (H.8 rule 7), so a `bool` field breaks the ordering derive
    let items = "#[derive(PartialEq, Eq, PartialOrd, Ord)]\nstruct Key { a: u8, b: i8 }\n\
                 #[derive(PartialEq, PartialOrd)]\nstruct Pt { x: f64, y: f64 }\n\
                 #[derive(Default)]\nstruct Slot { a: Option<u8> }\n\
                 #[derive(Repr, PartialEq, Eq, PartialOrd, Ord)]\nenum Mode { Off, On(u8) }";
    let body = "let k = Key { a: 1, b: 1 }; let same = k == k; let other = k != Key { a: 0, b: 0 }; let before = k < Key { a: 2, b: 0 }; \
                let p = Pt { x: 0.0, y: 0.0 }; let near = p <= Pt { x: 0.0, y: 1.0 }; let slot = Slot::default(); \
                let t = (1u8, 2.0) == (1u8, 2.0); let arr = [1u8, 2] < [1u8, 3]; let o = Some(1u8) == None; \
                let m = Mode::On(1) > Mode::Off;";
    for name in ["same", "other", "before", "near", "t", "arr", "o", "m"] {
        assert_eq!(CheckedSource::binding_or_parameter_type(&CheckedSource::source(items, body), name), CheckedType::Bool, "{name}");
    }
    let src = CheckedSource::source(items, body);
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "slot"), CheckedType::structure(CheckedSource::type_declaration(&src, "Slot")), "`T::default()` has the type `T`");
    // H.8 rule 7: the default of an `Option` is `None` (no number has a default: `types_explicit`)
    let defaults = "let a: Option<u8> = Option::<u8>::default();";
    CheckedSource::assert_clean(&CheckedSource::source("", defaults));
    // H.8 rule 7: `bool` has `PartialEq` and `Eq` by the impls of `std`, and no `PartialOrd`
    CheckedSource::assert_clean(&CheckedSource::source("#[derive(PartialEq, Eq)]\nstruct Flag { b: bool }", "let f = Flag { b: true } == Flag { b: false };"));
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(PartialEq, PartialOrd)]\nstruct Flag { b: bool }", "let f = Flag { b: true };"), "E0187", "a field of type `bool` does not implement `PartialOrd`");
}

#[test]
fn comparing_without_the_trait_is_refused_naming_it() {
    // CV-12 AC 2, D6: `==` on a type without `PartialEq` and `<` on one without `PartialOrd` are
    // refused naming the trait; a type has a trait only when it derives it (H.8 rule 7: a tuple or
    // an array, when every part has it).
    // Re-pinned (T559): the refusal is that of every operator, `P` has no `PartialEq` (H.10 rule 1).
    let plain = "struct P { x: f64 }";
    CheckedSource::assert_refused(&CheckedSource::source(plain, "let a = P { x: 1.0 } == P { x: 1.0 };"), "E0180", "has no `PartialEq`");
    CheckedSource::assert_refused(&CheckedSource::source(plain, "let a = P { x: 1.0 } != P { x: 1.0 };"), "E0180", "has no `PartialEq`");
    let eq_only = "#[derive(PartialEq)]\nstruct P { x: f64 }";
    CheckedSource::assert_refused(&CheckedSource::source(eq_only, "let a = P { x: 1.0 } < P { x: 1.0 };"), "E0180", "has no `PartialOrd`");
    CheckedSource::assert_refused(&CheckedSource::source(plain, "let a = (1.0, P { x: 1.0 }) == (1.0, P { x: 1.0 });"), "E0180", "has no `PartialEq`");
    CheckedSource::assert_refused(&CheckedSource::source(plain, "let a = [P { x: 1.0 }] == [P { x: 1.0 }];"), "E0180", "has no `PartialEq`");
    // H.8 rule 6: a derive needs the trait on every field; a float has no `Eq` (H.8 resolution)
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(PartialEq, Eq)]\nstruct P { x: f64 }", "let h = P { x: 1.0 };"), "E0187", "`Eq`");
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(PartialEq)]\nstruct Q { x: u8 }\n#[derive(PartialEq)]\nstruct P { q: Q, n: f64 }\n#[derive(Default)]\nstruct D { q: Q }", "let h = D::default();"), "E0187", "`Default`");
    // H.8 rule 3: `Ord` requires `Eq` and `PartialOrd`
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(Ord)]\nstruct P { x: u8 }", "let h = P { x: 1 };"), "E0187", "`#[derive(Ord)]` on struct `P` needs `#[derive(Eq)]`");
}

#[test]
fn a_derive_and_a_written_impl_that_do_not_hold_have_one_code() {
    // H.8 rules 2 and 3, §3.7.3: `Eq` and `PartialOrd` require `PartialEq`, `Ord` requires `Eq` and `PartialOrd`; a type that
    // leaves the required trait out is `E0187`, whether it derives the trait or writes the `impl`.
    for (name, functions) in [("Eq", ""), ("PartialOrd", "fn lt(self, other: Self) -> bool { false } fn le(self, other: Self) -> bool { false } fn gt(self, other: Self) -> bool { false } fn ge(self, other: Self) -> bool { false }"), ("Ord", "")] {
        let (_, derived) = CheckedSource::standard_body_diagnostics(&format!("#[derive({name})]\nstruct Cell {{ x: u8 }}"), "let c = Cell { x: 1 };");
        let derived = CheckedSource::codes(&derived);
        assert!(!derived.is_empty() && derived.iter().all(|code| *code == "E0187"), "derive {name}: {derived:?}");
        let (_, written) = CheckedSource::standard_body_diagnostics(&format!("struct Cell {{ x: u8 }}\nimpl {name} for Cell {{ {functions} }}"), "let c = Cell { x: 1 };");
        let written = CheckedSource::codes(&written);
        assert!(!written.is_empty() && written.iter().all(|code| *code == "E0187"), "impl {name}: {written:?}");
    }
}

#[test]
fn debug_and_hash_derives_are_accepted() {
    // CV-12 AC 3, H.8 rule 5: `Debug` and `Hash` add nothing a model calls; a float has no `Hash`
    // (H.8 resolution) and a derive on a field without the trait is refused.
    let items = "#[derive(Debug, Hash, PartialEq, Eq)]\nstruct Id { n: u8, up: bool }\n#[derive(Repr, Debug, Hash)]\nenum Edge { Rise, Fall }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = Id { n: 1, up: true }; let e = Edge::Rise;"));
    CheckedSource::assert_clean(&CheckedSource::source("#[derive(Debug)]\nstruct Pt { x: f64 }", "let p = Pt { x: 1.0 };"));
    CheckedSource::assert_refused(&CheckedSource::source("#[derive(Hash)]\nstruct Pt { x: f64 }", "let p = Pt { x: 1.0 };"), "E0187", "`Hash`");
    // an unknown derive name is E0161 at the name, and `Clone` and `Copy` are unknown names
    for name in ["Clone", "Copy", "Frobnicate"] {
        let design = PomSource::with_traits(&CheckedSource::source(&format!("#[derive({name})]\nstruct Pt {{ x: f64 }}"), "let p = Pt { x: 1.0 };"));
        assert_eq!(PomSource::codes(&design), ["E0161"], "{name}");
    }
}

#[test]
fn an_enum_deriving_default_is_refused() {
    // CV-12 AC 1, D4, H.8 rule 4: "An enum does not derive `Default`", refused naming `Default`.
    let src = CheckedSource::source("#[derive(Repr, Default)]\nenum Mode { Off, On }", "let m = Mode::Off;");
    CheckedSource::assert_refused(&src, "E0187", "`Default`");
}

#[test]
fn the_array_iterator_and_range_rows_type_check() {
    // H.5 to H.7, every row by value (§1.4.6): an array's rows read a copy of it, `iter` yields `T`,
    // `first`/`last`/`get` give `Option<T>`, `contains(x: T)`, a closure takes `T`; `for` reads an
    // array's elements, a range and an adaptor chain (§1.8.9); `rev` only where H.7 rule 3 allows.
    let body = "let a = [1u8, 2, 3]; \
                let n = a.len(); let e = a.is_empty(); let has = a.contains(2); let f = a.first(); let l = a.last(); let g = a.get(1); \
                let it = a.iter(); \
                let doubled = a.iter().map(|x| x * 2); let big = a.iter().filter(|x| x > 1); \
                let total: u8 = a.iter().fold(0, |acc, x| acc + x); let s = a.iter().sum(); let c = a.iter().count(); \
                let z = a.iter().zip(a.iter()); let en = a.iter().enumerate(); let r = a.iter().rev(); \
                let any = a.iter().any(|x| x == 3); let all = a.iter().all(|x| x > 0); \
                let inside = (0u8..4).contains(2); let inclusive = (0.0..=1.0).contains(0.5); let empty = (3u8..3).is_empty(); \
                let squares = (0u8..4).map(|k| k * k).rev(); let sum_range = (1u8..=3).sum(); \
                for x in a { let y: u8 = x; } for x in a.iter().rev() { let y: u8 = x; } for (i, x) in a.iter().enumerate() { let k: usize = i; let y: u8 = x; } \
                for x in (0u8..4).map(|k| k + 1) { let y: u8 = x; } for (p, q) in a.iter().zip(a.iter()) { let s: u8 = p + q; } for x in 0u8..3 { let y: u8 = x; }";
    let src = CheckedSource::source("", body);
    let design = CheckedSource::design_of(&src);
    let iterator = |element: CheckedType, reversible: bool| CheckedType::Iterator { element: Box::new(element), reversible };
    let expected = [
        ("n", CheckedType::UnsignedInteger(64)), ("e", CheckedType::Bool), ("has", CheckedType::Bool), ("f", CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8))), ("l", CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8))), ("g", CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8))),
        ("it", iterator(CheckedType::UnsignedInteger(8), true)), ("doubled", iterator(CheckedType::UnsignedInteger(8), true)), ("big", iterator(CheckedType::UnsignedInteger(8), false)),
        ("total", CheckedType::UnsignedInteger(8)), ("s", CheckedType::UnsignedInteger(8)), ("c", CheckedType::UnsignedInteger(64)),
        ("z", iterator(CheckedType::Tuple(vec![CheckedType::UnsignedInteger(8), CheckedType::UnsignedInteger(8)]), true)), ("en", iterator(CheckedType::Tuple(vec![CheckedType::UnsignedInteger(64), CheckedType::UnsignedInteger(8)]), true)), ("r", iterator(CheckedType::UnsignedInteger(8), true)),
        ("any", CheckedType::Bool), ("all", CheckedType::Bool), ("inside", CheckedType::Bool), ("inclusive", CheckedType::Bool), ("empty", CheckedType::Bool),
        ("squares", iterator(CheckedType::UnsignedInteger(8), true)), ("sum_range", CheckedType::UnsignedInteger(8)),
    ];
    for (name, ty) in expected {
        assert_eq!(CheckedSource::binding_or_parameter_type(&src, name), ty, "{name}");
    }
    // H.7 rule 3: `rev` is refused after `filter`, by the missing impl: `E0161`, the code of a method no impl gives (re-pinned from
    // `E0180` when question 23 amended the rule); `sum` needs `Add` and `Zero` of the element (re-pinned by T192: it was `E0180` "an
    // integer or a float element type", the rule of a row typed by its contract, and is the unsatisfied bound of `impl<T: Add +
    // Zero> Iterator<T>`, `E0187`, like every bound; `total` is annotated `u8` because `A` of `fold` is read from `init` and the type
    // expected, a literal `init` being `i32` where nothing expects another type, H.7)
    CheckedSource::assert_refused(&CheckedSource::source("", "let r = [1u8, 2].iter().filter(|x| x > 1).rev();"), "E0161", "no `impl Reversible<u8>`");
    CheckedSource::assert_refused(&CheckedSource::source("", "let s = [true, false].iter().sum();"), "E0187", "`Add`");
    // H.6 rule 3: a float range or a range without a bound is no iterator
    // a float range has no `Ord`, and with the rule of the ten rows above (a range with no integer bound is no iterator, H.6 rule 3) it
    // is `E0161` again, as it was before T680: re-pinned back from the `E0187` T680 gave it, which the open-range rule replaces
    CheckedSource::assert_refused(&CheckedSource::source("", "let m = (0.0..1.0).count();"), "E0161", "`count`");
    // H.6 rule 3, the ten iterator rows of a range alike: a range with a bound missing has none of them, `E0161`, in a body, in a
    // `const` and in a `fn`
    for range in ["(0u8..)", "(..5u8)", "(..=5u8)"] {
        for call in ["count()", "sum()", "map(|x| x)", "fold(0u8, |a, x| a + x)", "any(|x| x > 1)", "all(|x| x > 1)", "enumerate()", "zip([1u8, 2])", "filter(|x| x > 1)", "rev()"] {
            let method = call.split('(').next().unwrap_or(call);
            CheckedSource::assert_refused(&CheckedSource::source("", &format!("let m = {range}.{call};")), "E0161", method);
            CheckedSource::assert_refused(&CheckedSource::source(&format!("const K: usize = {range}.{call};"), "let k = K;"), "E0161", method);
            CheckedSource::assert_refused(&CheckedSource::source(&format!("fn f(n: u8) -> usize {{ {range}.{call} }}"), "let k = f(1);"), "E0161", method);
        }
    }
    // a closure takes the element by value: a wrong parameter use is the plain mistake (re-pinned by T559: `u8` has no `LogicalAnd`,
    // where the message named the `bool` the operator took)
    CheckedSource::assert_refused(&CheckedSource::source("", "let m = [1u8, 2].iter().map(|x| x && true);"), "E0180", "`u8` has no `LogicalAnd`");
    // `contains` is a method of `impl<T: PartialEq, const N: usize> [T; N]` (H.5): an element without `PartialEq` breaks that
    // bound (§3.8.7), the plain `E0187` of any bound
    CheckedSource::assert_refused(&CheckedSource::source("struct P { x: f64 }", "let a = [P { x: 1.0 }]; let h = a.contains(P { x: 1.0 });"), "E0187", "`PartialEq`");
}

#[test]
fn a_row_with_an_fn_bound_admits_a_closure_a_functions_name_and_a_closure_variable() {
    // §3.8.6: `F: Fn(T) -> U` admits all three, as the same bound on a user's generic function does, so `map`, `filter`, `any`
    // and the others do on an `Option`, a `bool` and an iterator. `U` is the result of whichever it is, and a function that
    // does not fit the bound is the plain mismatch.
    let items = "fn double(x: u8) -> u8 { x * 2 }\nfn wide(x: u8) -> f64 { 1.5 }\nfn small(x: u8) -> bool { x < 3 }\nfn five() -> u8 { 5 }";
    let body = "let a = [1u8, 2, 3]; let o = Some(1u8); let c = o.is_some(); let g = |x: u8| x + 1; \
                let by_name = a.iter().map(double); let by_variable = a.iter().map(g); let widened = a.iter().map(wide); \
                let kept = a.iter().filter(small); let some = a.iter().any(small); let every = a.iter().all(small); \
                let option_by_name = o.map(double); let option_by_variable = o.map(g); let chained = o.and_then(|x| Some(x)); \
                let fallback = o.unwrap_or_else(five); let then = c.then(five); let total: u8 = a.iter().fold(0, |acc, x| acc + x);";
    let src = CheckedSource::source(items, body);
    assert_eq!(CheckedSource::diagnostics(&src).iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>(), Vec::<String>::new(), "{src}");
    let design = CheckedSource::design_of(&src);
    let iterator = |element: CheckedType| CheckedType::Iterator { element: Box::new(element), reversible: true };
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "by_name"), iterator(CheckedType::UnsignedInteger(8)));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "by_variable"), iterator(CheckedType::UnsignedInteger(8)));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "widened"), iterator(CheckedType::F64));
    assert_eq!(CheckedSource::binding_or_parameter_type(&src, "option_by_name"), CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8)));
    // a function whose own type the bound `Fn(T) -> U` does not hold for is an argument that does not satisfy its bound (§3.8.6, §3.8.7)
    CheckedSource::assert_refused(&CheckedSource::source("fn text(x: f64) -> u8 { 1 }", "let a = [1u8, 2]; let m = a.iter().map(text);"), "E0187", "f64");
}

#[test]
fn a_method_outside_appendix_methods_is_e0161() {
    // H rule 1: the catalogue of arrays, ranges and iterators is closed; `clone` is no method (§1.4.6).
    for (receiver, method) in [("[1u8, 2]", "push(3)"), ("[1u8, 2]", "clone()"), ("[1u8, 2]", "sort()"), ("(0u8..3)", "len()"), ("[1u8, 2].iter()", "next()"), ("[1u8, 2].iter()", "collect()")] {
        let found = CheckedSource::outcome(&CheckedSource::source("", &format!("let v = {receiver}.{method};")));
        assert!(found.iter().any(|(code, message)| code == "E0161" && message.contains(method.split('(').next().unwrap_or(""))), "{receiver}.{method}: {found:?}");
    }
    // the element type is named in the message
    CheckedSource::assert_refused(&CheckedSource::source("", "let v = [1u8, 2].push(3);"), "E0161", "[u8; 2]");
}

#[test]
fn composite_carriers_type_check() {
    // §2 table and rules 2, 5, 6: a tuple, an array, an `Option`, a derived struct and a derived
    // payload enum have a `Repr`, so each is a carried type; `T::WIDTH` is the table's count.
    let items = "#[derive(Repr, PartialEq)]\nstruct Pair { a: u3, b: bool }\n\
                 #[derive(Repr, PartialEq)]\nenum Tx { Idle, Start, Data { n: u3 }, Stop }\n\
                 #[derive(Repr)]\n#[repr(u4)]\nenum Wide { A, B(u2, bool) }";
    for (carried, initial) in [
        ("(u8, bool)", " = (0, false)"),
        ("[u4; 3]", " = [0, 0, 0]"),
        ("Option<u8>", ""),
        ("Pair", " = Pair { a: 0, b: false }"),
        ("Tx", " = Tx::Idle"),
        ("Option<Pair>", ""),
        ("[(u2, bool); 2]", " = [(0, false), (0, false)]"),
        ("Wide", " = Wide::A"),
    ] {
        // a type with `Default` needs no initial value; the others write one (§3.3.4)
        let src = format!("{items}\nmodule Top() {{ signal s: Bit<{carried}>{initial}; }}");
        CheckedSource::assert_clean_module(&src, carried);
    }
    // WIDTH: tuple/array/Option sums by the table; `Tx` is a 2-level tag and a 3-level payload
    // (the Resolution under §2 rule 6); `Wide` is the `#[repr(u4)]` tag and its widest payload.
    let body = "let a = Pair::WIDTH; let b = Tx::WIDTH; let c = Wide::WIDTH;";
    assert_eq!(CheckedSource::widths(&CheckedSource::source(items, body)), [4, 5, 7]);
}

#[test]
fn deriving_repr_with_a_field_without_repr_is_e0110() {
    // §2 rule 3: `#[derive(Repr)]` needs every field to have a `Repr`, naming the field: a `str`, a
    // struct that does not derive it, a tuple that holds one, a variant field of an enum.
    let plain = "struct Plain { x: u8 }";
    for (items, field) in [
        ("#[derive(Repr)]\nstruct S { name: str }", "name"),
        (&format!("{plain}\n#[derive(Repr)]\nstruct S {{ inner: Plain }}"), "inner"),
        (&format!("{plain}\n#[derive(Repr)]\nstruct S {{ pair: (u8, Plain) }}"), "pair"),
        ("#[derive(Repr)]\nenum E { A, B { text: str } }", "text"),
    ] {
        let used = CheckedSource::source(&format!("{items}\nfn f(v: {}) {{}}", if items.contains("enum E") { "E" } else { "S" }), "let h = f;");
        CheckedSource::assert_refused(&used, "E0110", &format!("`{field}`"));
    }
}

#[test]
fn generic_arguments_on_a_plain_type_are_refused() {
    // A struct or an enum with no generic parameter takes no generic argument: `Pair<4>` is `E0187` (§3.8.5) naming `Pair`, never
    // read as `Pair` with the `4` silently ignored.
    for written in ["Bit<Pair<4>>", "Bit<Tx<4>>"] {
        let src = format!("#[derive(Repr, PartialEq)]\nstruct Pair {{ a: u8 }}\n#[derive(Repr, PartialEq)]\nenum Tx {{ Idle, Busy }}\nmodule Top() {{ signal s: {written}; }}");
        let found = Types::check(&CheckedSource::standard_design_of(&src), "Top").err().unwrap_or_default();
        assert!(found.iter().any(|d| d.diagnostic.code == "E0187" && d.diagnostic.message.contains("takes no generic argument")), "{written}: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    }
}

#[test]
fn an_enum_without_repr_is_a_value_but_not_a_carried_type() {
    // CV-11 AC 1 (part I section 1.3 and 2: every enum is a value type): an enum with a payload and no `Repr` is built,
    // matched, passed and returned by value; a carrier of it is `E0112`.
    let items = "enum Shape { Circle(f64), Rect { w: f64, h: f64 } }\nfn area(s: Shape) -> f64 { match s { Shape::Circle(r) => r * r, Shape::Rect { w, h } => w * h } }\nfn pick(k: u8) -> Shape { if k == 0 { Shape::Circle(1.0) } else { Shape::Rect { w: 2.0, h: 3.0 } } }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = area(Shape::Rect { w: 2.0, h: 3.0 }); let b = area(Shape::Circle(1.0)); let c = area(pick(1u8));"));
    let src = format!("{items}\nmodule Top() {{ signal s: Bit<Shape>; }}");
    let found = Types::check(&CheckedSource::standard_design_of(&src), "Top").err().unwrap_or_default();
    assert!(found.iter().any(|d| d.diagnostic.code == "E0112"), "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
}

#[test]
fn a_carried_type_without_repr_is_e0112() {
    // §2 table: a type without a `Repr` is E0112 as a carried type, whatever holds it.
    let items = "struct Plain { x: u8 }\n#[derive(Repr)]\nstruct Good { x: u8 }";
    for carried in ["Plain", "(u8, str)", "[str; 2]", "Option<Plain>", "[Plain; 2]"] {
        let src = format!("{items}\nmodule Top() {{ signal s: Bit<{carried}>; }}");
        let design = CheckedSource::standard_design_of(&src);
        let found = Types::check(&design, "Top").err().unwrap_or_default();
        assert!(found.iter().any(|d| d.diagnostic.code == "E0112"), "{carried}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    }
}

#[test]
fn composite_params_and_record_fields_type_check() {
    // CV-18 AC 1 (§8.1.15, §8.1.16): a param of struct, tuple or array type, with or without a
    // default and a `where`, is bound at a placement; CV-19 AC 1 (§19 rule 11): an `emit` field of a
    // composite type.
    let items = "#[derive(PartialEq)]\nstruct Gains { kp: f64, ki: f64 }\n\
                 module Child(o: Electrical) { \
                   gains: Gains = Gains { kp: 1.0, ki: 0.5 } where gains.kp > 0.0; \
                   taps: [f64; 3] = [0.1, 0.2, 0.3]; \
                   pair: (f64, bool); }";
    let top = "module Top() { signal n: Electrical; let c = Child(n) { gains: Gains { kp: 2.0, ki: 1.0 }, taps: [1.0, 2.0, 3.0], pair: (1.0, true) }; }";
    let design = CheckedSource::standard_design_of(&format!("{items}\n{top}"));
    if let Err(found) = Types::check(&design, "Top") {
        panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    }
    // a bound value of the wrong composite type is the plain mismatch
    let wrong = format!("{items}\nmodule Top() {{ signal n: Electrical; let c = Child(n) {{ taps: [1.0, 2.0], pair: (1.0, true) }}; }}");
    let found = Types::check(&CheckedSource::standard_design_of(&wrong), "Top").err().unwrap_or_default();
    assert!(found.iter().any(|d| d.diagnostic.code == "E0180" && d.diagnostic.message.contains("[f64; 3]")), "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    // a field of a composite type is a value of a record
    let record = "#[derive(PartialEq)]\nstruct Pt { x: f64, tag: u8 }\nmodule Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { let p = Pt { x: 1.0, tag: 2 }; emit(\"trace\", at: p, pair: (1.0, true), taps: [1u8, 2]); } }";
    let design = CheckedSource::standard_design_of(record);
    if let Err(found) = Types::check(&design, "Top") {
        panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    }
}

#[test]
fn a_param_of_the_librarys_logic_type_checks() {
    // §8.1.15: a param's type is any value type; `Logic<N>` is a library struct whose two planes have the generic width `N`, so
    // it is a plain composite like a project's struct. A default of another type is the plain mismatch
    let clean = "module Top() { pat: Logic<4> = logic(\"10xz\"); signal s: Bit<Logic<4>>; s = pat; }";
    if let Err(found) = Types::check(&CheckedSource::standard_design_of(clean), "Top") {
        panic!("{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    }
    let wrong = "module Top() { pat: Logic<4> = true; }";
    let found = Types::check(&CheckedSource::standard_design_of(wrong), "Top").err().unwrap_or_default();
    assert!(found.iter().any(|d| d.diagnostic.code == "E0180"), "{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
}

#[test]
fn two_sites_giving_a_field_two_composite_types_is_e0605() {
    // CV-19 AC 2, §19 rule 12: one field of one stream has one type in a module.
    let src = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"trace\", v: (1.0, true)); emit(\"trace\", v: [1.0, 2.0]); } }";
    let found = Types::check(&CheckedSource::standard_design_of(src), "Top").err().unwrap_or_default();
    assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0605"], "{:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert!(found[0].diagnostic.message.contains("`v`"), "{}", found[0].diagnostic.message);
}

#[test]
fn a_pattern_that_names_a_float_constant_says_which_name_is_the_constant() {
    // §1.6.2 (question 78): `inf` is a constant of the prelude, so `let inf = 3.0;` binds nothing. The message was "expected `f64`, found `f64`"
    for source in [CheckedSource::source("", "let inf = 3.0;"), CheckedSource::source("fn f(x: f64) -> f64 { match x { inf => 1.0, _ => 0.0 } }", "let y = f(1.0);"), CheckedSource::source("const LIMIT: f32 = 2.0;", "let LIMIT = true;")] {
        // over the whole library, whose prelude has `inf`
        let found = CheckedSource::standard_outcome(&source);
        let [(code, message)] = found.as_slice() else { panic!("one diagnostic of {source}: {found:?}") };
        assert!(code == "E0180" && message.contains("names a constant in scope, so it is that constant and no new name"), "{source}: {code} {message}");
    }
}
