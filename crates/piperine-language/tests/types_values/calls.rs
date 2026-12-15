//! §3.2: the one argument binder of every call. A function, a method written `x.f(..)` or `T::f(x, ..)`, a
//! constructor, a core primitive and a placement bind their arguments by one rule, read back as the slots of the callee's
//! parameters the checker records.


use piperine_ir::TypeConstant;
use piperine_language::pom::{BodyTypeId, BodyTypeKind, DeclarationId, DeclarationKind, Design, LanguageItem};
use piperine_language::types::Types;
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
                Some(value) if types.implicit_some(*value) => format!("Some({})", &self.source[design.expression_node(*value).span.range()]),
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
         let d0 = delay(1.0, 2.0); let d1 = delay(1.0, 2.0, max: 4.0);",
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
    assert_eq!(calls.slots("delay(1.0, 2.0)"), [bound("1.0"), bound("2.0"), None]);
    assert_eq!(calls.slots("delay(1.0, 2.0, max: 4.0)"), [bound("1.0"), bound("2.0"), bound("4.0")]);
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
        ("delay(1.0)", "E0141"),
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
            DeclarationKind::Impl(data) => data.trait_.is_some_and(|path| design.path_node(path).segments.last().is_some_and(|segment| design.language_items().names(segment.resolution, LanguageItem::Omittable))),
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
