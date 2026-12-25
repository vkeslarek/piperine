//! Scope: a model's `impl` of an operator trait for a type of its crate (docs/spec Part I §1.5, Appendix H.10): the
//! operator is the call of that `impl`'s function in a reaction, in an `analog` block and in a const context. Values from
//! source run in `piperine-api`'s `session` target and `piperine-parity`'s `source_values`.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// The items of the tests: `P` with `impl Add for P` (`10 x + rhs.x`) and `impl Mul for P` (`x * rhs.x`).
struct OperatorItems;

impl OperatorItems {
    /// The struct and its two operator impls.
    const ITEMS: &'static str = "#[derive(Repr)] struct P { x: f64 }\n\
                                 impl Add for P { fn add(self, rhs: P) -> P { P { x: self.x * 10.0 + rhs.x } } }\n\
                                 impl Mul for P { fn mul(self, rhs: P) -> P { P { x: self.x * rhs.x } } }";
}

/// A model's `impl` of an operator trait for a type of its crate: `+` and `*` on a `P` are calls of the `impl`'s `add` and `mul`
/// in a reaction and in `analog`. The IR holds the two functions of the impls, each called where its operator is written, and no
/// operator over the struct itself.
#[test]
fn name07_ac2_model_implements_operator_trait_type_crate_operator() {
    let reaction = ElaborationForms::reacting(OperatorItems::ITEMS, "let s = P { x: 1.0 } + P { x: 2.0 }; let m = P { x: 3.0 } * P { x: 4.0 }; q <- (s.x + m.x) as u8;");
    let analog = ElaborationForms::analog_calling(OperatorItems::ITEMS, "(P { x: v(a) } + P { x: 2.0 }).x + (P { x: v(a) } * P { x: 4.0 }).x");
    for source in [reaction, analog] {
        let ir = SourceElaboration::ir(&source, "Top");
        let names: Vec<String> = ir.functions().map(|f| f.name().to_string()).collect();
        assert_eq!(names, ["P.std::traits::Add.add", "P.std::traits::Mul.mul"], "{source}");
        let text = ir.print_structural();
        let body = &text[text.find("body Top").expect("the body Top")..text.find("\nfn ").expect("the functions")];
        assert!(body.contains("\"P.std::traits::Add.add\"(") && body.contains("\"P.std::traits::Mul.mul\"("), "{text}");
        assert!(!body.contains(": t0) + (") && !body.contains(": t0) * ("), "an operator over the struct itself: {text}");
    }
}

/// The constant evaluator calls a model's operator `impl`: a `const` initializer and a param default that add and multiply `P`s
/// fold to the values the `impl`s compute (`10 * 1 + 2`, `3 * 4`, `10 * 2 + 5`), never the field-wise sum or product.
#[test]
fn a_user_operator_impl_folds_in_a_const() {
    let items = format!("{}\nconst C: f64 = (P {{ x: 1.0 }} + P {{ x: 2.0 }}).x;\nconst Q: f64 = (P {{ x: 3.0 }} * P {{ x: 4.0 }}).x;", OperatorItems::ITEMS);
    let values = IrReading::param_values(&ElaborationForms::with_params(&items, "c: f64 = C; q: f64 = Q; t: f64 = (P { x: 2.0 } + P { x: 5.0 }).x;"));
    assert_eq!(values, ["12.0", "12.0", "25.0"]);
}

/// An operator of the engine written by its trait's function, by path or by the dot, is that operator (H.10 rule 5): in a reaction
/// each form lowers to the IR of the symbol, and calls no function.
#[test]
fn a_trait_function_on_a_number_lowers_as_its_operator() {
    let printed = |value: &str| SourceElaboration::ir(&ElaborationForms::reacting("", &format!("let n = 5u8; let k = 3i8; let t = true; q <- {value};")), "Top").print_structural();
    for (symbol, forms) in [
        ("n + 3u8", ["Add::add(n, 3u8)", "n.add(3u8)"]),
        ("n % 3u8", ["Rem::rem(n, 3u8)", "n.rem(3u8)"]),
        ("n ^ 3u8", ["BitXor::bitxor(n, 3u8)", "n.bitxor(3u8)"]),
        ("!n", ["Not::not(n)", "n.not()"]),
        ("-n", ["Neg::neg(n)", "n.neg()"]),
        ("(-k) as u8", ["Neg::neg(k) as u8", "k.neg() as u8"]),
        ("(n <= 3u8) as u8", ["PartialOrd::le(n, 3u8) as u8", "n.le(3u8) as u8"]),
        ("(t != false) as u8", ["PartialEq::ne(t, false) as u8", "t.ne(false) as u8"]),
    ] {
        let expected = printed(symbol);
        for form in forms {
            assert_eq!(printed(form), expected, "{form}");
        }
    }
}

/// The same call in a const context, on a text, and through a bound: a bare `T: Add` is `Add<T, T>` for the path as it is for the
/// dot, and a type that derives the trait runs the derived operator.
#[test]
fn a_trait_function_on_a_number_folds_as_its_operator() {
    let items = "#[derive(PartialEq)] struct S { a: u8 }\n\
                 fn path<T: Add>(a: T, b: T) -> T { Add::add(a, b) }\nfn dot<T: Add>(a: T, b: T) -> T { a.add(b) }\n\
                 fn same<T: PartialEq>(a: T, b: T) -> bool { PartialEq::eq(a, b) && a.eq(b) }\n\
                 trait Scale<A> { fn scaled(self, by: A) -> A; }\nimpl Scale<u8> for S { fn scaled(self, by: u8) -> u8 { self.a * by } }\n\
                 fn by_two<T: Scale<u8>>(x: T) -> u8 { Scale::scaled(x, 2u8) }\n\
                 fn opposite<T: Neg>(x: T) -> T { -x }";
    let params = "f: f64 = Add::add(1.0, 2.5); u: u8 = 250u8.add(10u8); i: i8 = Neg::neg(3i8); less: bool = PartialOrd::lt(\"a\", \"b\");\n\
                  g: u8 = path(1u8, 2u8) + dot(3u8, 4u8); s: bool = same(S { a: 1 }, S { a: 1 }); d: bool = same(S { a: 1 }, S { a: 2 }); b: u8 = by_two(S { a: 4 });\n\
                  w: u8 = opposite(1u8); v: i8 = opposite(1i8);";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, params));
    assert_eq!(values, ["3.5", "4", "-3", "true", "10", "true", "false", "8", "255", "-1"]);
}

/// An operator whose `Out` is another type meets the type expected of it with its result, never with its operand (H.10 rules 1 and 5):
/// a unary and a binary operator, a shift, a struct multiplied by a number, an operand in parentheses, and one through a bound.
#[test]
fn an_operator_with_another_out_meets_the_expected_type_with_its_result() {
    let items = "struct G { count: u8 }\n\
                 impl Neg<u8> for G { fn neg(self) -> u8 { self.count + 1 } }\nimpl Not<u8> for G { fn not(self) -> u8 { self.count + 2 } }\n\
                 impl Add<G, u8> for G { fn add(self, rhs: G) -> u8 { self.count + rhs.count } }\n\
                 impl Shl<usize, u8> for G { fn shl(self, rhs: usize) -> u8 { self.count << rhs } }\n\
                 impl Mul<u8, u8> for G { fn mul(self, rhs: u8) -> u8 { self.count * rhs } }\n\
                 fn negated<T: Neg<u8>>(x: T) -> u8 { -x }\nfn g(count: u8) -> G { G { count: count } }";
    let params = "a: u8 = -G { count: 2u8 }; b: u8 = !g(2); c: u8 = g(2) + g(3); d: u8 = g(3) << 2; e: u8 = g(3) * 4u8; f: u8 = -(g(6)) + 1; h: u8 = negated(g(8));";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, params));
    assert_eq!(values, ["3", "4", "5", "12", "12", "8", "9"]);
    let mismatched = SourceElaboration::run(&ElaborationForms::with_params(items, "a: u16 = -G { count: 2u8 };"), "Top").expect_err("`Out` is `u8`");
    assert_eq!(SourceElaboration::codes(&mismatched), ["E0180"], "{mismatched:?}");
}

/// The items of the derived comparisons: a struct, an enum with a payload, a generic struct and one whose field writes its own `eq`.
const DERIVED: &str = "#[derive(PartialEq, PartialOrd)] struct S { a: u8, b: u8 }\n#[derive(PartialEq)] enum E { A, B(u8) }\n\
                       #[derive(PartialEq)] struct W<T> { v: T }\n#[derive(PartialEq)] struct Plain { a: u8 }\nstruct Bare { a: u8 }\n\
                       struct Low { a: u8 }\nimpl PartialEq for Low { fn eq(self, other: Low) -> bool { self.a % 4 == other.a % 4 } fn ne(self, other: Low) -> bool { self.a % 4 != other.a % 4 } }\n\
                       #[derive(PartialEq)] struct Holds { low: Low }\nfn s(a: u8, b: u8) -> S { S { a: a, b: b } }\nfn holds(a: u8) -> Holds { Holds { low: Low { a: a } } }\n";

/// A comparison a type has by its derive or by its parts is called by its name as one an `impl` writes is (H.8 rules 2, 3 and 7,
/// H.10 rule 5): each form lowers to the IR of the symbol.
#[test]
fn a_derived_comparison_called_by_its_name_lowers_as_its_operator() {
    let printed = |value: &str| SourceElaboration::ir(&ElaborationForms::reacting(DERIVED, &format!("let n = 5u8; let p = s(n, 1); let r = s(1, n); let t = (n, true); let l = [n, 2]; q <- ({value}) as u8;")), "Top").print_structural();
    for (symbol, forms) in [
        ("p == r", &["p.eq(r)", "PartialEq::eq(p, r)", "S::eq(p, r)"][..]),
        ("p != r", &["p.ne(r)", "PartialEq::ne(p, r)"]),
        ("p < r", &["p.lt(r)", "PartialOrd::lt(p, r)", "S::lt(p, r)"]),
        ("t == (3u8, true)", &["t.eq((3u8, true))", "PartialEq::eq(t, (3u8, true))"]),
        ("l != [1u8, 2]", &["l.ne([1u8, 2])", "PartialEq::ne(l, [1u8, 2])"]),
    ] {
        let expected = printed(symbol);
        for form in forms {
            assert_eq!(printed(form), expected, "{form}");
        }
    }
}

/// The same calls in a const context: on an enum, an `Option`, a generic struct in a generic function and `()`, and through a field
/// that writes its own `eq`. A type without the trait has no such method, and its path is `E0187`.
#[test]
fn a_derived_comparison_called_by_its_name_folds_as_its_operator() {
    let items = format!("{DERIVED}fn wrapped<T: PartialEq>(a: T, b: T) -> bool {{ W::<T> {{ v: a }}.eq(W::<T> {{ v: b }}) }}\n");
    let params = "a: bool = s(1, 2).eq(s(1, 2)); b: bool = PartialOrd::ge(s(1, 2), s(1, 3)); c: bool = E::B(2).eq(E::B(3)); d: bool = PartialEq::ne(E::A, E::B(0));\n\
                  e: bool = Some(1u8).eq(None); f: bool = wrapped(4u8, 4u8); g: bool = ().eq(()); h: bool = holds(1).eq(holds(5)); i: bool = Holds::ne(holds(1), holds(5));";
    let values = IrReading::param_values(&ElaborationForms::with_params(&items, params));
    assert_eq!(values, ["true", "false", "false", "true", "false", "true", "true", "true", "false"]);
    for (value, code) in [
        ("Plain { a: 1 }.lt(Plain { a: 2 })", "E0161"),
        ("PartialOrd::lt(Plain { a: 1 }, Plain { a: 2 })", "E0187"),
        ("Plain::lt(Plain { a: 1 }, Plain { a: 2 })", "E0187"),
        ("(Bare { a: 1 }, 1u8).eq((Bare { a: 1 }, 1u8))", "E0161"),
        // no candidate takes the argument (§3.2.18; it was `E0180` until the decision of 2026-12-24)
        ("s(1, 2).eq(3u8)", "E0161"),
    ] {
        let found = SourceElaboration::run(&ElaborationForms::with_params(&items, &format!("x: bool = {value};")), "Top").expect_err(value);
        assert_eq!(SourceElaboration::codes(&found), [code], "{value}: {found:?}");
    }
}

/// The types whose derive stands beside an `impl` for another right operand (H.8 rules 2 and 3).
const BESIDE: &str = "#[derive(PartialEq, PartialOrd)] struct S { a: u8 }\n\
                      impl PartialEq<u8> for S { fn eq(self, other: u8) -> bool { self.a % 10 == other } fn ne(self, other: u8) -> bool { self.a % 10 != other } }\n\
                      impl PartialOrd<u8> for S { fn lt(self, other: u8) -> bool { self.a % 10 < other } fn le(self, other: u8) -> bool { self.a % 10 <= other } \
                      fn gt(self, other: u8) -> bool { self.a % 10 > other } fn ge(self, other: u8) -> bool { self.a % 10 >= other } }\n\
                      #[derive(PartialEq)] struct Holds { s: S }\nstruct Bare { a: u8 }\nimpl PartialEq<u8> for Bare { fn eq(self, other: u8) -> bool { self.a == other } fn ne(self, other: u8) -> bool { self.a != other } }\n\
                      fn s(a: u8) -> S { S { a: a } }\nfn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\n";

/// `impl PartialEq<u8> for S` beside `#[derive(PartialEq)]` hides nothing: both are candidates of `==`, of the dot and of the path, and
/// the type of the argument chooses (H.8 rule 2).
#[test]
fn a_derive_and_an_impl_for_another_right_operand_are_both_candidates() {
    for (value, wanted) in [
        ("s(13) == s(13)", "true"), ("s(13) == s(3)", "false"), ("s(13) == 3u8", "true"), ("s(13) != s(3)", "true"), ("s(13) != 3u8", "false"),
        ("s(13).eq(s(3))", "false"), ("s(13).eq(3u8)", "true"), ("PartialEq::eq(s(13), s(3))", "false"), ("PartialEq::eq(s(13), 3u8)", "true"),
        ("S::eq(s(13), s(3))", "false"), ("S::eq(s(13), 3u8)", "true"), ("s(13) < s(4)", "false"), ("s(13) < 4u8", "true"),
        ("s(13).lt(s(4))", "false"), ("s(13).lt(4u8)", "true"), ("Holds { s: s(13) } == Holds { s: s(3) }", "false"), ("same(s(13), s(13))", "true"),
    ] {
        let values = IrReading::param_values(&ElaborationForms::with_params(BESIDE, &format!("x: bool = {value};")));
        assert_eq!(values, [wanted], "{value}");
    }
}

/// Two `impl`s of one trait are told apart by the argument through the type's path as by the dot.
#[test]
fn a_path_through_the_type_chooses_between_two_impls_by_the_argument() {
    let items = "struct S { a: u8 }\nimpl PartialEq<u8> for S { fn eq(self, other: u8) -> bool { self.a == other } fn ne(self, other: u8) -> bool { self.a != other } }\n\
                 impl PartialEq<bool> for S { fn eq(self, other: bool) -> bool { other } fn ne(self, other: bool) -> bool { !other } }\n";
    let params = "x: bool = S::eq(S { a: 1 }, 2u8); y: bool = S::eq(S { a: 1 }, true); z: bool = S { a: 1 }.eq(1u8);";
    assert_eq!(IrReading::param_values(&ElaborationForms::with_params(items, params)), ["false", "true", "true"]);
}

/// Without the derive, the `impl` for `u8` alone is the comparison, and a value of the type itself is `E0180`.
#[test]
fn an_impl_for_another_right_operand_alone_takes_no_value_of_the_type() {
    // an operator is `E0180`, a method by the dot `E0161` (§3.2.18; it was `E0180` too until the decision of 2026-12-24)
    for (value, code) in [("Bare { a: 1 } == Bare { a: 1 }", "E0180"), ("s(1) == 1u16", "E0180"), ("s(1).eq(true)", "E0161")] {
        let found = SourceElaboration::run(&ElaborationForms::with_params(BESIDE, &format!("x: bool = {value};")), "Top").expect_err(value);
        assert_eq!(SourceElaboration::codes(&found), [code], "{value}: {found:?}");
    }
}

/// A blanket `impl` whose bound is a derivable trait applies where the type has the trait, by its derive and by the parts of a structural
/// type, and to no other: `N`, with no `==`, runs its own `impl`, also where the call goes through a bound.
#[test]
fn a_blanket_impl_over_a_derivable_trait_applies_where_the_type_has_it() {
    let items = "trait P { fn p(self) -> u8; }\nimpl<T: PartialEq> P for T { fn p(self) -> u8 { 1 } }\nstruct N { a: u8 }\nimpl P for N { fn p(self) -> u8 { 2 } }\n\
                 #[derive(PartialEq)] struct D { a: u8 }\nstruct U { a: u8 }\nimpl PartialEq<u8> for U { fn eq(self, other: u8) -> bool { true } fn ne(self, other: u8) -> bool { false } }\n\
                 impl P for U { fn p(self) -> u8 { 3 } }\nfn through<T: P>(t: T) -> u8 { t.p() }\n";
    let params = "a: u8 = N { a: 0 }.p(); b: u8 = through(N { a: 0 }); c: u8 = through(D { a: 0 }); d: u8 = through((D { a: 0 }, 1u8)); e: u8 = through(U { a: 0 });";
    assert_eq!(IrReading::param_values(&ElaborationForms::with_params(items, params)), ["2", "2", "1", "1", "3"]);
}
