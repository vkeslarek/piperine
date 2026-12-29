//! Expected types flow inward (§1.4.4): every expression is checked against the type its position requires, so a
//! literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self` and the argument
//! of a generic placement take their type from the position.

use piperine_ir::TypeConstant;
use piperine_language::types::Types;
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::IrReading;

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

/// Types that two `Lift` impls accept from, one for each float width, written `f64` first (`VV`, `TT`, `NP`, `OO`) or `f32`
/// first (`VR`, `TR`), so a pick by the order of the impls would show; the `f32` impls add `20.0`, so the value says which ran.
/// And the generic functions and methods the arguments go through, two structs with two `Shl` impls (`f64` first, `f32`
/// first), two with two impls of the trait `Tk` (`f32` first, `f64` first), one with a lone `Lift<f32>`, an `f32` function, and two traits whose `f32` and `f64` impls a bound meets.
/// And the generic structs `Gen` and `P2` with traits whose impls take some float types of their arguments: `Gb` only
/// `Gen<f32>`, `Gq` and `Gr` both `Gen<f32>` and `Gen<f64>` (in both orders), `Pv` only `P2<f64, f32>`, `Pu` `P2<f32, f32>` and
/// `P2<f64, f64>`, `Pw` `P2<f32, f32>` and `P2<f64, f32>`, each through a bound too; `Pz` and an inherent `same2` one generic
/// impl over `P2<T, T>`; `P5w` two impls of five fields (`P5<f32 ×5>`, `P5<f64, f32 ×4>`), `P5v` the mixed one alone.
const LIFTS: &str = "pub struct VV(f64);
impl Lift<f64> for VV { fn lift(x: f64) -> VV { VV(x) } }
impl Lift<f32> for VV { fn lift(x: f32) -> VV { VV(20.0 + (x as f64)) } }
fn vv(a: VV) -> f64 { a.0 }
pub struct VR(f64);
impl Lift<f32> for VR { fn lift(x: f32) -> VR { VR(20.0 + (x as f64)) } }
impl Lift<f64> for VR { fn lift(x: f64) -> VR { VR(x) } }
fn vr(a: VR) -> f64 { a.0 }
pub struct TT(f64);
impl Lift<(f64, f64)> for TT { fn lift(x: (f64, f64)) -> TT { TT(x.0) } }
impl Lift<(f32, f32)> for TT { fn lift(x: (f32, f32)) -> TT { TT(20.0 + (x.0 as f64)) } }
impl Lift<[f64; 2]> for TT { fn lift(x: [f64; 2]) -> TT { TT(x[0]) } }
impl Lift<[f32; 2]> for TT { fn lift(x: [f32; 2]) -> TT { TT(20.0 + (x[0] as f64)) } }
impl Lift<f64?> for TT { fn lift(x: f64?) -> TT { TT(x.unwrap_or(0.0)) } }
impl Lift<f32?> for TT { fn lift(x: f32?) -> TT { TT(20.0 + (x.unwrap_or(0.0) as f64)) } }
fn tt(a: TT) -> f64 { a.0 }
pub struct TR(f64);
impl Lift<(f32, f32)> for TR { fn lift(x: (f32, f32)) -> TR { TR(20.0 + (x.0 as f64)) } }
impl Lift<(f64, f64)> for TR { fn lift(x: (f64, f64)) -> TR { TR(x.0) } }
impl Lift<[f32; 2]> for TR { fn lift(x: [f32; 2]) -> TR { TR(20.0 + (x[0] as f64)) } }
impl Lift<[f64; 2]> for TR { fn lift(x: [f64; 2]) -> TR { TR(x[0]) } }
fn tr(a: TR) -> f64 { a.0 }
pub struct NP(f64);
impl Lift<(f64?, f64)> for NP { fn lift(x: (f64?, f64)) -> NP { NP(x.1) } }
impl Lift<(f32?, f32)> for NP { fn lift(x: (f32?, f32)) -> NP { NP(20.0 + (x.1 as f64)) } }
fn np(a: NP) -> f64 { a.0 }
pub struct OO(f64);
impl Lift<f64??> for OO { fn lift(x: f64??) -> OO { OO(7.0) } }
impl Lift<f32??> for OO { fn lift(x: f32??) -> OO { OO(27.0) } }
fn oo(a: OO) -> f64 { a.0 }
pub struct Hd(f64);
impl Hd { fn get<U>(self, u: U) -> U { u } fn two<U>(self, a: U, b: U) -> U { a } }
pub struct Gauge { a: f64 }
impl Shl<f64, Gauge> for Gauge { fn shl(self, x: f64) -> Gauge { Gauge { a: self.a + x } } }
impl Shl<f32, Gauge> for Gauge { fn shl(self, x: f32) -> Gauge { Gauge { a: 20.0 + self.a } } }
pub struct Gc { a: f64 }
impl Shl<f32, Gc> for Gc { fn shl(self, x: f32) -> Gc { Gc { a: 20.0 + self.a } } }
impl Shl<f64, Gc> for Gc { fn shl(self, x: f64) -> Gc { Gc { a: self.a + x } } }
pub trait Tk<T> { fn take(self, x: T) -> f64; }
pub struct SA(f64);
impl Tk<f32> for SA { fn take(self, x: f32) -> f64 { 20.0 + (x as f64) } }
impl Tk<f64> for SA { fn take(self, x: f64) -> f64 { x } }
pub struct SB(f64);
impl Tk<f64> for SB { fn take(self, x: f64) -> f64 { x } }
impl Tk<f32> for SB { fn take(self, x: f32) -> f64 { 20.0 + (x as f64) } }
pub struct W32(f64);
impl Lift<f32> for W32 { fn lift(x: f32) -> W32 { W32(x as f64) } }
fn w32(a: W32) -> f64 { a.0 }
fn q(x: f32) -> f64 { x as f64 }
pub trait Wd { fn wd(self) -> f64; }
impl Wd for f32 { fn wd(self) -> f64 { 20.0 + (self as f64) } }
impl Wd for f64 { fn wd(self) -> f64 { self } }
fn gw<T: Wd>(x: T) -> f64 { x.wd() }
pub trait Wr { fn wr(self) -> f64; }
impl Wr for f64 { fn wr(self) -> f64 { self } }
impl Wr for f32 { fn wr(self) -> f64 { 20.0 + (self as f64) } }
fn gr<T: Wr>(x: T) -> f64 { x.wr() }
fn pair<T>(a: T, b: T) -> T { a }
fn same<T>(a: T) -> T { a }
fn none<T>() -> T? { None }
fn compose<T, F: Fn(T) -> T>(f: F, x: T) -> T { f(x) }
pub struct Gen<T> { v: T }
pub trait Gb { fn gb(self) -> f64; }
impl Gb for Gen<f32> { fn gb(self) -> f64 { self.v as f64 } }
fn ggb<T: Gb>(x: T) -> f64 { x.gb() }
pub trait Gq { fn gq(self) -> f64; }
impl Gq for Gen<f32> { fn gq(self) -> f64 { 20.0 + (self.v as f64) } }
impl Gq for Gen<f64> { fn gq(self) -> f64 { self.v } }
fn ggq<T: Gq>(x: T) -> f64 { x.gq() }
pub trait Gr { fn gr(self) -> f64; }
impl Gr for Gen<f64> { fn gr(self) -> f64 { self.v } }
impl Gr for Gen<f32> { fn gr(self) -> f64 { 20.0 + (self.v as f64) } }
fn ggr<T: Gr>(x: T) -> f64 { x.gr() }
pub struct P2<A, B> { a: A, b: B }
pub trait Pv { fn pv(self) -> f64; }
impl Pv for P2<f64, f32> { fn pv(self) -> f64 { self.a + (self.b as f64) } }
pub trait Pu { fn pu(self) -> f64; }
impl Pu for P2<f32, f32> { fn pu(self) -> f64 { 20.0 + (self.a as f64) } }
impl Pu for P2<f64, f64> { fn pu(self) -> f64 { self.a } }
fn gpu<T: Pu>(x: T) -> f64 { x.pu() }
pub trait Pw { fn pw(self) -> f64; }
impl Pw for P2<f32, f32> { fn pw(self) -> f64 { 20.0 + (self.a as f64) } }
impl Pw for P2<f64, f32> { fn pw(self) -> f64 { self.a } }
fn gpw<T: Pw>(x: T) -> f64 { x.pw() }
pub trait Pz { fn pz(self) -> f64; }
impl<T> Pz for P2<T, T> { fn pz(self) -> f64 { 3.0 } }
fn gpz<T: Pz>(x: T) -> f64 { x.pz() }
impl<T> P2<T, T> { fn same2(self) -> f64 { 4.0 } }
pub struct P5<A, B, C, D, E> { a: A, b: B, c: C, d: D, e: E }
pub trait P5w { fn p5w(self) -> f64; }
impl P5w for P5<f32, f32, f32, f32, f32> { fn p5w(self) -> f64 { 20.0 + (self.a as f64) } }
impl P5w for P5<f64, f32, f32, f32, f32> { fn p5w(self) -> f64 { self.a } }
fn gp5w<T: P5w>(x: T) -> f64 { x.p5w() }
pub trait P5v { fn p5v(self) -> f64; }
impl P5v for P5<f64, f32, f32, f32, f32> { fn p5v(self) -> f64 { self.a + (self.e as f64) } }
fn gp5v<T: P5v>(x: T) -> f64 { x.p5v() }
pub struct Og<T> { v: T }
pub struct Oh<T> { lit: bool, v: T }
impl Add for Og<f32> { fn add(self, rhs: Og<f32>) -> Og<f32> { Og { v: self.v + rhs.v } } }
impl Add for Og<f64> { fn add(self, rhs: Og<f64>) -> Og<f64> { Og { v: self.v + rhs.v } } }
impl Mul<f32> for Og<f32> { fn mul(self, rhs: f32) -> Og<f32> { Og { v: self.v * rhs } } }
impl Mul<f64> for Og<f64> { fn mul(self, rhs: f64) -> Og<f64> { Og { v: self.v * rhs } } }
impl Neg for Og<f32> { fn neg(self) -> Og<f32> { Og { v: 0.0 - self.v } } }
impl Neg for Og<f64> { fn neg(self) -> Og<f64> { Og { v: 0.0 - self.v } } }
impl PartialEq for Og<f32> { fn eq(self, o: Og<f32>) -> bool { self.v == o.v } fn ne(self, o: Og<f32>) -> bool { self.v != o.v } }
impl PartialEq for Og<f64> { fn eq(self, o: Og<f64>) -> bool { self.v == o.v } fn ne(self, o: Og<f64>) -> bool { self.v != o.v } }
impl LogicalOr for Oh<f32> { fn logical_or<F: Fn() -> Oh<f32>>(self, rhs: F) -> Oh<f32> { if self.lit { self } else { rhs() } } }
impl LogicalOr for Oh<f64> { fn logical_or<F: Fn() -> Oh<f64>>(self, rhs: F) -> Oh<f64> { if self.lit { self } else { rhs() } } }
fn equal<T: PartialEq>(a: T, b: T) -> bool { a == b }
fn sum2<T: Add>(a: T, b: T) -> T { a + b }
pub struct Om { k: f64 }
impl Om { fn same<T: PartialEq>(self, a: T, b: T) -> bool { a == b } }
pub struct Ow<T> { g: T }
impl<T: PartialEq> Ow<T> { fn same(self, o: T) -> bool { self.g == o } }
pub struct Oq<T> { v: T }
impl Mul<f32> for Oq<f32> { fn mul(self, rhs: f32) -> Oq<f32> { Oq { v: self.v * rhs } } }
impl Mul<f64> for Oq<f32> { fn mul(self, rhs: f64) -> Oq<f32> { Oq { v: self.v } } }";

/// Reads the value of one expression over `LIFTS`: in a param's const evaluation and in the code of an `analog` block.
struct LiftedValues;

impl LiftedValues {
    /// The codes of checking `value` as the value of the param `k: f64` and as the initializer of a local of an `analog` block.
    fn codes(value: &str) -> [Vec<String>; 2] {
        LiftedValues::messages(value).map(|found| found.into_iter().map(|(code, _)| code).collect())
    }

    /// The code and message of each diagnostic of checking `value` as the value of the param `k: f64` and as the
    /// initializer of a local of an `analog` block.
    fn messages(value: &str) -> [Vec<(String, String)>; 2] {
        let param = format!("{LIFTS}\nmodule Top() {{ k: f64 = {value}; }}");
        let body = CheckedSource::source(LIFTS, &format!("let k: f64 = {value};"));
        [&param, &body].map(|src| match Types::check(&CheckedSource::standard_design_of(src), "Top") {
            Ok(_) => Vec::new(),
            Err(found) => CheckedSource::messages(&found),
        })
    }

    /// The value of the param `k: <ty> = value`, which checks clean in an `analog` block too, where the local takes `ty`.
    fn value(ty: &str, value: &str) -> TypeConstant {
        let body = CheckedSource::source(LIFTS, &format!("let k: {ty} = {value};"));
        assert_eq!(CheckedSource::standard_local_types(LIFTS, &format!("let k: {ty} = {value};"), &["k"]).len(), 1, "{body}");
        IrReading::default_of(&SourceElaboration::ir(&format!("{LIFTS}\nmodule Top() {{ k: {ty} = {value}; }}"), "Top"), "k")
    }
}

#[test]
fn a_float_literal_default_is_settled_as_an_inference_variable() {
    // §1.4.2, §1.4.4 (T528): an unsuffixed float literal has the type `Float<_>`, whose width is an inference variable of the
    // body; every use fixes it (a written type, an operand, a branch of the same `if`, an item of the same tuple), and only
    // when no use does is it `f64`. A method, a field, an index, a closure's result or `unwrap` carries the variable
    // through, so the six forms give the value of the type written where they are used: `0.1` as an `f32` is
    // `0.100000001490116…`, never the `f64` `0.1` rounded later.
    let forms = ["0.1.abs()", "(0.1, 2u8).0", "(|| 0.1)()", "[0.1, 2.5][0]", "Some(0.1).unwrap()"];
    for form in forms {
        assert_eq!(LiftedValues::value("f32", form), TypeConstant::FloatBits(u128::from(0.1f32.to_bits())), "{form} as `f32`");
        assert_eq!(LiftedValues::value("f64", form), TypeConstant::Real(0.1.into()), "{form} as `f64`");
    }
    // with no use that fixes it, the default `f64` (§1.4.2)
    let body = forms.iter().enumerate().map(|(at, form)| format!("let x{at} = {form};")).collect::<String>();
    let design = CheckedSource::standard_design_of(&CheckedSource::source("", &body));
    let names: Vec<String> = (0..forms.len()).map(|at| format!("x{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let found: Vec<String> = CheckedSource::standard_local_types("", &body, &names).iter().map(|ty| ty.name(&design)).collect();
    assert_eq!(found, ["f64"; 5]);
    // the sixth form: the written `1.5f32` fixes the literal beside it in the tuple, so the argument is a `(f32, f32)` and the
    // one impl that accepts it lifts it, whichever impl is written first: `22.5`, the `f32` impl's (it was `E0180`: the
    // literal took `f64` before the tuple was typed)
    assert_eq!(LiftedValues::value("f64", "tt((2.5, 1.5f32))"), TypeConstant::Real(22.5.into()));
    assert_eq!(LiftedValues::value("f64", "tr((2.5, 1.5f32))"), TypeConstant::Real(22.5.into()));
    // at a `Lift` position the same forms fix nothing: two impls accept the open `Float<_>`, so the lift is ambiguous
    // (`E0181`, §3.2.3), in a param and in a body, never the default `f64` picked before the impls are weighed
    for form in forms.iter().map(|form| format!("vr({form})")).chain(["tt((2.5, 1.5))".to_string()]) {
        assert_eq!(LiftedValues::codes(&form), [["E0181"], ["E0181"]], "{form}");
    }
    // a value out of the range of the width a use fixes is refused at that width (`E0909`)
    assert_eq!(CheckedSource::codes(&CheckedSource::standard_body_diagnostics("", "let y: f32 = 1e40.abs();").1), ["E0909"]);
}

/// The items the integer literal rows run over: `Lift` written from `u8` and from `i64` (the `i64` impl adds 100), `Shl` written
/// for `u8` and for `i64` amounts (the same), and `Lift<i8>` for `Bx<i8>` alone.
const INTEGER_LIFTS: &str = "pub struct II(f64);
impl Lift<u8> for II { fn lift(x: u8) -> II { II(x as f64) } }
impl Lift<i64> for II { fn lift(x: i64) -> II { II(100.0 + (x as f64)) } }
fn ii(a: II) -> f64 { a.0 }
pub struct GI { a: f64 }
impl Shl<u8, GI> for GI { fn shl(self, x: u8) -> GI { GI { a: x as f64 } } }
impl Shl<i64, GI> for GI { fn shl(self, x: i64) -> GI { GI { a: 100.0 + (x as f64) } } }
pub struct Bx<T> { v: T }
impl Lift<i8> for Bx<i8> { fn lift(x: i8) -> Bx<i8> { Bx { v: x } } }
fn oi(b: Bx<i8>) -> f64 { b.v as f64 }";

/// Reads one expression over `INTEGER_LIFTS`: its value as a param, and its diagnostics as a param and in an `analog` block.
struct IntegerLifts;

impl IntegerLifts {
    /// The value of the param `k: f64 = value`.
    fn value(value: &str) -> TypeConstant {
        IrReading::default_of(&SourceElaboration::ir(&format!("{INTEGER_LIFTS}\nmodule Top() {{ k: f64 = {value}; }}"), "Top"), "k")
    }

    /// The code and message of each diagnostic of `value` as the param `k: f64` and as a local of an `analog` block.
    fn messages(value: &str) -> [Vec<(String, String)>; 2] {
        let param = format!("{INTEGER_LIFTS}\nmodule Top() {{ k: f64 = {value}; }}");
        let body = CheckedSource::source(INTEGER_LIFTS, &format!("let k: f64 = {value};"));
        [&param, &body].map(|src| match Types::check(&CheckedSource::standard_design_of(src), "Top") {
            Ok(_) => Vec::new(),
            Err(found) => CheckedSource::messages(&found),
        })
    }
}

#[test]
fn an_integer_literal_is_settled_as_an_inference_variable() {
    // §1.4.9 (T539): an unsuffixed integer literal is an inference variable weighed by every integer type its value fits. The
    // literal `-3` fits `i64` and not `u8`, so the `Lift<i64>` impl alone takes it (100 - 3), in a param and in a body
    assert_eq!(IntegerLifts::value("ii(-3)"), TypeConstant::Real(97.0.into()));
    assert_eq!(IntegerLifts::messages("ii(-3)"), [Vec::new(), Vec::new()]);
    // `3 + 1` is an `Int<_>` by the operator's `impl Add for Int<N>`: of the two impls only `Lift<i64>` takes a signed value
    assert_eq!(IntegerLifts::value("ii(3 + 1)"), TypeConstant::Real(104.0.into()));
    // `300` fits `i64` and not `u8` (400), and `-3` as a shift amount takes the `i64` impl (97)
    assert_eq!(IntegerLifts::value("ii(300)"), TypeConstant::Real(400.0.into()));
    assert_eq!(IntegerLifts::value("(GI { a: 0.0 } << -3).a"), TypeConstant::Real(97.0.into()));
    // `3` fits `u8` and `i64` and neither is the default `i32`: two impls take it, `E0181` naming both, in a param and a body
    for found in IntegerLifts::messages("(GI { a: 0.0 } << 3).a") {
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0181"], "{found:?}");
        assert!(found[0].1.contains("u8") && found[0].1.contains("i64"), "the message names both impls: {found:?}");
    }
    // a literal `init` of `fold` over `u8` is settled at `u8` by the closure's `acc + x`, and `-3` into the one `Lift<i8>` of
    // `Bx<i8>` is an `i8`: both check clean
    let fold = CheckedSource::source("", "let r = [1u8, 2].iter().fold(0, |acc, x| acc + x);");
    assert_eq!(CheckedSource::local_type(&fold, "r").name(&CheckedSource::design_of(&fold)), "u8");
    assert_eq!(IntegerLifts::messages("oi(-3)"), [Vec::new(), Vec::new()]);
    assert_eq!(IntegerLifts::value("oi(-3)"), TypeConstant::Real((-3.0).into()));
    // a literal the arguments of a bound hold (`T: Tk<N>`, `N` the literal's type) chooses among the impls of the bound's trait
    // as every choice does: with `Tk<f32>` and `Tk<f64>` for `H`, `f_t(H { a: 0.0 }, 1.0)` is `E0181` (it ran the `f64` impl,
    // the literal's default, with no diagnostic), and with `Tk<u8>` and `Tk<u16>` the integer `7` is `E0181` too
    for (first, second, literal) in [("f32", "f64", "1.0"), ("u8", "u16", "7")] {
        let items = format!("struct H {{ a: f64 }}\ntrait Tk<N> {{ fn t(self, n: N) -> f64; }}\nimpl Tk<{first}> for H {{ fn t(self, n: {first}) -> f64 {{ 1.0 }} }}\nimpl Tk<{second}> for H {{ fn t(self, n: {second}) -> f64 {{ 2.0 }} }}\nfn f_t<N, T: Tk<N>>(x: T, n: N) -> f64 {{ x.t(n) }}");
        let (src, found) = CheckedSource::standard_body_diagnostics(&items, &format!("let k = f_t(H {{ a: 0.0 }}, {literal});"));
        assert_eq!(CheckedSource::codes(&found), ["E0181"], "{src}");
    }
}

#[test]
fn two_fitting_alternatives_are_e0181_at_every_site() {
    // §3.2.3, §1.4.4 (T534): where two alternatives fit one value and nothing written chooses, the value is `E0181`, never the
    // first alternative. One input per site the sweep found, each `f64`-first and `f32`-first, in a param and in a body:
    // a `Lift` position (an open float literal fits both impls), a generic call's deferred part, a generic method, `None` at a
    // `Lift` position, and an operator with two impls that accept the operand
    // each `E0181` names both alternatives
    let lift = |impls: &str, of: &str| format!("the impls {impls} of `{of}` each accept this argument: the lift is ambiguous (§3.2.3)");
    let sites = [
        ("vr(1.5)", lift("`Lift<f32>` and `Lift<f64>`", "VR")),
        ("vv(1.5)", lift("`Lift<f64>` and `Lift<f32>`", "VV")),
        ("vr(pair(1.5, 2.5))", lift("`Lift<f32>` and `Lift<f64>`", "VR")),
        ("vv(pair(1.5, 2.5))", lift("`Lift<f64>` and `Lift<f32>`", "VV")),
        ("vr(Hd(0.0).get(1.5))", lift("`Lift<f32>` and `Lift<f64>`", "VR")),
        ("vv(Hd(0.0).get(1.5))", lift("`Lift<f64>` and `Lift<f32>`", "VV")),
        ("tt(pair((1.5, 2.5), (0.5, 0.5)))", lift("`Lift<(f64, f64)>` and `Lift<(f32, f32)>`", "TT")),
        ("tr(pair((1.5, 2.5), (0.5, 0.5)))", lift("`Lift<(f32, f32)>` and `Lift<(f64, f64)>`", "TR")),
        ("tt(None)", lift("`Lift<Option<f64>>` and `Lift<Option<f32>>`", "TT")),
        ("oo(None)", lift("`Lift<Option<Option<f64>>>` and `Lift<Option<Option<f32>>>`", "OO")),
        (
            "(Gauge { a: 1.0 } << 1.5).a",
            "the impls `Shl<f64>` and `Shl<f32>` of `Gauge` each take the right operand of `<<`, whose type nothing fixes: the operator is ambiguous (§1.4.4)".to_string(),
        ),
    ];
    for (value, message) in &sites {
        let wanted = vec![("E0181".to_string(), message.clone())];
        assert_eq!(LiftedValues::messages(value), [wanted.clone(), wanted], "{value}");
    }
    // the rows binder7 found reading a value on base (they took the early `f64` default before the impls were weighed)
    let binder7 = [
        "vr(Hd(0.0).get(1.5))",
        "vr(Hd(0.0).two(1.5, 2.5))",
        "tt(Hd(0.0).get(Some(1.5)))",
        "tt(Hd(0.0).get((1.5, 2.5)))",
        "tt(pair((1.5, 2.5), (0.5, 0.5)))",
        "tr(pair((1.5, 2.5), (0.5, 0.5)))",
        "tt(same((1.5, 2.5)))",
        "tr(same((1.5, 2.5)))",
        "tt(same([1.5, 2.5]))",
        "tr(same([1.5; 2]))",
        "vr(pair({ 1.5 }, 2.5))",
        "vr(pair(if true { 1.5 } else { 0.5 }, 2.5))",
        "vr(pair(-1.5, 2.5))",
        "vr(same(-1.5))",
        "vr(pair(1.5 + 1.0, 2.5))",
        "vr({ let f = |x: _| x; f(1.5) })",
        "vr(Some(1.5).unwrap())",
        "vr(Some(1.5).unwrap_or(0.5))",
        "vr(1.5.abs())",
    ];
    for value in &binder7 {
        assert_eq!(LiftedValues::codes(value), [["E0181"], ["E0181"]], "{value}");
    }
    // a later written `f32`/`f64` is one diagnostic, never `E0181` beside it: `none()` learns `f64?` from the position before
    // the branch that writes `f32`, the mismatch `E0180` alone
    for value in ["tt(if true { none() } else { Some(1.5f32) })", "np((none(), 2.5f32))"] {
        assert_eq!(LiftedValues::codes(value), [["E0180"], ["E0180"]], "{value}");
    }
    // the branches of an `if` are one type (§1.4.4): the written `0.5f64` fixes the literals `pair` is given, so one impl
    // accepts the argument and lifts it, the written type's, whichever impl is first (the brief's `E0180` alone was the
    // order of the branches deciding, as for `vr(if true { 1.5 } else { 0.5f64 })`, which now reads 1.5 too)
    for value in ["vr(if true { pair(1.5, 2.5) } else { 0.5f64 })", "vv(if true { pair(1.5, 2.5) } else { 0.5f64 })", "vr(if true { 1.5 } else { 0.5f64 })"] {
        assert_eq!(LiftedValues::value("f64", value), TypeConstant::Real(1.5.into()), "{value}");
    }
    // a written type chooses the impl, never the order: the closure's `f32` parameter, the `f32` beside the literal
    assert_eq!(LiftedValues::value("f64", "vr(compose(|x: f32| x, 1.5))"), TypeConstant::Real(21.5.into()));
    assert_eq!(LiftedValues::value("f64", "vv(pair(1.5, 2.5f32))"), TypeConstant::Real(21.5.into()));
    // an operator's impl is chosen by the written right operand (in a body: a struct is not yet a param's constant, T530)
    let body = "let k = (Gauge { a: 1.0 } << 1.5f32).a; let j = (Gauge { a: 1.0 } << 1.5f64).a;";
    assert_eq!(CheckedSource::standard_local_types(LIFTS, body, &["k", "j"]).len(), 2, "{body}");
}

#[test]
fn a_bound_float_literal_is_f64_and_a_pattern_meets_its_width() {
    // §1.4.2, §1.4.4 (T528 round 2): a name a `let`, a destructuring `let`, a `match` arm or an `if let` binds to a float literal
    // is a local whose type is the default `f64`. Of two alternatives the `f64` one takes it, whichever is written first: two
    // `Lift` impls, two impls of a method's trait. (It was `E0181`, the width read as still open.) In a param value, by value,
    // and checked clean in an analog body.
    let chosen = [
        ("{ let x = 1.5; vr(x) }", 1.5),
        ("{ let x = 1.5; vv(x) }", 1.5),
        ("{ let x = -1.5; vr(x) }", -1.5),
        ("{ let x = 1.5; tt((x, x)) }", 1.5),
        ("{ let x = 1.5; tr((x, x)) }", 1.5),
        ("{ let x = 1.5; SA(0.0).take(x) }", 1.5),
        ("{ let x = 1.5; SB(0.0).take(x) }", 1.5),
        // a pattern's binding is a local as a `let`'s (the orchestrator's ruling D-1)
        ("{ let (a, b) = (1.5, 2u8); vr(a) }", 1.5),
        ("match (1.5, 1u8) { (y, _) => vv(y) }", 1.5),
        ("if let Some(y) = Some(1.5) { vr(y) } else { 0.0 }", 1.5),
        ("match Some(1.5) { Some(y) => vv(y), None => 0.0 }", 1.5),
        // a literal pattern and a range pattern meet the scrutinee's width; a binding over it is an `f64` (it was `P0001`, the
        // open scrutinee not read as a float, and `E0180` for the pattern's literal)
        ("match 1.5 { 1.5 => 1.0, _ => 2.0 }", 1.0),
        ("match 1.5 { 1.0..=2.0 => 1.0, _ => 2.0 }", 1.0),
        ("match (1.5, 2u8) { (1.5, _) => 1.0, _ => 2.0 }", 1.0),
        ("match Some(1.5) { Some(1.5) => 1.0, _ => 2.0 }", 1.0),
        ("{ let x = 1.5; match x { 1.5 => 1.0, _ => 2.0 } }", 1.0),
        ("match 1.5 { y => y }", 1.5),
    ];
    for (value, wanted) in chosen {
        assert_eq!(LiftedValues::value("f64", value), TypeConstant::Real(wanted.into()), "{value}");
    }
    // the operators of two impls and `table_model` over a table of literals, in a body (a struct is not yet a param's constant,
    // T530): both check clean, and the operators take the `f64` impl (`Gauge` `f64` first, `Gc` `f32` first)
    let body = "let x = 1.5; let g = (Gauge { a: 0.0 } << x).a; let c = (Gc { a: 0.0 } << x).a; \
                let t = table_model(0.5, [(0.0, 0.0), (1.0, 1.0)], \"1L\");";
    assert_eq!(CheckedSource::standard_local_types(LIFTS, body, &["g", "c", "t"]).len(), 3, "{body}");
    // the binding as one part of a lifted argument beside a literal: the parts narrow the impls reading it as the `f64` it is,
    // the rule of the final choice (round 3, R-3; round 2 was `E0181`, and the `f32`-first rows were `E0180` or `E0181` on
    // the base), in both impl orders
    for (value, wanted) in [
        ("{ let x = 1.5; tt((x, 2.5)) }", 1.5),
        ("{ let x = 1.5; tr((x, 2.5)) }", 1.5),
        ("{ let x = 1.5; tt((2.5, x)) }", 2.5),
        ("{ let x = 1.5; tr((2.5, x)) }", 2.5),
        ("{ let x = 1.5; tt([x, 2.5]) }", 1.5),
        ("{ let x = 1.5; tr([2.5, x]) }", 2.5),
        ("{ let x = 1.5; vr(if true { x } else { 2.5 }) }", 1.5),
        ("{ let x = 1.5; vv(if true { 2.5 } else { x }) }", 2.5),
        ("{ let x = 1.5; vr(match 1u8 { 0 => 2.5, _ => x }) }", 1.5),
        ("{ let x = 1.5; np((Some(x), 2.5)) }", 2.5),
        ("{ let x = 1.5; np((None, x)) }", 1.5),
        ("{ let (a, b) = (1.5, 2.5); tt((a, 0.5)) }", 1.5),
        ("match same(1.5) { y => tt((y, 2.5)) }", 1.5),
        ("match same(1.5) { y => vr(if true { y } else { 0.5 }) }", 1.5),
        ("if let Some(y) = Some(1.5) { tr((0.5, y)) } else { 0.0 }", 0.5),
        // a bound two impls meet takes the binding's `f64` as a `Lift` does, and a written type as written
        ("{ let x = 1.5; gw(x) }", 1.5),
        ("{ let x = 1.5; gr(x) }", 1.5),
        ("{ let x = 1.5; x.wd() }", 1.5),
        ("gw(1.5f32)", 21.5),
        ("1.5f32.wr()", 21.5),
    ] {
        assert_eq!(LiftedValues::value("f64", value), TypeConstant::Real(wanted.into()), "{value}");
    }
    // a literal whose width nothing fixed, that the bounds of a parameter or the impls of a method take as an `f32` and as an
    // `f64`, is `E0181` naming both, as two `Lift` impls are (it took the default `f64`, silently), in a param and in a body
    let bound = |parameter: &str| format!("the bounds of `{parameter}` take a float literal whose width nothing fixes as each of `f32`, `f64`: its type is ambiguous (§1.4.4)");
    let method = |name: &str| format!("the method `{name}` is given to a float literal whose width nothing fixes as each of `f32`, `f64`: its type is ambiguous (§1.4.4)");
    for (value, message) in [("gw(1.5)", bound("T")), ("gr(1.5)", bound("T")), ("1.5.wd()", method("wd")), ("1.5.wr()", method("wr"))] {
        let wanted = vec![("E0181".to_string(), message)];
        assert_eq!(LiftedValues::messages(value), [wanted.clone(), wanted], "{value}");
    }
    // a later use that needs an `f32` does not fix the default: `E0181`, in a param and in a body, for every binding
    for value in [
        "{ let x = 1.5; q(x) }",
        "{ let x = 1.5; w32(x) }",
        "{ let (a, b) = (1.5, 2u8); q(a) }",
        "match (1.5, 1u8) { (y, _) => q(y) }",
        "if let Some(y) = Some(1.5) { q(y) } else { 0.0 }",
        "match Some(1.5) { Some(y) => q(y), None => 0.0 }",
        "match 1.5 { y => q(y) }",
    ] {
        assert_eq!(LiftedValues::codes(value), [["E0181"], ["E0181"]], "{value}");
    }
    // the literal itself, at the `f32` use, is read as an `f32`, whatever carries it to the pattern
    assert_eq!(LiftedValues::value("f32", "match 0.1f32 { 0.1 => 0.1, _ => 0.2 }"), TypeConstant::FloatBits(u128::from(0.1f32.to_bits())));
}

#[test]
fn a_choice_of_a_float_width_settles_it() {
    // §1.4.4, §3.2.3 (T528/T534 rounds 4 and 5): at a method, a bound or a trait called by its path the alternatives are the
    // impls (ruling f): each impl's self type is unified with the receiver or argument, a literal's open width an inference
    // variable of it. The one impl that takes it settles the widths it fixes, so the literal and the struct literal around it
    // are that type (round 3: `Gen { v: 1.5 }.gb()` read the `f64` bits of the literal as an `f32`, 0 in a param value), and
    // leaves those it keeps generic open; two impls that take it are `E0181`. Checked clean in a param and in a body:
    for value in [
        "Gen { v: 1.5 }.gb()",
        "Gen { v: 2.5 + 1.0 }.gb()",
        "ggb(Gen { v: 1.5 })",
        "Gb::gb(Gen { v: 1.5 })",
        // two literals, one impl for the mixed reading `P2<f64, f32>`
        "P2 { a: 1.5, b: 2.5 }.pv()",
        // a written `f32` leaves one impl of two
        "gpu(P2 { a: 1.5f32, b: 2.5 })",
        "P2 { a: 1.5f32, b: 2.5 }.pu()",
    ] {
        assert_eq!(LiftedValues::codes(value), [Vec::<String>::new(), Vec::new()], "{value}");
    }
    // one generic impl over tied parameters is one alternative, never an ambiguity (round 4 was `E0181`): it ties the two
    // widths and leaves them open; a mixed impl alone takes five literals at once, whatever their number (round 4 had a cap
    // past which only one width for all was tried)
    for (value, wanted) in [
        ("P2 { a: 1.5, b: 2.5 }.pz()", 3.0),
        ("gpz(P2 { a: 1.5, b: 2.5 })", 3.0),
        ("P2 { a: 1.5, b: 2.5 }.same2()", 4.0),
        ("P2 { a: 1.5f32, b: 2.5 }.pz()", 3.0),
        ("P5 { a: 1.5, b: 2.5, c: 2.5, d: 2.5, e: 2.5 }.p5v()", 4.0),
        ("gp5v(P5 { a: 1.5, b: 2.5, c: 2.5, d: 2.5, e: 2.5 })", 4.0),
    ] {
        assert_eq!(LiftedValues::value("f64", value), TypeConstant::Real(wanted.into()), "{value}");
    }
    // the settled width is the literal's own type: the `f32` the struct literal holds, never the `f64` default read as an `f32`
    for value in ["Gen { v: 0.1 }.gb()", "ggb(Gen { v: 0.1 })"] {
        assert_eq!(LiftedValues::value("f64", value), TypeConstant::Real(f64::from(0.1f32).into()), "{value}");
    }
    assert_eq!(LiftedValues::value("f64", "Gen { v: 2.5 + 1.0 }.gb()"), TypeConstant::Real(3.5.into()));
    // a binding is the default `f64` (ruling c), never a silent `f32`: re-pinned from `E0161` ("no method `gb` on `Gen<f64>`")
    // to the `E0181` §1.4.2 and the `E0181` row give a later use that needs another float type than the `let` settled, naming
    // the local, as the operator and a bound give it
    for found in LiftedValues::messages("{ let g = Gen { v: 1.5 }; g.gb() }") {
        assert_eq!(found, [("E0181".to_string(), "the type of `g` is fixed only by a later use, as `Gen<f32>`: a float literal has its default type `f64` (write the literal where `Gen<f32>` is required, or type `g`, §1.4.4)".to_string())]);
    }
    // a trait called by its path chooses as the method form does: a binding's `f64` takes the `f64` impl (it was `E0187`,
    // "`f64` does not implement the trait that gives `wd`", a false message); checked clean here, its value read in a body by
    // the parity bench `float_choices.msl` (a param default does not run a call by a trait's path yet)
    for value in ["{ let x = 1.5; Wd::wd(x) }", "{ let x = 1.5; Wr::wr(x) }", "Gb::gb(Gen { v: 1.5 })"] {
        assert_eq!(LiftedValues::codes(value), [Vec::<String>::new(), Vec::new()], "{value}");
    }
    // two readings taken, at a method, a bound and a trait's path, in both impl orders, each `E0181` naming them (they took
    // the default `f64` silently at a bound over a generic struct; the method forms were `E0164`; the path form `E0187`)
    let bound = |names: &str| format!("the bounds of `T` take a float literal whose width nothing fixes as each of {names}: its type is ambiguous (§1.4.4)");
    let method = |name: &str, names: &str| format!("the method `{name}` is given to a float literal whose width nothing fixes as each of {names}: its type is ambiguous (§1.4.4)");
    let path = |name: &str| format!("the trait function `{name}` is given a float literal whose width nothing fixes as each of `f32`, `f64`: its type is ambiguous (§1.4.4)");
    let gens = "`Gen<f32>`, `Gen<f64>`";
    for (value, message) in [
        ("ggq(Gen { v: 1.5 })", bound(gens)),
        ("ggr(Gen { v: 1.5 })", bound(gens)),
        ("Gen { v: 1.5 }.gq()", method("gq", gens)),
        ("Gen { v: 1.5 }.gr()", method("gr", gens)),
        ("gpu(P2 { a: 1.5, b: 2.5 })", bound("`P2<f32, f32>`, `P2<f64, f64>`")),
        ("P2 { a: 1.5, b: 2.5 }.pu()", method("pu", "`P2<f32, f32>`, `P2<f64, f64>`")),
        // the written `f32` of `b` does not decide `a`: `Pw` has an impl for each of `P2<f32, f32>` and `P2<f64, f32>`, so its
        // bound does not need the two fields to share one width
        ("gpw(P2 { a: 1.5, b: 2.5f32 })", bound("`P2<f32, f32>`, `P2<f64, f32>`")),
        ("P2 { a: 1.5, b: 2.5f32 }.pw()", method("pw", "`P2<f32, f32>`, `P2<f64, f32>`")),
        // five open widths, two impls: `E0181` at any number of literals (round 4 read 21.5 past its cap)
        ("P5 { a: 1.5, b: 2.5, c: 2.5, d: 2.5, e: 2.5 }.p5w()", method("p5w", "`P5<f32, f32, f32, f32, f32>`, `P5<f64, f32, f32, f32, f32>`")),
        ("gp5w(P5 { a: 1.5, b: 2.5, c: 2.5, d: 2.5, e: 2.5 })", bound("`P5<f32, f32, f32, f32, f32>`, `P5<f64, f32, f32, f32, f32>`")),
        ("Wd::wd(1.5)", path("wd")),
        ("Wr::wr(1.5)", path("wr")),
    ] {
        let wanted = vec![("E0181".to_string(), message)];
        assert_eq!(LiftedValues::messages(value), [wanted.clone(), wanted], "{value}");
    }
}

#[test]
fn an_operator_whose_receiver_two_impls_take_is_e0181_naming_their_self_types() {
    // (the `||` message re-pinned by finding 24: a row of the operator table, so it names the right operand as every binary one)
    // §1.4.2, §1.5 (merge point 4g round 2): impls of one operator for `Og<f32>` and `Og<f64>` both take a receiver whose field is
    // an open float literal when nothing else fixes it; the operator is `E0181` naming each impl by the self type it reads the
    // receiver as (before the fix it named both "of `Og<f32>`"), for a binary operator, a scalar right operand, a unary one and
    // `||`; a bound the two impls meet is the bound's own `E0181` when every argument leaves the width open, and none when a later
    // argument fixes it (merge point 4g round 3)
    let impls = |a: &str, b: &str, symbol: &str| format!("the impls {a} for `Og<f32>` and {b} for `Og<f64>` each take the operands of `{symbol}`, whose float widths nothing fixes: the operator is ambiguous (§1.4.2)");
    for (value, message) in [
        ("(Og { v: 1.0 } + Og { v: 2.0 }).v", impls("`Add<Og<f32>>`", "`Add<Og<f64>>`", "+")),
        ("(Og { v: 3.0 } * 2.0).v", impls("`Mul<f32>`", "`Mul<f64>`", "*")),
        ("(-Og { v: 1.0 }).v", impls("`Neg`", "`Neg`", "-")),
        ("(Oh { lit: true, v: 1.0 } || Oh { lit: true, v: 2.0 }).v", "the impls `LogicalOr<Oh<f32>>` for `Oh<f32>` and `LogicalOr<Oh<f64>>` for `Oh<f64>` each take the operands of `||`, whose float widths nothing fixes: the operator is ambiguous (§1.4.2)".to_string()),
        ("if equal(Og { v: 2.0 }, Og { v: 1.0 }) { 1.0 } else { 0.0 }", "the bounds of `T` take a float literal whose width nothing fixes as each of `Og<f32>`, `Og<f64>`: its type is ambiguous (§1.4.4)".to_string()),
        ("sum2(Og { v: 2.0 }, Og { v: 1.0 }).v", "the bounds of `T` take a float literal whose width nothing fixes as each of `Og<f32>`, `Og<f64>`: its type is ambiguous (§1.4.4)".to_string()),
        // every call form runs one check of its bounds, so each is the bound's `E0181` when every argument leaves the width
        // open (merge point 4g round 4): a generic method, a method of a generic `impl`, a derived `Option`, a trait path
        ("if (Om { k: 1.0 }).same(Og { v: 2.0 }, Og { v: 1.0 }) { 1.0 } else { 0.0 }", "the bounds of `T` take a float literal whose width nothing fixes as each of `Og<f32>`, `Og<f64>`: its type is ambiguous (§1.4.4)".to_string()),
        ("if (Ow { g: Og { v: 2.0 } }).same(Og { v: 1.0 }) { 1.0 } else { 0.0 }", "the bounds of `T` take a float literal whose width nothing fixes as each of `Og<f32>`, `Og<f64>`: its type is ambiguous (§1.4.4)".to_string()),
        ("if equal(Some(Og { v: 2.0 }), Some(Og { v: 1.0 })) { 1.0 } else { 0.0 }", "the bounds of `T` take a float literal whose width nothing fixes as each of `Og<f32>`, `Og<f64>`: its type is ambiguous (§1.4.4)".to_string()),
        ("if PartialEq::eq(Og { v: 2.0 }, Og { v: 1.0 }) { 1.0 } else { 0.0 }", "the trait function `eq` is given a float literal whose width nothing fixes as each of `Og<f32>`, `Og<f64>`: its type is ambiguous (§1.4.4)".to_string()),
        // two impls for one self type that differ in `Rhs` are named by that self type, never the receiver's default reading
        ("(Oq { v: 1.0 } * 2.0).v as f64", "the impls `Mul<f32>` and `Mul<f64>` of `Oq<f32>` each take the right operand of `*`, whose type nothing fixes: the operator is ambiguous (§1.4.4)".to_string()),
    ] {
        let wanted = vec![("E0181".to_string(), message)];
        assert_eq!(LiftedValues::messages(value), [wanted.clone(), wanted], "{value}");
    }
    // one operand fixes the width: no error
    for value in ["(Og { v: 1.0 } + Og { v: 2.0f32 }).v as f64", "(Og { v: 1.0f64 } + Og { v: 2.0 }).v", "(-Og { v: 1.0f32 }).v as f64", "(Oh { lit: true, v: 1.0 } || Oh { lit: false, v: 2.0f64 }).v", "if equal(Og { v: 2.0 }, Og { v: 1.0f32 }) { 1.0 } else { 0.0 }", "sum2(Og { v: 2.0 }, Og { v: 1.0f64 }).v", "if (Om { k: 1.0 }).same(Og { v: 2.0 }, Og { v: 1.0f32 }) { 1.0 } else { 0.0 }", "if (Ow { g: Og { v: 2.0 } }).same(Og { v: 1.0f32 }) { 1.0 } else { 0.0 }", "if equal(Some(Og { v: 2.0 }), Some(Og { v: 1.0f32 })) { 1.0 } else { 0.0 }", "if PartialEq::eq(Og { v: 2.0 }, Og { v: 1.0f32 }) { 1.0 } else { 0.0 }", "if (Og { v: 2.0 }).eq(Og { v: 1.0f32 }) { 1.0 } else { 0.0 }"] {
        assert_eq!(LiftedValues::messages(value), [Vec::new(), Vec::new()], "{value}");
    }
}

/// Three forms inference types as the spec gives them (§1.4.4, §1.6.3): a `for` over an array literal of open floats with an
/// accumulator; a struct pattern of a generic struct, its field bound at the instance's type; and a closure called where it is
/// written, its parameter typed by the call's argument and its body (`(|x| q(x))(0.1)` reads `0.1` as `f32`, as `q` takes it).
/// Each by value in a param value, and an analog body over the same items elaborates.
#[test]
fn loops_struct_patterns_and_closure_parameters_are_inferred() {
    let items = "struct Gen<T> { v: T }\nfn q(x: f32) -> f64 { (x as f64) * 10.0 }\nfn sum() -> f64 { let acc = 0.0; for x in [1.5, 2.5, 3.0] { acc = acc + x; } acc }\nfn field() -> f64 { match (Gen { v: 2.5f32 }) { Gen { v } => v as f64 } }";
    let params = "a: f64 = sum(); b: f64 = field(); c: f64 = (|x| q(x))(0.1); d: f64 = q((|x| x)(0.1));";
    let src = format!("{items}\nmodule Top() {{ {params} }}");
    let tenth = f64::from(0.1f32) * 10.0;
    assert_eq!(IrReading::param_values(&src), ["7.0".to_string(), "2.5".to_string(), tenth.to_string(), tenth.to_string()], "the sum, the field at `f32`, and `0.1` read as an `f32` through the closure");
    SourceElaboration::ir(&format!("{items}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ i(o) +> sum() + field() + (|x| q(x))(0.1) + q((|x| x)(0.1)); }}"), "Top");
}

/// §1.4.2, §1.4.4: `let a = G { v: 1.0 }` settles the field at the default `f64`, so a later use that needs `G<f32>` (the one
/// `impl Add` is written for) is `E0181` naming `a`, whether the use is the operator, the method form `.add(..)`, or a bound
/// `T: Add` the argument `a` gives; in a param value and in an analog body alike.
#[test]
fn an_operator_a_let_settled_width_denies_is_e0181() {
    let items = "struct G<T> { v: T }\nimpl Add for G<f32> { fn add(self, o: G<f32>) -> G<f32> { G { v: self.v + o.v } } }\nfn s<T: Add>(a: T, b: T) -> T { a + b }\n";
    let wanted = "the type of `a` is fixed only by a later use, as `G<f32>`: a float literal has its default type `f64` (write the literal where `G<f32>` is required, or type `a`, §1.4.4)";
    for use_ in ["(a + G { v: 2.0f32 }).v", "a.add(G { v: 2.0f32 }).v", "s(a, G { v: 2.0f32 }).v"] {
        let block = format!("{{ let a = G {{ v: 1.0 }}; {use_} as f64 }}");
        for module in [format!("module Top() {{ x: f64 = {block}; }}\n"), format!("module Top() {{ signal o: Electrical; }}\nanalog for Top {{ i(o) +> {block}; }}\n")] {
            let src = format!("{items}{module}");
            assert_eq!(CheckedSource::standard_findings(&src), [("E0181".to_string(), wanted.to_string())], "{src}");
        }
    }
}

#[test]
fn an_integer_literal_no_impl_takes_is_refused_at_the_argument() {
    // §1.4.9, §3.2.18 (T590, v4h-checker4 F2): `7` is an integer, which no `Float<M>` holds, so with the one impl
    // `Tf<Float<M>>` the choice leaves no impl and the argument is refused where it is written: one `E0180` at the `7`, by the
    // dot and by the trait path, in a param value, an analog body and a reaction (it was `E0181` "cannot infer the const
    // parameter `M`" at the call)
    let items = "struct H { a: f64 }\ntrait Tf<N> { fn tf(self, n: N) -> f64; }\nimpl<const M: usize> Tf<Float<M>> for H { fn tf(self, n: Float<M>) -> f64 { M as f64 } }\n";
    for call in ["(H { a: 0.0 }).tf(7)", "Tf::tf(H { a: 0.0 }, 7)"] {
        let positions = [
            format!("module Top() {{ x: f64 = {call}; }}\n"),
            format!("module Top() {{ signal o: Electrical; }}\nanalog for Top {{ i(o) +> {call}; }}\n"),
            format!("module Top(in c: Bit, out q: Bit<f64> = 0.0) {{}}\ndigital for Top {{ on c.rise() {{ q <- {call}; }} }}\n"),
        ];
        for module in positions {
            let src = format!("{items}{module}");
            let design = CheckedSource::standard_design_of(&src);
            let found = Types::check(&design, "Top").expect_err("the literal is refused");
            assert_eq!(CheckedSource::messages(&found), [("E0180".to_string(), "mismatched types: expected `Float<M>`, found `i32`".to_string())], "{src}");
            assert_eq!(CheckedSource::snippet(&src, &found[0]), "7", "the refusal is at the argument: {src}");
        }
    }
}

#[test]
fn an_argument_no_candidate_of_a_method_by_the_dot_takes_is_e0161() {
    // §3.2.18 (decision of 2026-12-24): a method by the dot left with no candidate is `E0161`, at the argument that misses, with
    // two `impl`s, one, a method of `std`, one whose parameter lifts, a branch and a method of a generic `impl`; a function by its path
    // is `E0180`, and so is a closure, which vetoes no candidate
    let items = "trait Pick<T> { fn pick(self, x: T) -> u8; }\nstruct S {}\nimpl Pick<u8> for S { fn pick(self, x: u8) -> u8 { x } }\nimpl Pick<u16> for S { fn pick(self, x: u16) -> u8 { 0 } }\n\
                 struct One {}\nimpl One { fn take(self, x: u8) -> u8 { x }\n fn perhaps(self, x: u8?) -> u8 { 0 }\n fn apply(self, f: fn(u8) -> u8) -> u8 { f(1) } }\n\
                 struct Held<T> { v: T }\nimpl<T> Held<T> { fn other(self, x: T) -> u8 { 0 } }\nfn take(x: u8) -> u8 { x }\n";
    for (call, code, at) in [
        ("S {}.pick(true)", "E0161", "true"),
        ("1u8.max(true)", "E0161", "true"),
        ("One {}.take(1.5)", "E0161", "1.5"),
        ("One {}.perhaps(true)", "E0161", "true"),
        ("One {}.take(if s.prev() == 0 { true } else { false })", "E0161", "true"),
        ("Held { v: 1u8 }.other(true)", "E0161", "true"),
        ("take(true)", "E0180", "true"),
        ("One {}.apply(|x: u8| true)", "E0180", "true"),
    ] {
        let src = format!("{items}module Top() {{ signal s: Bit<u8> = 0; }}\ndigital for Top {{ on init() {{ s <- {call}; }} }}\n");
        let found = Types::check(&CheckedSource::standard_design_of(&src), "Top").expect_err("the argument is refused");
        assert_eq!(found[0].diagnostic.code.to_string(), code, "{call}: {:?}", CheckedSource::messages(&found));
        assert!(CheckedSource::snippet(&src, &found[0]).contains(at), "{call}: refused at `{}`", CheckedSource::snippet(&src, &found[0]));
    }
}

#[test]
fn a_capturing_closure_where_a_function_pointer_is_required_is_e0180() {
    // §1.2.10, §1.2.11: only a closure that captures nothing has a function pointer type, so one that captures is a type
    // mismatch in a `const`, an annotated `let` and an argument; one that captures nothing coerces
    let items = "fn apply(f: fn(f64) -> f64) -> f64 { f(1.0) }";
    let constant = "const C: fn(f64) -> f64 = { let k = 3.0; |x: f64| x + k };\nfn apply(f: fn(f64) -> f64) -> f64 { f(1.0) }";
    for (source_items, body) in [
        (constant, "let r = C(1.0);"),
        (items, "let k = 3.0; let c: fn(f64) -> f64 = |x: f64| x + k; let r = c(1.0);"),
        (items, "let k = 3.0; let r = apply(|x: f64| x + k);"),
    ] {
        let found = CheckedSource::outcome(&CheckedSource::source(source_items, body));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0180"], "{body}: {found:?}");
        assert!(found[0].1.contains("fn(f64) -> f64") && found[0].1.contains("a closure that captures"), "{found:?}");
    }
    CheckedSource::assert_clean(&CheckedSource::source(items, "let c: fn(f64) -> f64 = |x: f64| x + 1.0; let r = apply(c);"));
}

#[test]
fn an_overlap_of_lift_impls_is_one_diagnostic() {
    // §3.7.6: the two impls overlap at `i8`, which is the `E0187`; the choice of a lift over them adds no `E0181`
    let items = "struct L(f64);
impl<const M: usize> Lift<Int<M>> for L { fn lift(x: Int<M>) -> L { L(x as f64) } }
impl Lift<i8> for L { fn lift(x: i8) -> L { L(x as f64) } }
fn lf(l: L) -> f64 { l.0 }
fn w<const N: usize>(x: Int<N>) -> f64 { lf(x) }";
    for top in [
        "module Top() { p: f64 = w(7i8); }",
        "module Top() { }\nanalog for Top { let y = w(7i8); }",
        "module Top(in c: Bit, out q: Bit<f64> = 0.0) { }\ndigital for Top { on c.rise() { q <- w(7i8); } }",
    ] {
        let found = CheckedSource::standard_outcome(&format!("{items}\n{top}"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0187"], "{top}: {found:?}");
    }
}

#[test]
fn a_param_default_is_lifted_as_a_placement_value_is() {
    // §3.2.3: a default is a place where a value is lifted
    let source = "struct VR { v: f64 }\nimpl Lift<f64> for VR { fn lift(x: f64) -> VR { VR { v: x } } }\nmodule Cell(o: Electrical) { r: VR = 2e3; }\nanalog for Cell { v(o) +> r.v; }\nmodule Top() { signal o: Electrical; let c = Cell(o); }\n";
    CheckedSource::assert_standard_top_clean(source, "Top");
}

#[test]
fn a_closure_at_the_end_of_a_block_reads_the_names_of_the_block() {
    // a block value was typed as its closure alone, so a name of the block had no type: the internal error `P0004`
    let law = "module Law<F: Fn(f64) -> f64, G: Fn(f64) -> f64>(a: Electrical) { f: F; g: G; }\nanalog<F, G> for Law<F, G> { i(a, gnd) +> f(v(a, gnd)) + g(v(a, gnd)); }";
    let placed = format!("{law}\nmodule Top() {{ signal x: Electrical; let i = Law {{ f: {{ let k = 2.0; |u| u * k }}, g: {{ let k = 3.0; |u| u * k }} }}(x); }}\n");
    CheckedSource::assert_standard_top_clean(&placed, "Top");
    let called = "module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> { let k = 2.0; |u| u * k }(1.0); }\n";
    CheckedSource::assert_standard_top_clean(called, "Top");
}
