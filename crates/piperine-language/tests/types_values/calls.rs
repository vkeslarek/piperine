//! §3.2: the one argument binder of every call. A function, a method written `x.f(..)` or `T::f(x, ..)`, a
//! constructor, a core primitive and a placement bind their arguments by one rule, read back as the slots of the callee's
//! parameters the checker records.


use piperine_language::pom::Design;
use piperine_language::types::Types;
use piperine_language_fixtures::checked::CheckedSource;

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
