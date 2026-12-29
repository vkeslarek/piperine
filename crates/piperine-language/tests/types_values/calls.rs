//! §3.2: the one argument binder of every call. A function, a method written `x.f(..)` or `T::f(x, ..)`, a
//! constructor, a core primitive and a placement bind their arguments by one rule, read back as the slots of the callee's
//! parameters the checker records.


use piperine_ir::TypeConstant;
use piperine_language::pom::{BodyTypeId, BodyTypeKind, DeclarationId, DeclarationKind, Design, LanguageItem, PomResolution};
use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::IrReading;

/// The calls of one source, read back as the slots the one binder gave them.
struct BoundCalls {
    /// The source text.
    source: String,
}

impl BoundCalls {
    /// The source of `items` with `placements` written in the body of `Top` and `body` in its `analog` block.
    fn of(items: &str, placements: &str, body: &str) -> BoundCalls {
        BoundCalls { source: format!("{items}\nmodule Top() {{ {placements} }}\nanalog for Top {{ {body} }}") }
    }

    /// The slot of each parameter of the call written `call`, as the source text of its argument (`None` for a slot left
    /// out), after a clean check.
    fn slots(&self, call: &str) -> Vec<Option<String>> {
        let design = CheckedSource::design_of(&self.source);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("expected a clean check: {:?}\n{}", CheckedSource::codes(&found), self.source));
        self.slots_in(&design, &types, call)
    }

    /// [`Self::slots`] of `call` in the checked `design`.
    fn slots_in(&self, design: &Design, types: &Types, call: &str) -> Vec<Option<String>> {
        let expr = CheckedSource::expression_of(design, &self.source, call);
        let binding = types.binding(expr).unwrap_or_else(|| panic!("no binding for `{call}`"));
        binding.iter().map(|slot| slot.map(|value| self.source[design.expression_node(value).span.range()].to_string())).collect()
    }

    /// The value each slot of the call `call` passes, as MSL writes it: a slot left out is `Omittable::omitted()` (`None`), a
    /// plain value the checker read for an `Option` is `Some` of it, any other argument is itself.
    fn values(&self, call: &str) -> Vec<String> {
        let design = CheckedSource::design_of(&self.source);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("expected a clean check: {:?}\n{}", CheckedSource::codes(&found), self.source));
        let expr = CheckedSource::expression_of(&design, &self.source, call);
        let binding = types.binding(expr).unwrap_or_else(|| panic!("no binding for `{call}`"));
        binding
            .iter()
            .map(|slot| match slot {
                None => "None".to_string(),
                Some(value) if types.lifted(*value).is_some() => format!("Some({})", &self.source[design.expression_node(*value).span.range()]),
                Some(value) => self.source[design.expression_node(*value).span.range()].to_string(),
            })
            .collect()
    }

    /// `Some` of `text`, a slot's argument.
    fn bound(text: &str) -> Option<String> {
        Some(text.to_string())
    }
}

/// A function, an inherent method, a trait's method, a struct, a core function, a core module and a module with a result,
/// each with one required parameter and two optional ones where it has parameters.
const CALLABLES: &str = "fn f(a: f64, b: f64?, c: f64?) -> f64 { a }
pub struct P(f64);
impl P { fn m(self, a: f64, b: f64?, c: f64?) -> f64 { a } }
trait Tr { fn t(self, a: f64, b: f64?, c: f64?) -> f64; }
impl Tr for P { fn t(self, a: f64, b: f64?, c: f64?) -> f64 { a } }
module G(x: f64, k: f64?, j: f64?) -> f64 { x }";

#[test]
fn call01_ac1_function_method_written_x_f_t_f() {
    // CALL-01 AC 1: every callable binds positionally, then its optional parameters by name or left out, a named one skipping
    // the earlier optional ones. A method's slots start with its receiver, the `self` parameter.
    let calls = BoundCalls::of(
        CALLABLES,
        "let g0 = G(1.0); let g1 = G(1.0, j: 3.0); let g2 = G(1.0, 2.0, 3.0);",
        "let p = P(1.0); \
         let f0 = f(1.0); let f1 = f(1.0, c: 3.0); let f2 = f(1.0, 2.0, c: 3.0); \
         let m0 = p.m(1.0); let m1 = p.m(1.0, c: 3.0); \
         let t0 = Tr::t(p, 1.0, c: 3.0); let t1 = p.t(1.0, 2.0); let t2 = P::m(p, 1.0, c: 3.0); \
         let s0 = ac_stim(1.0); let s1 = ac_stim(1.0, phase: 0.5); \
         let d0 = noise(1.0); let d1 = noise(1.0, name: \"hiss\");",
    );
    let bound = BoundCalls::bound;
    // a function
    assert_eq!(calls.slots("f(1.0)"), [bound("1.0"), None, None]);
    assert_eq!(calls.slots("f(1.0, c: 3.0)"), [bound("1.0"), None, bound("3.0")]);
    assert_eq!(calls.slots("f(1.0, 2.0, c: 3.0)"), [bound("1.0"), bound("2.0"), bound("3.0")]);
    // a method written `x.f(..)`: the receiver is the first slot
    assert_eq!(calls.slots("p.m(1.0)"), [bound("p"), bound("1.0"), None, None]);
    assert_eq!(calls.slots("p.m(1.0, c: 3.0)"), [bound("p"), bound("1.0"), None, bound("3.0")]);
    assert_eq!(calls.slots("p.t(1.0, 2.0)"), [bound("p"), bound("1.0"), bound("2.0"), None]);
    // a method written `T::f(x, ..)`, through the trait and through the type
    assert_eq!(calls.slots("Tr::t(p, 1.0, c: 3.0)"), [bound("p"), bound("1.0"), None, bound("3.0")]);
    assert_eq!(calls.slots("P::m(p, 1.0, c: 3.0)"), [bound("p"), bound("1.0"), None, bound("3.0")]);
    // a constructor: its fields are its parameters
    assert_eq!(calls.slots("P(1.0)"), [bound("1.0")]);
    // a core primitive: a core function and a core module
    assert_eq!(calls.slots("ac_stim(1.0)"), [bound("1.0"), None]);
    assert_eq!(calls.slots("ac_stim(1.0, phase: 0.5)"), [bound("1.0"), bound("0.5")]);
    assert_eq!(calls.slots("noise(1.0)"), [bound("1.0"), None]);
    assert_eq!(calls.slots("noise(1.0, name: \"hiss\")"), [bound("1.0"), bound("\"hiss\"")]);
    // a placement of a module with a result
    assert_eq!(calls.slots("G(1.0)"), [bound("1.0"), None, None]);
    assert_eq!(calls.slots("G(1.0, j: 3.0)"), [bound("1.0"), None, bound("3.0")]);
    assert_eq!(calls.slots("G(1.0, 2.0, 3.0)"), [bound("1.0"), bound("2.0"), bound("3.0")]);

    // the one rule refuses alike whatever the callee: a name that is no optional parameter or one already bound is `E0140`,
    // a required parameter left out or an argument past the last is `E0141`, for a method as for a function
    for (call, code) in [
        ("p.m(1.0, w: 2.0)", "E0140"),
        ("p.m(1.0, 2.0, b: 3.0)", "E0140"),
        ("p.m(a: 1.0)", "E0140"),
        ("p.m()", "E0141"),
        ("p.m(1.0, 2.0, 3.0, 4.0)", "E0141"),
        ("Tr::t(p)", "E0141"),
        ("ac_stim()", "E0141"),
        ("noise()", "E0141"),
        ("P()", "E0141"),
        ("P(1.0, 2.0)", "E0141"),
    ] {
        let (src, found) = CheckedSource::body_diagnostics(CALLABLES, &format!("let p = P(1.0); let r = {call};"));
        assert!(CheckedSource::codes(&found).contains(&code.to_string()), "{call}: {:?}", CheckedSource::codes(&found));
        assert!(found.iter().filter(|finding| finding.diagnostic.code == code).all(|finding| call.contains(CheckedSource::snippet(&src, finding))), "{call}: the finding is at the call or its argument");
    }
}

#[test]
fn edge10_fn_f_u8_b_u8_c_u8() {
    // Edge case 10: `fn f(a: u8, b: u8?, c: u8?)` called as `f(1)`, `f(1, 2)`, `f(1, c: 3)` and `f(1, None, Some(3))` gives
    // `(b, c)` = `(None, None)`, `(Some(2), None)`, `(None, Some(3))` and `(None, Some(3))`: a slot left out is `None`, a plain
    // value is `Some` of it, and `None` and `Some(3)` pass as they are.
    let calls = BoundCalls::of(
        "fn f(a: u8, b: u8?, c: u8?) -> u8 { a }",
        "",
        "let r0 = f(1); let r1 = f(1, 2); let r2 = f(1, c: 3); let r3 = f(1, None, Some(3));",
    );
    assert_eq!(calls.values("f(1)")[1..], ["None", "None"]);
    assert_eq!(calls.values("f(1, 2)")[1..], ["Some(2)", "None"]);
    assert_eq!(calls.values("f(1, c: 3)")[1..], ["None", "Some(3)"]);
    assert_eq!(calls.values("f(1, None, Some(3))")[1..], ["None", "Some(3)"]);
}

/// A model's own type that implements `Omittable`, and a function whose trailing parameters are of it and of `f64?`.
const OMITTABLE: &str = "pub struct W(f64);
impl Omittable for W { fn omitted() -> W { W(2.0) } }
pub struct V(f64);
fn h(a: f64, w: W, b: f64?) -> f64 { w.0 + b.unwrap_or(0.0) }
fn r(a: f64, v: V) -> f64 { a }";

impl BoundCalls {
    /// Where the `omitted` function the slot `slot` of the call `call` takes its value from is declared, after a clean
    /// check: whether in `std`, and the type its `impl` is written for.
    fn omitted(&self, call: &str, slot: usize) -> (bool, String) {
        let design = CheckedSource::design_of(&self.source);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("expected a clean check: {:?}\n{}", CheckedSource::codes(&found), self.source));
        let expr = CheckedSource::expression_of(&design, &self.source, call);
        let omission = types.omitted(expr, slot).unwrap_or_else(|| panic!("no omission for slot {slot} of `{call}`"));
        let owner = design.declaration_data(omission.item).parent.expect("an impl function has its impl");
        (design.is_declared_in_std(omission.item), BoundCalls::implemented_for(&design, owner))
    }

    /// The type the `impl` block `owner` is written for, as written (`W`, `T?`).
    fn implemented_for(design: &Design, owner: DeclarationId) -> String {
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { panic!("not an impl") };
        BoundCalls::type_text(design, data.self_value_type)
    }

    /// A written type of a path or of the form `T?`, as written.
    fn type_text(design: &Design, ty: BodyTypeId) -> String {
        match &design.type_node(ty).kind {
            BodyTypeKind::Path(path) => design.path_node(*path).segments.last().map_or_else(String::new, |segment| segment.name.text.clone()),
            BodyTypeKind::Optional(inner) => format!("{}?", BoundCalls::type_text(design, *inner)),
            other => panic!("an impl of `Omittable` for {other:?}"),
        }
    }
}

#[test]
fn call01_ac2_optional_parameter_left_out_value_omittable_omitted() {
    // CALL-01 AC 2: a left-out optional parameter is `Omittable::omitted()` of its type, `None` for `T?`; the optional
    // parameters are those whose type implements `Omittable`, whatever the type, so a model's own impl makes its type
    // optional too, and `Option` is the one `std` type that implements it.
    let calls = BoundCalls::of(OMITTABLE, "", "let x0 = h(1.0); let x1 = h(1.0, W(3.0)); let x2 = h(1.0, b: 4.0);");
    assert_eq!(calls.slots("h(1.0)"), [BoundCalls::bound("1.0"), None, None]);
    // the slot of `W` is the model's `omitted`, the slot of `f64?` the one `std` writes for `T?`
    assert_eq!(calls.omitted("h(1.0)", 1), (false, "W".to_string()));
    assert_eq!(calls.omitted("h(1.0)", 2), (true, "T?".to_string()));
    assert_eq!(calls.omitted("h(1.0, b: 4.0)", 1), (false, "W".to_string()));
    assert_eq!(calls.values("h(1.0, W(3.0))")[1..], ["W(3.0)", "None"]);
    // a type with no impl of `Omittable` is required: leaving it out is the wrong count
    let (_, found) = CheckedSource::body_diagnostics(OMITTABLE, "let y = r(1.0);");
    assert_eq!(CheckedSource::codes(&found), ["E0141"]);

    // `Option` is the one `std` type that implements `Omittable`
    let design = CheckedSource::design_of("module Top() { }");
    let impls: Vec<String> = (0..design.declaration_count() as u32)
        .map(DeclarationId)
        .filter(|declaration| design.is_declared_in_std(*declaration))
        .filter(|declaration| match &design.declaration_data(*declaration).kind {
            DeclarationKind::Impl(data) => data.trait_.is_some_and(|path| design.path_node(path).segments.last().is_some_and(|segment| design.language_items().declaration(LanguageItem::OmittableOmitted).and_then(|function| design.declaration_data(function).parent).map(PomResolution::Declaration) == Some(segment.resolution))),
            _ => false,
        })
        .map(|declaration| BoundCalls::implemented_for(&design, declaration))
        .collect();
    assert_eq!(impls, ["T?"]);

    // the value of a left-out slot, folded and lowered: `W::omitted()` is `W(2.0)` and the left-out `f64?` is `None`, so
    // `h(1.0)` is `2.0` in a param's const evaluation and in the code of the `analog` block
    let source = format!("{OMITTABLE}\nmodule Top() {{ p: f64 = h(1.0); q: f64 = h(1.0, W(3.0), 4.0); }}\nanalog for Top {{ let x = h(p); }}");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(IrReading::default_of(&ir, "p"), TypeConstant::Real(2.0.into()));
    assert_eq!(IrReading::default_of(&ir, "q"), TypeConstant::Real(7.0.into()));
    let printed = ir.print_structural();
    assert!(printed.contains("omitted"), "the `analog` block calls the model's `omitted`:\n{printed}");
}

/// A function with an `Option` parameter, a model's own type that implements `Lift<f64>`, and a type that implements
/// `Lift` from two integer types.
const LIFTS: &str = "fn f(a: f64, b: f64?) -> f64 { a + b.unwrap_or(0.0) }
pub struct W(f64);
impl Lift<f64> for W { fn lift(x: f64) -> W { W(x * 2.0) } }
fn g(w: W) -> f64 { w.0 }
pub struct V(u16);
impl Lift<u8> for V { fn lift(x: u8) -> V { V(1) } }
impl Lift<u16> for V { fn lift(x: u16) -> V { V(2) } }
fn v(x: V) -> u16 { x.0 }";

impl BoundCalls {
    /// For the argument written `argument` in the clean check, whether it is lifted, and when it is, whether by the impl of
    /// `std` and the type that impl is written for.
    fn lift_of(&self, argument: &str) -> Option<(bool, String)> {
        let design = CheckedSource::design_of(&self.source);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("expected a clean check: {:?}\n{}", CheckedSource::codes(&found), self.source));
        let expr = CheckedSource::expression_of(&design, &self.source, argument);
        let lift = types.lifted(expr)?;
        let owner = design.declaration_data(lift.item).parent.expect("an impl function has its impl");
        Some((design.is_declared_in_std(lift.item), BoundCalls::implemented_for(&design, owner)))
    }

    /// The codes of the check of `body` over `items`, which must not check clean.
    fn codes(items: &str, body: &str) -> Vec<String> {
        CheckedSource::codes(&CheckedSource::body_diagnostics(items, body).1)
    }
}

#[test]
fn call01_ac3_argument_does_not_unify_parameter_s_type() {
    // CALL-01 AC 3: an argument that does not unify with its parameter's type `P` is passed as `Lift::lift(x)` through the
    // one impl `P: Lift<U>` that accepts it: `std`'s `impl<T> Lift<T> for T?` gives `Some(0.5)` for a `f64?`, and a model's
    // own impl lifts its type the same way.
    let calls = BoundCalls::of(LIFTS, "", "let x0 = f(1.0, 0.5); let x1 = g(1.5); let x2 = ac_stim(1.0, 0.25);");
    assert_eq!(calls.lift_of("0.5"), Some((true, "T?".to_string())));
    assert_eq!(calls.values("f(1.0, 0.5)"), ["1.0", "Some(0.5)"]);
    assert_eq!(calls.lift_of("0.25"), Some((true, "T?".to_string())), "a core primitive's argument is lifted alike");
    assert_eq!(calls.lift_of("1.5"), Some((false, "W".to_string())));
    // the model's lift runs: in a param's const evaluation and in the code of the `analog` block
    let source = format!("{LIFTS}\nmodule Top() {{ p: f64 = g(1.5); }}\nanalog for Top {{ let y = g(p); }}");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(IrReading::default_of(&ir, "p"), TypeConstant::Real(3.0.into()));
    let printed = ir.print_structural();
    assert!(printed.contains("lift"), "the `analog` block calls the model's `lift`:\n{printed}");
}

#[test]
fn call01_ac4_argument_unifies_parameter_s_type_pass_not() {
    // CALL-01 AC 4: an argument that unifies with its parameter's type passes as it is and is not lifted: `Some(0.5)` and
    // `None` for a `f64?`, a `W` for a `W`.
    let calls = BoundCalls::of(LIFTS, "", "let x0 = f(1.0, Some(0.5)); let x1 = f(1.0, None); let x2 = g(W(1.0));");
    assert_eq!(calls.lift_of("Some(0.5)"), None);
    assert_eq!(calls.lift_of("None"), None);
    assert_eq!(calls.lift_of("W(1.0)"), None);
    assert_eq!(calls.values("f(1.0, Some(0.5))"), ["1.0", "Some(0.5)"]);
    assert_eq!(calls.values("f(1.0, None)"), ["1.0", "None"]);
}

#[test]
fn call01_ac5_consult_lift_only_argument_call_connection_placement() {
    // CALL-01 AC 5: `Lift` is consulted at an argument of a call, a connection of a placement and a value of a param block,
    // once and never in a chain; never at a receiver, an operand of an operator, a `let`, a result or a field.
    let items = "module G(x: f64, k: f64?) -> f64 { x }
module M() { o: f64? = None; }
pub struct S { o: f64? }
fn twice(b: Option<Option<f64>>) -> f64 { 0.0 }";
    let calls = BoundCalls::of(items, "let g0 = G(1.0, 2.0); let m0 = M() { o: 3.0 };", "let s = 0.0;");
    assert_eq!(calls.lift_of("2.0"), Some((true, "T?".to_string())), "a connection of a placement");
    assert_eq!(calls.lift_of("3.0"), Some((true, "T?".to_string())), "a value of a param block");
    for (body, code) in [
        ("let y: f64? = 1.0;", "E0180"),
        ("let s = S { o: 1.0 };", "E0180"),
        ("let o: f64? = None; let e = o == 1.0;", "E0180"),
        ("let r = 1.5.unwrap_or(2.0);", "E0161"),
        ("let t = twice(1.0);", "E0180"),
    ] {
        let found = BoundCalls::codes(items, body);
        assert!(found.contains(&code.to_string()), "{body}: {found:?}");
    }
    let found = BoundCalls::codes("fn r() -> f64? { 1.0 }", "let x = r();");
    assert!(found.contains(&"E0180".to_string()), "a result: {found:?}");
}

#[test]
fn call01_ac6_parameter_s_type_bare_type_parameter_argument() {
    // CALL-01 AC 6: a parameter whose type is a bare type parameter is bound by its argument and nothing is lifted; two
    // impls that accept one argument are `E0181`; none, the types differing, is `E0180`.
    let items = format!("{LIFTS}\nfn k<T>(a: T, b: T) -> T {{ a }}");
    let calls = BoundCalls::of(&items, "", "let x = k(Some(1.0), Some(2.0));");
    assert_eq!(calls.lift_of("Some(2.0)"), None);
    assert_eq!(BoundCalls::codes(&items, "let x = k(Some(1.0), 2.0);"), ["E0180"]);
    assert_eq!(BoundCalls::codes(&items, "let x = v(3);"), ["E0181"]);
    assert_eq!(BoundCalls::codes(&items, "let x = v(3.0);"), ["E0180"]);
    // §3.2.3: a literal with no suffix is decided by one rule wherever it sits, the argument itself or the value of a block or a
    // branch of it: two impls whose types it may take are `E0181`, for an integer literal and a float one alike
    assert_eq!(BoundCalls::codes(&items, "let x = v({ 3 });"), ["E0181"]);
    let floats = format!("{items}\npub struct Y(f64);\nimpl Lift<f64> for Y {{ fn lift(x: f64) -> Y {{ Y(x) }} }}\nimpl Lift<f32> for Y {{ fn lift(x: f32) -> Y {{ Y(2.0) }} }}\nfn y(a: Y) -> f64 {{ a.0 }}");
    for call in ["let x = y(1.5);", "let x = y({ 1.5 });", "let x = y(if true { 1.5 } else { 2.5 });"] {
        assert_eq!(BoundCalls::codes(&floats, call), ["E0181"], "{call}");
    }
    let calls = BoundCalls::of(&items, "", "let x = v(3u8);");
    assert_eq!(calls.lift_of("3u8"), Some((false, "V".to_string())), "one impl accepts a `u8`");
    // the same rule reaches a literal carried by an item of a tuple, an array or the payload of `Some`: two impls whose types
    // take every part are `E0181` (they were lifted by the first, silently); a part with a type of its own leaves one
    let parts = format!("{items}\npub struct TT(f64);\nimpl Lift<(f64, f64)> for TT {{ fn lift(x: (f64, f64)) -> TT {{ TT(x.0) }} }}\nimpl Lift<(f32, f32)> for TT {{ fn lift(x: (f32, f32)) -> TT {{ TT(2.0) }} }}\nimpl Lift<[f64; 2]> for TT {{ fn lift(x: [f64; 2]) -> TT {{ TT(x[0]) }} }}\nimpl Lift<[f32; 2]> for TT {{ fn lift(x: [f32; 2]) -> TT {{ TT(2.0) }} }}\nimpl Lift<f64?> for TT {{ fn lift(x: f64?) -> TT {{ TT(1.0) }} }}\nimpl Lift<f32?> for TT {{ fn lift(x: f32?) -> TT {{ TT(2.0) }} }}\nfn tt(a: TT) -> f64 {{ a.0 }}");
    for call in ["let x = tt((1.5, 2.5));", "let x = tt([1.5, 2.5]);", "let x = tt([1.5; 2]);", "let x = tt(Some(1.5));", "let x = tt({ (1.5, 2.5) });"] {
        assert_eq!(BoundCalls::codes(&parts, call), ["E0181"], "{call}");
    }
    // the branches of an `if` narrow the impls together: two literal branches stay ambiguous; a written `f32` in one branch
    // fixes the float literals of both, which the `if` joins (§1.4.4), so the argument is a `(f32, f32)` and one impl lifts it
    // (re-pinned from `E0180`: the literal `(1.5, 2.5)` was typed as the first impl's `(f64, f64)` before the join, T528)
    assert_eq!(BoundCalls::codes(&parts, "let x = tt(if true { (1.5, 2.5) } else { (0.5, 0.5) });"), ["E0181"]);
    let joined = BoundCalls::of(&parts, "", "let x = tt(if false { (1.5, 2.5) } else { (0.5f32, 0.5) });");
    assert_eq!(joined.lift_of("if false { (1.5, 2.5) } else { (0.5f32, 0.5) }"), Some((false, "TT".to_string())));
    // `None` waits for its type as a literal does: beside `Some(1.5)` in another branch or arm, or beside a literal in a tuple,
    // it narrows the impls by the types it may become, never by the type the other part gave it, so two impls accepting the
    // argument are `E0181`, in a body and in a param value (it took the `f64?` impl, silently)
    let options = format!("{parts}\npub struct NP(f64);\nimpl Lift<(f64?, f64)> for NP {{ fn lift(x: (f64?, f64)) -> NP {{ NP(x.1) }} }}\nimpl Lift<(f32?, f32)> for NP {{ fn lift(x: (f32?, f32)) -> NP {{ NP(20.0) }} }}\nfn np(a: NP) -> f64 {{ a.0 }}");
    for call in [
        "tt(if true { Some(1.5) } else { None })",
        "tt(if true { None } else { Some(1.5) })",
        "tt(if false { Some(1.5) } else { None })",
        "tt(if false { None } else { Some(1.5) })",
        "tt(match 0 { 0 => Some(1.5), _ => None })",
        "tt(match 2 { 0 => None, 1 => None, _ => Some(3.5) })",
        "tt({ if true { Some(1.5) } else { None } })",
        "np(if true { (Some(1.5), 2.5) } else { (None, 0.5) })",
        "np((None, 2.5))",
    ] {
        assert_eq!(BoundCalls::codes(&options, &format!("let x = {call};")), ["E0181"], "body: {call}");
        let param = format!("{options}\nmodule Top() {{ k: f64 = {call}; }}");
        assert_eq!(CheckedSource::codes(&CheckedSource::expected_diagnostics(&param)), ["E0181"], "param: {call}");
    }
    // a generic call at the position that two impls accept, each with other arguments for it, is `E0181`, never the first impl
    // (`vr(pair(1.5, 2.5))` took the `f32` impl, the first written, silently), in a body and in a param value
    let calls = format!("{items}\npub struct VR(f64);\nimpl Lift<f32> for VR {{ fn lift(x: f32) -> VR {{ VR(20.0 + (x as f64)) }} }}\nimpl Lift<f64> for VR {{ fn lift(x: f64) -> VR {{ VR(x) }} }}\nfn vr(a: VR) -> f64 {{ a.0 }}\nfn pair<T>(a: T, b: T) -> T {{ a }}\nfn same<T>(x: T) -> T {{ x }}");
    for call in ["vr(pair(1.5, 2.5))", "vr(same(1.5))", "vr(same(same(1.5)))"] {
        assert_eq!(BoundCalls::codes(&calls, &format!("let x = {call};")), ["E0181"], "body: {call}");
        let param = format!("{calls}\nmodule Top() {{ k: f64 = {call}; }}");
        assert_eq!(CheckedSource::codes(&CheckedSource::expected_diagnostics(&param)), ["E0181"], "param: {call}");
    }
    // a generic call whose argument fits no type the position may take learns the first that agrees, and the argument is the
    // mismatch (`E0180`), not an open parameter (`E0181`)
    let boxes = format!("{items}\npub struct Bx<T>(T);\nimpl<T> Lift<T> for Bx<T> {{ fn lift(x: T) -> Bx<T> {{ Bx(x) }} }}\nfn sb<T>(a: Bx<T>) -> Bx<T> {{ a }}\nfn gbx(b: Bx<f64>) -> f64 {{ b.0 }}");
    assert_eq!(BoundCalls::codes(&boxes, "let x = gbx(sb(3u8));"), ["E0180"]);
    for (call, argument) in [("let x = tt((1.5f64, 2.5));", "(1.5f64, 2.5)"), ("let x = tt((2.5, 1.5f64));", "(2.5, 1.5f64)"), ("let x = tt([1.5f64, 2.5]);", "[1.5f64, 2.5]"), ("let x = tt(Some(1.5f64));", "Some(1.5f64)")] {
        assert_eq!(BoundCalls::of(&parts, "", call).lift_of(argument), Some((false, "TT".to_string())), "{call}");
    }
}

#[test]
fn edge11_fn_g_b_u8_called_g_some() {
    // Edge case 11: `Some(None)` for a parameter of type `Option<Option<u8>>`, and `None` for it, pass as they are: each
    // unifies, so nothing is lifted, and `None` is never `Some(None)`.
    let items = "fn g(b: Option<Option<u8>>) -> u8 { 0 }";
    let calls = BoundCalls::of(items, "", "let x0 = g(Some(None));");
    assert_eq!(calls.lift_of("Some(None)"), None);
    assert_eq!(calls.values("g(Some(None))"), ["Some(None)"]);
    let calls = BoundCalls::of(items, "", "let x1 = g(None);");
    assert_eq!(calls.lift_of("None"), None);
    assert_eq!(calls.values("g(None)"), ["None"]);
}

#[test]
fn an_argument_lifts_only_when_it_does_not_fit_as_written() {
    // §3.2.3, one rule: the argument is typed once and passed as it is when its type unifies with the parameter's, lifted, one
    // step, only when it does not, whatever it is written as: `Some(3u8)` is an `Option<u8>`, so for an `Option<Option<u8>>` it
    // is `Some(Some(3u8))`, as `3u8` is `Some(3)` for an `Option<u8>`; `Some(None)` is the `Option<Option<u8>>` it is written as
    let items = "fn gg(b: Option<Option<u8>>) -> u8 { 0 }";
    let calls = BoundCalls::of(items, "", "let x0 = gg(Some(3u8)); let x2 = gg(Some(None));");
    assert_eq!(calls.lift_of("Some(3u8)"), Some((true, "T?".to_string())));
    assert_eq!(calls.values("gg(Some(3u8))"), ["Some(Some(3u8))"]);
    assert_eq!(calls.lift_of("Some(None)"), None);
    // a lift is one step: `3u8` would need two to reach an `Option<Option<u8>>`
    assert_eq!(BoundCalls::codes(items, "let y = gg(3u8);"), ["E0180"]);
}

/// A function pointer, a function generic over an `Fn` bound, and a tuple struct.
const FUNCTION_VALUES: &str = "fn twice(x: f64) -> f64 { x * 2.0 }
fn through<F: Fn(f64) -> f64>(f: F) -> f64 { f(x: 1.0) }
fn short<F: Fn(f64) -> f64>(f: F) -> f64 { f() }
pub struct P(f64);";

impl BoundCalls {
    /// The code and the written text of each diagnostic of checking `body` over `items`, which must not check clean.
    fn findings(items: &str, body: &str) -> Vec<(String, String)> {
        let (source, found) = CheckedSource::body_diagnostics(items, body);
        found.iter().map(|diagnostic| (diagnostic.diagnostic.code.to_string(), source[diagnostic.diagnostic.span().range()].to_string())).collect()
    }
}

#[test]
fn call01_ac7_named_argument_given_function_value_fn_pointer() {
    // CALL-01 AC 7: a function value (a `fn` pointer, a value bounded by `Fn`, a closure) and a constructor have no
    // parameter names: a named argument there is `E0140`, at the name, and an argument left out is `E0141`.
    let named = [
        ("let p: fn(f64) -> f64 = twice; let y = p(x: 1.0);", "x"),
        ("let c = |v: f64| v + 1.0; let y = c(v: 1.0);", "v"),
        ("let s = P(a: 1.0);", "a"),
    ];
    for (body, name) in named {
        assert_eq!(BoundCalls::findings(FUNCTION_VALUES, body).iter().filter(|(code, _)| code == "E0140").map(|(_, at)| at.as_str()).collect::<Vec<_>>(), [name], "{body}");
    }
    // the `Fn` bound: `f(x: 1.0)` in `through`, reached by its call
    let found = BoundCalls::findings(FUNCTION_VALUES, "let y = through(twice);");
    assert!(found.contains(&("E0140".to_string(), "x".to_string())), "{found:?}");
    for body in ["let p: fn(f64) -> f64 = twice; let y = p();", "let c = |v: f64| v + 1.0; let y = c();", "let s = P();"] {
        assert_eq!(BoundCalls::codes(FUNCTION_VALUES, body), ["E0141"], "{body}");
    }
    assert!(BoundCalls::findings(FUNCTION_VALUES, "let y = short(twice);").iter().any(|(code, at)| code == "E0141" && at == "f()"));
    // the constructor is named as it is written
    let (_, found) = CheckedSource::body_diagnostics(FUNCTION_VALUES, "let s = P();");
    assert_eq!(found[0].diagnostic.message, "`P` takes 1 argument(s), found 0");
}

/// A function inlined at its call (it takes a handle), with two parameters whose type implements `Omittable`.
const INLINED: &str = "pub struct W(f64);
impl Omittable for W { fn omitted() -> W { W(5.0) } }
fn scaled<N: Potential<Voltage>>(a: N, b: W, c: W) -> f64 { v(a) * b.0 + c.0 }
module Top() { signal o: Electrical; }
analog for Top { i(o) +> scaled(o, c: W(3.0)); }";

#[test]
fn an_inlined_call_binds_each_parameter_by_its_slot() {
    // A function inlined at its call binds each parameter to the argument of its slot in the checker's binding (§3.2): the
    // named `c: W(3.0)` binds `c`, not the next parameter by position, and the `b` left out is `Omittable::omitted()`.
    let ir = SourceElaboration::ir(INLINED, "Top");
    // re-pinned by T180: an impl function's name carries the path of its trait (`FunctionName`)
    let printed = ir.print_structural();
    assert!(printed.contains("let scaled.b = \"W.std::traits::Omittable.omitted\"(); let scaled.c = (W(3.0) : t0);"), "`b` is `Omittable::omitted()`, `c` the argument named for it:\n{printed}");
    assert!(printed.contains("fn \"W.std::traits::Omittable.omitted\"() -> t0\n  (W(5.0) : t0)"), "{printed}");
}

#[test]
fn an_inherent_method_is_called_by_the_path_of_any_type() {
    // §3.7.9 (question 45): the receiver is the first argument, on a primitive as on a struct, and the call has the type of the dot form
    let items = "struct P { x: f64 }\nimpl P { fn twice(self) -> f64 { 2.0 * self.x } }\nconst ROOT: f64 = f64::sqrt(4.0);\n";
    let body = "let a = f64::sqrt(2.0); let b = f64::max(1.0, ROOT); let c = i32::abs(-2); let d = u8::pow(2, 3); let e = u8::wrapping_add(250, 10); let f = P::twice(P { x: 1.0 }); let g = f32::sqrt(2.0);";
    let source = CheckedSource::source(items, body);
    for (name, value_type) in [("a", CheckedType::F64), ("b", CheckedType::F64), ("c", CheckedType::Integer(32)), ("d", CheckedType::UnsignedInteger(8)), ("e", CheckedType::UnsignedInteger(8)), ("f", CheckedType::F64)] {
        assert_eq!(CheckedSource::binding_or_parameter_type(&source, name), value_type, "{name}");
    }
    // the receiver has the type of the path, and a call with none is a count that does not fit
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = f64::sqrt(true);"), "E0180", "expected `f64`, found `bool`");
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = f64::sqrt();"), "E0141", "argument(s), found 0");
}
