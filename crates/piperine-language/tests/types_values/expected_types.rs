//! Expected types flow inward (§1.4.4): every expression is checked against the type its position requires, so a
//! literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self` and the argument
//! of a generic placement take their type from the position.

use piperine_language::types::Types;
use piperine_language_fixtures::checked::CheckedSource;

/// The items the cases share: a generic tuple struct, a model's own `Default`, a type with no `Default`, a module with a
/// result generic over its operand, one with an `f32` operand, and a function that takes a function value.
const ITEMS: &str = "pub struct Pair<T>(T, T);
pub struct Q(f64);
impl Default for Q { fn default() -> Q { Q(0.5) } }
pub struct Bare(f64);
module Id<T>(x: T) -> T { x }
module Use(x: f32) -> f32 { x }
fn apply(f: fn(u8) -> u8) -> u8 { f(1) }
fn id<T>(x: T) -> T { x }";

/// Reads a check of `ITEMS` and a module body over the embedded standard library.
struct ExpectedTypes;

impl ExpectedTypes {
    /// The written type of each local of `names` in the clean check of `ITEMS` and the analog body `body`.
    fn analog(body: &str, names: &[&str]) -> Vec<String> {
        let src = CheckedSource::source(ITEMS, body);
        let design = CheckedSource::standard_design_of(&src);
        CheckedSource::standard_local_types(ITEMS, body, names).iter().map(|ty| ty.name(&design)).collect()
    }

    /// The written type of each local of `names` in the clean check of `ITEMS` and the module `Top` whose body is `body`.
    fn module(body: &str, names: &[&str]) -> Vec<String> {
        let src = format!("{ITEMS}\nmodule Top() {{ {body} }}");
        let design = CheckedSource::standard_design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("expected a clean check: {:?}\n{src}", CheckedSource::messages(&found)));
        names.iter().map(|name| types.local(CheckedSource::binding(&design, name)).unwrap_or_else(|| panic!("no type for `{name}`")).name(&design)).collect()
    }

    /// The codes of checking `ITEMS` and the analog body `body`, which must not check clean.
    fn codes(body: &str) -> Vec<String> {
        CheckedSource::codes(&CheckedSource::standard_body_diagnostics(ITEMS, body).1)
    }
}

#[test]
fn call02_ac1_literal_none_closure_parameter_generic_constructor_trait() {
    // CALL-02 AC 1: each form takes its type from the position it is checked in: a literal, `None`, `[]`, `..`
    let found = ExpectedTypes::analog("let x: u8 = 3; let y: f32 = 1.5; let n: u8? = None; let e: [f64; 0] = []; let r = 2u8..5; let s = if true { r } else { .. };", &["x", "y", "n", "e", "s"]);
    assert_eq!(found, ["u8", "f32", "Option<u8>", "[f64; 0]", "Range<u8>"]);
    // a closure parameter takes the parameter type of the function value expected, so `v + 1` is a `u8`
    assert_eq!(ExpectedTypes::analog("let g: fn(u8) -> u8 = |v| v + 1; let a = apply(|w| w * 2);", &["g", "a"]), ["fn(u8) -> u8", "u8"]);
    // a generic constructor takes its arguments from the type expected: `1.5` is an `f32` there, an `f64` with none
    assert_eq!(ExpectedTypes::analog("let p: Pair<f32> = Pair(1.5, 2.5); let o = Pair(1.5, 2.5);", &["p", "o"]), ["struct `Pair<f32>`", "struct `Pair<f64>`"]);
    // a trait function with no `self` runs for the type expected: a model's own impl, and std's `Option`
    assert_eq!(ExpectedTypes::analog("let q: Q = Default::default(); let m: f64? = Default::default();", &["q", "m"]), ["struct `Q`", "Option<f64>"]);
    // with no type expected `Self` is fixed by nothing (`E0181`); a type with no impl is `E0187`
    assert_eq!(ExpectedTypes::codes("let z = Default::default();"), ["E0181"]);
    assert_eq!(ExpectedTypes::codes("let b: Bare = Default::default();"), ["E0187"]);
    // the argument of a generic placement takes the type the placement is expected to have: placed as the `f32` operand of
    // `Use`, `Id` is `Id<f32>` and `1.5` an `f32`; placed with none, an `f64`
    assert_eq!(ExpectedTypes::module("let u = Use(Id(1.5)); let w = Id(1.5);", &["u", "w"]), ["f32", "f64"]);
}

#[test]
fn a_type_generic_read_as_a_value_is_refused() {
    // §1.4.4 with §3.8: a type parameter names a type, not a value: read where a value is bound it has no value to give its
    // position, so `let y = T;` is `E0180`, for every `T`, and so is a type parameter passed as an argument
    let items = "fn tg<T>() -> f64 { let y = T; 0.0 }\nfn ta<T>(x: f64) -> f64 { ta::<T>(T) }";
    let found = CheckedSource::standard_outcome(&CheckedSource::source(items, "let a = tg::<f64>(); let b = ta::<u8>(1.0);"));
    let wanted = ("E0180".to_string(), "mismatched types: expected a value, found the type parameter `T`, which names a type".to_string());
    assert_eq!(found, [wanted.clone(), wanted]);
}

#[test]
fn call02_ac3_type_none_float_literal_fixed_only_later() {
    // §1.4.4: the type of `None`, `[]` or a float literal that only a later use fixes is `E0181`; the unsuffixed integer literal
    // and the closure parameter stay inferred from later uses
    // `None` is a variant of a generic enum like any other: its type parameter is the general `E0181` (no rule of its own, NAME-13)
    let none = "cannot infer the type parameter `T` of `Option`: no argument or expected type gives it; write it as `Option::<..>` (§3.8.7)";
    let empty = "an empty array has no element type: write the type where it is used (§1.4.4)";
    let float = "the type of `x` is fixed only by a later use, as `f32`: a float literal has its default type `f64` (write the literal where `f32` is required, or type `x`, §1.4.4)";
    for (body, code, message) in [
        ("let n = None; let m: u8? = n;", "E0181", none),
        ("let e = []; let f: [f64; 0] = e;", "E0181", empty),
        ("let x = 1.5; let y: f32 = x;", "E0181", float),
        ("let m: u8 = None;", "E0180", "mismatched types: expected `u8`, found `Option<T>`"),
    ] {
        let found = CheckedSource::messages(&CheckedSource::standard_body_diagnostics(ITEMS, body).1);
        assert_eq!(found, [(code.to_string(), message.to_string())], "{body}");
    }
    // the rule holds whatever expression carries the literals: negation, parentheses, arithmetic, the value of a block, the
    // branches of an `if` or a `match`, a generic call whose result is the type they gave, a local bound to one
    for body in [
        "let x = -1.5; let y: f32 = x;",
        "let x = (1.5 + 2.5) * 0.5; let y: f32 = x;",
        "let x = -(1.5); let y: f32 = x;",
        "let x = { 1.5 }; let y: f32 = x;",
        "let c = true; let x = if c { 1.5 } else { 2.5 }; let y: f32 = x;",
        "let c = true; let x = match c { true => 1.5, false => 2.5 }; let y: f32 = x;",
        "let x = id(1.5); let y: f32 = x;",
        "let x = 1.5; let z = x; let y: f32 = z;",
    ] {
        assert_eq!(ExpectedTypes::codes(body), ["E0181"], "{body}");
    }
    // an `f64` that a part other than a literal gives is fixed: another float type later is the mismatch `E0180`
    for body in ["let k: f64 = 2.0; let x = k + 1.5; let y: f32 = x;", "let k: f64 = 2.0; let x = id(k); let y: f32 = x;"] {
        assert_eq!(ExpectedTypes::codes(body), ["E0180"], "{body}");
    }
    assert_eq!(ExpectedTypes::analog("let x = -1.5; let y: f64 = x; let z = 2.0 * 1.5; let w: f64 = z;", &["x", "z"]), ["f64", "f64"]);
    // the integer literal and the closure parameter take the type a later use gives; a float literal used where `f64` is
    assert_eq!(ExpectedTypes::analog("let k = 3; let w: u8 = k; let x = 1.5; let y: f64 = x; let c = |p| p; let z = c(true);", &["k", "x", "z"]), ["u8", "f64", "bool"]);
}

#[test]
fn call02_ac4_written_type_let_closure_expression_s_generic() {
    // §1.2.12, §1.4.4: `_` in the type of a `let`, of a closure, or in the generic arguments of an expression is filled by the
    // type found and by inference; `_` in a signature is `E0181`
    let items = "fn id<T>(x: T) -> T { x }\nfn pair<T, U>(a: T, b: U) -> (T, U) { (a, b) }";
    let body = "let a: _ = 3u8; let b: (_, f32) = (1u16, 2.5); let c = id::<_>(1.5); let d = pair::<_, u8>(true, 4); \
                let f = |v: _, w: u8| -> _ { w }; let e = f(1.5, 7u8); let g = |x: (_, u8)| x.0; let h = g((0.5, 1u8));";
    let design = CheckedSource::standard_design_of(&CheckedSource::source(items, body));
    let found: Vec<String> = CheckedSource::standard_local_types(items, body, &["a", "b", "c", "d", "e", "h"]).iter().map(|ty| ty.name(&design)).collect();
    // a closure parameter whose type holds a `_` waits for the first call as one with no type does: `h` is the `f64` it gives
    assert_eq!(found, ["u8", "(u16, f32)", "f64", "(bool, u8)", "u8", "f64"]);
    let signature = CheckedSource::standard_outcome(&CheckedSource::source("fn bad(x: f64) -> _ { x }", "let a = bad(1.5);"));
    assert_eq!(signature, [("E0181".to_string(), "`_` in the signature of an item: an item's types are written (§1.2.12)".to_string())]);
}

#[test]
fn a_closure_typed_by_its_first_call_hides_a_function_and_names_a_second_type() {
    // §3.5.4, §1.4.4: a local closure with no parameter type hides the function of its name, and its first call types it (it
    // was read as a value first, E0181); a second call with another type is a mismatch naming the type of the argument
    let items = "pub struct W(f64);\nfn g(w: W) -> f64 { w.0 }";
    let body = "let g = |x: _| x; let h = g(0.5);";
    let design = CheckedSource::standard_design_of(&CheckedSource::source(items, body));
    let found: Vec<String> = CheckedSource::standard_local_types(items, body, &["h"]).iter().map(|ty| ty.name(&design)).collect();
    assert_eq!(found, ["f64"]);
    let second = CheckedSource::standard_outcome(&CheckedSource::source("", "let f = |x: _| x; let a = f(0.5); let b = f(1u8);"));
    assert_eq!(second, [("E0180".to_string(), "mismatched types: expected `f64`, found `u8`".to_string())]);
}

#[test]
fn a_placeholder_shape_the_value_cannot_fill_is_a_mismatch() {
    // §1.2.12, §1.4.4: a `_` inside a written shape the value does not have is a type mismatch against the shape written, `E0180`,
    // not an unfilled placeholder (`E0181`); one nothing at all gives a type stays `E0181`
    for (body, wanted) in [
        ("let z: [_; 2] = 1.5;", "mismatched types: expected `[_; N]`, found `f64`"),
        ("let z: _? = 1.5;", "mismatched types: expected `_?`, found `f64`"),
        ("let z: (_, u8) = 1.5;", "mismatched types: expected `(_, ..)`, found `f64`"),
    ] {
        let found = CheckedSource::messages(&CheckedSource::standard_body_diagnostics(ITEMS, body).1);
        assert_eq!(found, [("E0180".to_string(), wanted.to_string())], "{body}");
    }
    assert_eq!(ExpectedTypes::analog("let a: [_; 2] = [1u8, 2u8]; let b: (_, u8) = (1.5, 2u8);", &["a", "b"]), ["[u8; 2]", "(f64, u8)"]);
}
