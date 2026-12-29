//! Scope: the checker's generic modules (part III §8): a generic module typed once at its
//! definition with its type, nature and const parameters opaque, the inference of a placement's arguments, the
//! behavior blocks bound to the module's generic names and const expressions in written types.


use piperine_language::pom::Design;
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::pom::PomSource;

/// The whole-model check of sources that write generic modules.
struct GenericModuleCheck;

impl GenericModuleCheck {
    /// The diagnostics of the check of `src`.
    fn found(src: &str) -> Vec<piperine_language::pom::DesignDiagnostic> {
        GenericSources::standard_found(src)
    }

    /// The codes of [`GenericModuleCheck::found`].
    fn codes(src: &str) -> Vec<String> {
        GenericSources::codes_of(&Self::found(src))
    }

    /// The codes and messages of [`GenericModuleCheck::found`].
    fn pairs(src: &str) -> Vec<(String, String)> {
        Self::found(src).iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }
}

#[test]
fn a_generic_module_body_is_checked_once_at_its_definition() {
    // GN-13 AC 1 (§0.3): a generic module nothing places is typed with its parameters opaque; a clean one passes, and a
    // method no bound gives is reported where it is written (`E0161` for a missing bound, `E0180` for a mismatch)
    let clean = "module Hold<T: Repr + Default>(in d: Bit<T>) { signal q: Bit<T>; }\n\
                 module Ladder<const N: usize>(a: E) where N >= 1 { signal rails: [E; N]; }\n\
                 module Short<S: Continuous>(a: S, b: S) { }\n\
                 analog<S> for Short<S> { potential(a, b) +> 0.0; }\n";
    assert!(GenericModuleCheck::codes(clean).is_empty(), "{:?}", GenericModuleCheck::found(clean).iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
    let wrong = "module Hold<T>(in d: Bit<T>) { }\nanalog<T> for Hold<T> { let x: bool = 1.0; }\n";
    let codes = GenericModuleCheck::codes(wrong);
    assert!(codes.iter().any(|code| code == "E0180") && codes.iter().all(|code| code != "P0001"), "{codes:?}");
    // §3.8.6: an operator the bounds do not give is refused at the definition, not at a placement
    let unbounded = "module Add<T: Repr>(in d: Bit<T>) { }\nanalog<T> for Add<T> { let x = d + d; }\n";
    let codes = GenericModuleCheck::codes(unbounded);
    assert!(!codes.is_empty() && codes.iter().all(|code| code != "P0001"), "{codes:?}");
}

#[test]
fn a_param_of_a_type_parameter_is_typed_under_its_bounds() {
    // GN-13 AC 1 (§8.1.15): `reset: T` is a value of the module's type parameter, its default and `where` checked
    // over it; a param of a template type (`C: Fn(f64)`) holds a template since generics T88 (GN-23)
    let clean = "module Dff<T: Repr + Default>(in d: Bit<T>) { reset: T = T::default(); }\n";
    assert_eq!(GenericModuleCheck::pairs(clean), vec![], "a param of T with a default over T");
    let wrong = "module Dff<T: Repr + Default>(in d: Bit<T>) { reset: T = true; }\n";
    assert!(GenericModuleCheck::codes(wrong).iter().any(|code| code == "E0432" || code == "E0180"), "{:?}", GenericModuleCheck::pairs(wrong));
    let template = "module Host<C: Fn(f64)>(x: Electrical) { cell: C; }\n";
    assert_eq!(GenericModuleCheck::pairs(template), vec![], "a param of a template type is typed");
}

#[test]
fn generic_module_arguments_are_explicit_or_inferred() {
    // GN-13 AC 1, GN-16 AC 2 (§3.8.5, §3.8.7): turbofish arguments, else inference from the connected carriers (a nature
    // from the nodes, a type from a `Bit<T>`, a const from an array's length), then the defaults
    let items = "module Short<S: Nature>(a: S, b: S) { }\n\
                 module Hold<T: Repr>(in d: Bit<T>) { }\n\
                 module Rail<const N: usize>(a: [Electrical; N]) { }\n\
                 module Idle<S: Nature = Electrical>() { x: f64; }\n";
    let clean = format!("{items}module Top() {{ signal a: Electrical; signal b: Electrical; signal d: Bit<bool> = false; signal rails: [Electrical; 3];\n\
                        let s = Short(a, b); let h = Hold(d); let r = Rail(rails); let i = Idle {{ x: 1.0 }}();\n\
                        let t = Hold::<bool>(d); let u = Rail::<3>(rails); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&clean), vec![], "every argument is explicit or inferred");
    // E0181: a parameter nothing gives (no default, no connection that names it)
    let open = format!("{items}module Top() {{ let r = Short(gnd, gnd); }}\n");
    let found = GenericModuleCheck::pairs(&open);
    assert!(found.iter().any(|(code, message)| code == "E0181" && message.contains("`S`")), "{found:?}");
    // E0187: a count and a bound
    let counted = format!("{items}module Top() {{ signal d: Bit<bool> = false; let h = Hold::<bool, bool>(d); }}\n");
    assert!(GenericModuleCheck::pairs(&counted).iter().any(|(code, _)| code == "E0187"));
    let unbound = format!("{items}module Top() {{ signal d: Bit<bool> = false; let h = Hold::<Electrical>(d); }}\n");
    assert!(GenericModuleCheck::pairs(&unbound).iter().any(|(code, _)| code == "E0187"), "{:?}", GenericModuleCheck::pairs(&unbound));
}

#[test]
fn a_param_block_gives_a_module_its_generic_arguments() {
    // §1.4.4: "Generic and const arguments are inferred from everything the use gives: the arguments, the param block, the
    // expected type"; §22.2.12 rules 2 and 3 for `zi_nd`, one user of it among others
    let items = "module Taps<const N: usize>(x: f64) -> f64 { c: [f64; N]; x }\n\
                 module Seeds<T: Repr>(x: f64) -> f64 { first: T; other: Option<T>; x }\n\
                 module Gaps<const N: usize>(x: f64) -> f64 { c: [Option<f64>; N]; x }\n";
    for (what, body) in [
        ("a length from an array", "let y = Taps(1.0) { c: [1.0, 2.0] };"),
        ("a length from an empty array", "let y = Taps(1.0) { c: [] };"),
        ("a length from an array whose items wait for their type", "let y = Gaps(1.0) { c: [None, None] };"),
        ("a type from a value, whatever the order", "let y = Seeds(1.0) { other: None, first: 3u8 };"),
        ("a template written with no argument", "let t = Seeds { first: 3u8, other: None }; let y = t(1.0);"),
        ("the filters of std", "let y = zi_nd(2.0, 1u) { num: [0.5, 0.5], den: [] }; let z = laplace_nd(1.0) { num: [1.0], den: [1.0, 1u] };"),
    ] {
        assert_eq!(GenericModuleCheck::pairs(&format!("{items}module Top() {{ {body} }}\n")), vec![], "{what}");
    }
    // a parameter the block does not name is still open
    let open = format!("{items}module Top() {{ let y = Seeds(1.0) {{ other: None }}; }}\n");
    assert!(GenericModuleCheck::pairs(&open).iter().any(|(code, _)| code == "E0181"), "{:?}", GenericModuleCheck::pairs(&open));
}

#[test]
fn a_value_input_of_a_generic_module_teaches_as_an_argument_of_a_call() {
    // §1.4.4, §3.2: a `None` takes the type of its port, a named argument teaches the port it names, a carrier read at a value
    // input gives the value it holds, and an expression at a `Bit<T>` port gives `T`
    let items = "module Held<T: Repr>(x: T, ic: Option<f64>, again: Option<T>) -> f64 { 1.0 }\n\
                 module Seen<T: Repr>(in s: Bit<T>) -> f64 { 1.0 }\n";
    for (what, body) in [
        ("a bare `None` at a port of a written type", "let y = Held(1u8, None);"),
        ("a bare `None` at a port of the open type", "let y = Held(1u8, None, None);"),
        ("a `None` before the argument that gives the type, by name", "let y = Held(1u8, None, again: None);"),
        ("a carrier read at a value input", "signal s: Bit<u8> = 1; let y = Held(s, Some(1.0));"),
        ("an expression at a carrier port", "signal s: Bit<u8> = 1; let y = Seen(s + 1);"),
        ("the modules of std", "signal a: Electrical; let y = idtmod(1.0, None, 1.0, None); let z = idt(1.0, None); let e = above(a, etol: None);"),
    ] {
        assert_eq!(GenericModuleCheck::pairs(&format!("{items}module Top() {{ {body} }}\n")), vec![], "{what}");
    }
}

#[test]
fn a_node_at_the_carrier_port_of_a_generic_module_is_refused_as_the_connection() {
    // §6.1: a node connected to a port of a discrete nature is `E0250`, with the generic argument written or left to inference
    let items = "module Seen<T: Repr>(in s: Bit<T>) -> f64 { 1.0 }\n";
    for call in ["Seen::<u8>(a)", "Seen(a)", "Seen(gnd)", "since(a)"] {
        let found = GenericModuleCheck::pairs(&format!("{items}module Top() {{ signal a: Electrical; let y = {call}; }}\n"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0250"], "{call}: {found:?}");
    }
}

#[test]
fn two_natures_for_one_nature_parameter_are_e0180_naming_both() {
    // GN-16 AC 2 (DC4): `Short(a_el, b_th)` gives `S` two natures, so the inference fails as a type mismatch naming both
    let src = "module Short<S: Nature>(a: S, b: S) { }\n\
               module Top() { signal a: Electrical; signal b: Thermal; let s = Short(a, b); }\n";
    let found = GenericModuleCheck::pairs(src);
    let mismatch = found.iter().find(|(code, _)| code == "E0180").unwrap_or_else(|| panic!("{found:?}"));
    assert!(mismatch.1.contains("Electrical") && mismatch.1.contains("Thermal"), "{mismatch:?}");
}


#[test]
fn an_underscore_generic_argument_is_inferred() {
    // GN-13 AC 1 (§1.2.12, spec index row 22): `_` in the generic arguments of a placement is as if left out
    let items = "module Short<S: Nature>(a: S, b: S) { }\nmodule Rail<const N: usize>(a: [Electrical; N]) { }\n";
    let clean = format!("{items}module Top() {{ signal a: Electrical; signal b: Electrical; signal rails: [Electrical; 3]; let s = Short::<_>(a, b); let r = Rail::<_>(rails); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&clean), vec![], "`_` is inferred from the connections");
    let open = format!("{items}module Top() {{ let s = Short::<_>(gnd, gnd); }}\n");
    let found = GenericModuleCheck::pairs(&open);
    assert!(found.iter().any(|(code, message)| code == "E0181" && message.contains("`S`")), "{found:?}");
}

#[test]
fn a_generic_placement_feeds_back_through_its_unknown() {
    // GN-16 AC 2 (§8.3.5): `let y = idt((x - y) / tau)` reads its own result, legal because `idt`'s result reads only its
    // node; a generic placement is pushed on `placing` like any other, so the feedback rule runs (no `E0332`)
    let items = "module Integ<S: Conservative>(x: f64) -> f64 { signal n: S; potential(n) }\n\
                 analog<S> for Integ<S> { flow(n) +> ddt(n) - x; }\n";
    let clean = format!("{items}module Lowpass(o: Electrical) {{ input: f64; let y = Integ::<Electrical>(input - y); }}\n");
    let found = GenericModuleCheck::pairs(&clean);
    assert!(found.iter().all(|(code, _)| code != "E0332"), "{found:?}");
    // the Book's `lowpass` over the standard library's `idt`
    let book = "module lowpass(x: f64, tau: f64) -> f64 { let y = idt((x - y) / tau); y }\n";
    let found = GenericModuleCheck::pairs(book);
    assert!(found.iter().all(|(code, _)| code != "E0332"), "{found:?}");
}

#[test]
fn a_carrier_handed_to_a_generic_out_port_needs_no_initial_value() {
    // GN-16 AC 2 (§3.3.4): the carrier a generic placement's `out` port drives needs no initial value of its own, and a
    // carrier nothing drives still does (`bool` has no `Default`)
    let items = "module Drive<S: Nature>(a: S, out q: Bit = false) { }\n";
    let handed = format!("{items}module Top() {{ signal a: Electrical; signal s: Bit; let d = Drive::<Electrical>(a, s); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&handed), vec![], "handed to an `out` port, the carrier needs no initial value");
    let alone = format!("{items}module Top() {{ signal s: Bit; }}\n");
    assert!(GenericModuleCheck::pairs(&alone).iter().any(|(code, _)| code == "E0187"), "{:?}", GenericModuleCheck::pairs(&alone));
}

#[test]
fn a_behavior_block_binds_its_modules_generic_names() {
    // GN-13 AC 2 (§8): inside `analog<S> for idt<S>` and `digital<T> for Setup<T>` the module's names are in scope with the
    // module's types: `signal y: S` is a node of the nature parameter, `Bit<T>` a carrier of the type parameter
    let analog = "module Integ<S: Conservative>(x: f64) -> f64 { signal y: S; potential(y) }\n\
                  analog<S> for Integ<S> { flow(y) +> ddt(y) - x; }\n";
    assert_eq!(GenericModuleCheck::pairs(analog), vec![], "the nature parameter is read inside the block");
    let digital = "module Latch<T: Repr + Default>(in clk: Bit, in d: Bit<T>) { signal q: Bit<T>; }\n\
                   digital<T> for Latch<T> { on clk.rise() { q <- d; } }\n";
    assert_eq!(GenericModuleCheck::pairs(digital), vec![], "the type parameter is read inside the block");
    // a body that treats `T` as a type it is not is the mismatch, at the definition
    let wrong = "module Latch<T: Repr + Default>(in clk: Bit, in d: Bit<T>) { signal q: Bit<T>; }\n\
                 digital<T> for Latch<T> { on clk.rise() { q <- true; } }\n";
    assert!(GenericModuleCheck::pairs(wrong).iter().any(|(code, message)| code == "E0432" && message.contains("expected `T`, found `bool`")), "{:?}", GenericModuleCheck::pairs(wrong));
}

#[test]
fn behavior_names_that_differ_are_e0403_naming_both_lists() {
    // GN-13 AC 3 (§8): a block whose list differs from the module's in name, number or order is `E0403` naming both lists
    let cases = [("analog<T> for Short<T> { }", "<T>", "<S>"), ("analog<S, U> for Short<S, U> { }", "<S, U>", "<S>"), ("analog<B, A> for Pair<B, A> { }", "<B, A>", "<A, B>")];
    for (block, written, declared) in cases {
        let src = format!("module Short<S: Nature>(a: S, b: S) {{ }}\nmodule Pair<A: Nature, B: Nature>(a: A, b: B) {{ }}\n{block}\n");
        let design = Design::builder().source("top.msl", format!("{}{src}", GenericSources::HEAD)).build();
        let found: Vec<_> = design.diagnostics().iter().filter(|d| d.diagnostic.code == "E0403").collect();
        assert_eq!(found.len(), 1, "{block}: {:?}", PomSource::codes(&design));
        let message = &found[0].diagnostic.message;
        assert!(message.contains(&format!("`{written}`")) && message.contains(&format!("`{declared}`")), "{block}: {message}");
    }
}


#[test]
fn a_block_header_that_declares_its_names_is_told_it_repeats_them() {
    // §10 rule 6: `const N: usize` in a header is the module's declaration written again, not a reserved word out of place
    for header in ["digital<C, const N: usize> for M<C, N> { }", "analog<C: Nature, N> for M<C, N> { }"] {
        let src = format!("module M<C: Nature, const N: usize>(a: C) {{ }}\n{header}\n");
        let design = Design::builder().source("top.msl", format!("{}{src}", GenericSources::HEAD)).build();
        let messages: Vec<_> = design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect();
        assert_eq!(messages.len(), 1, "{header}: {messages:?}");
        assert!(messages[0].0 == "E0403" && messages[0].1.contains("a block header repeats the generic names of its module only"), "{header}: {messages:?}");
    }
}

#[test]
fn const_expressions_in_written_types_are_accepted_everywhere() {
    // GN-14 AC 1 (§1.2.5, §3.8.5): a const expression in a written type is accepted outside a generic function too: an
    // integer width in a generic function's signature, an array length in a generic module's items; none is `P0001`
    let clean = "fn widen<const A: usize>(x: UInt<{A + 1}>) -> UInt<{A + 1}> { x }\n\
                 module Taps<const N: usize, const D: usize>(a: [Electrical; N]) where D >= 1 {\n\
                     signal rails: [Electrical; N + 1];\n\
                     signal states: [State; D - 1];\n\
                 }\n";
    assert_eq!(GenericModuleCheck::pairs(clean), vec![], "const expressions in written types");
    // and outside any generic item: a const expression is a written length or width there as well
    let plain = "const K: usize = 2;\nfn widen(x: UInt<{K + 1}>) -> UInt<{K + 1}> { x }\nmodule Taps(a: Electrical) { signal rails: [Electrical; K + 1]; signal states: [State; {K * 2}]; }\n";
    let found = GenericModuleCheck::pairs(plain);
    assert!(found.iter().all(|(code, _)| code != "P0001"), "{found:?}");
    // a width that no const expression makes valid is the width error, not an unsupported form
    let negative = "fn bad(x: Int<-1>) -> bool { true }\n";
    let found = GenericModuleCheck::pairs(negative);
    assert!(!found.is_empty() && found.iter().all(|(code, _)| code != "P0001"), "{found:?}");
}

/// A resolved net nature of the two tests below: `Level` combines drives of `Driven` by strength.
const RESOLVED_LINE: &str = "nature Line; impl Discrete<Driven> for Line {}\n\
    impl Resolve<Driven> for Line { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }\n\
    nature Plain; impl Discrete<bool> for Plain {}\n";

#[test]
fn a_nature_parameter_bound_by_resolve_is_a_resolved_carrier_in_the_body() {
    // §22.3, §4 rule 8: `W: Nature + Resolve<Driven>` makes `w` a resolved discrete carrier of the body: it is defined
    // with a `Driven` (the drive type `X`), read as its value `StandardValue` (`X` when the bound is written once) and `others()`
    // gives `StandardValue`; a drive of another type is `E0180` naming `Driven`
    let clean = "module Drive<W: Nature + Resolve<Driven>>(w: W, in d: Bit) { w = if d { Driven::strong(true) } else { Driven::Z }; }\n\
                 module Join<W: Nature + Resolve<Driven>>(a: W, b: W) { b = a.others(); }\n\
                 module Both<W: Nature + Resolve<Driven, Driven>>(w: W) { w = Driven::pull(true); }\n";
    assert_eq!(GenericModuleCheck::pairs(clean), vec![], "drives typed `Driven`, `others()` typed `Driven`");
    let wrong = "module Drive<W: Nature + Resolve<Driven>>(w: W) { w = true; }\n";
    let found = GenericModuleCheck::pairs(wrong);
    assert!(found.iter().any(|(code, message)| code == "E0180" && message.contains("Driven")), "{found:?}");
}

#[test]
fn a_placement_on_a_nature_without_the_resolve_impl_is_e0187_naming_nature_and_bound() {
    // §3.8.7: the nature a placement gives must satisfy `Resolve<Driven>`: `Line` does, `Plain` has no `impl Resolve`
    let module = "module Drive<W: Nature + Resolve<Driven>>(w: W) { w = Driven::pull(true); }\n";
    let on_line = format!("{RESOLVED_LINE}{module}module Top() {{ signal n: Line; let d = Drive(n); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&on_line), vec![], "`Line` has `impl Resolve<Driven>`");
    let on_plain = format!("{RESOLVED_LINE}{module}module Top() {{ signal n: Plain; let d = Drive(n); }}\n");
    let found = GenericModuleCheck::pairs(&on_plain);
    assert!(found.iter().any(|(code, message)| code == "E0187" && message.contains("Plain") && message.contains("Resolve<Driven>")), "{found:?}");
}

/// `Resolve<X>` is `Resolve<X, X>` (§4 rule 8, §3.8.7): a net that resolves its drives to another type does not meet it, and meets the
/// bound that writes that type; more than two arguments, or none, are `E0187`.
#[test]
fn a_resolve_bound_that_writes_no_value_wants_the_drive_type() {
    let nets = "nature Any; impl Discrete<bool> for Any {}\n\
                impl Resolve<Driven, bool> for Any { fn resolve<const N: usize>(drives: [Driven; N]) -> bool { true } }\n";
    let placed = |bound: &str| GenericModuleCheck::pairs(&format!("{nets}module Drive<W: Nature + {bound}>(w: W) {{ w = Driven::pull(true); }}\nmodule Top() {{ signal n: Any; let d = Drive(n); }}\n"));
    assert_eq!(placed("Resolve<Driven, bool>"), vec![]);
    for bound in ["Resolve<Driven>", "Resolve<Driven, bool, bool>", "Resolve"] {
        let found = placed(bound);
        assert!(!found.is_empty() && found.iter().all(|(code, _)| code == "E0187"), "{bound}: {found:?}");
    }
}

#[test]
fn a_resolve_bound_takes_one_or_two_arguments_and_a_nature() {
    // §4 rule 8: `Resolve` with no argument or with three is `E0187`
    for (source, what) in [
        ("module M<W: Nature + Resolve>(w: W) { }\n", "no argument"),
        ("module M<W: Nature + Resolve<Driven, Driven, Driven>>(w: W) { }\n", "three arguments"),
    ] {
        assert!(GenericModuleCheck::codes(source).iter().any(|code| code == "E0187"), "{what}: {:?}", GenericModuleCheck::pairs(source));
    }
    // re-pinned (round 3 of 4e, B1): `Resolve<X, V>: Discrete<V>` and `Discrete<V>: Nature`, so a parameter bounded by
    // `Resolve` alone is a nature by its supertraits (§3.7.3), as `N: Continuous` is, and needs no `Nature` written
    let alone = "module M<W: Resolve<Driven>>(w: W) { }\n";
    assert_eq!(GenericModuleCheck::codes(alone), Vec::<String>::new(), "{:?}", GenericModuleCheck::pairs(alone));
}

/// The templates and the device the `Fn` bound over a const generic tests place. The device's second port is `reference`, not
/// `gnd`: no port takes the name of the reference node (§6 rule 1, `E0903`), and the placements connect `gnd` to it.
const FN_BOUND_ITEMS: &str = "module Bv<const V: usize, F: Fn([Electrical; V]) -> f64>(y: Electrical, reference: Electrical, controls: [Electrical; V]) { }\n\
                              module twice(nets: [Electrical; 2]) -> f64 { 2.0 }\n\
                              module triple(nets: [Electrical; 3]) -> f64 { 3.0 }\n";

#[test]
fn an_fn_bound_over_a_const_generic_reads_the_instantiation() {
    // SM-19 (§8.4.5, SM-06): the inputs of `Fn([Electrical; V])` are read at the device's `V`, written or inferred
    let written = format!("{FN_BOUND_ITEMS}module Top() {{ signal y: Electrical; signal rails: [Electrical; 2]; let d = Bv::<2, twice>(y, gnd, rails); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&written), vec![], "V is written");
    let inferred = format!("{FN_BOUND_ITEMS}module Top() {{ signal y: Electrical; signal rails: [Electrical; 2]; let d = Bv::<_, twice>(y, gnd, rails); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&inferred), vec![], "V is inferred from the connection");
}

#[test]
fn a_template_of_another_length_is_e0360_naming_both() {
    // SM-19: `[Electrical; 3]` at `V = 2` stays `E0360`, and the message names both lengths
    let src = format!("{FN_BOUND_ITEMS}module Top() {{ signal y: Electrical; signal rails: [Electrical; 2]; let d = Bv::<2, triple>(y, gnd, rails); }}\n");
    let found = GenericModuleCheck::pairs(&src);
    let refused = found.iter().find(|(code, _)| code == "E0360").unwrap_or_else(|| panic!("{found:?}"));
    assert!(refused.1.contains("; 3]") && refused.1.contains("; 2]"), "{refused:?}");
}

/// The waveform trait, two waveforms and a source generic over one with a default.
const WAVEFORM_ITEMS: &str = "trait Waveform { }\n\
                              module no_waveform() -> f64 { 0.0 }\n\
                              module ramp() -> f64 { slope: f64 = 1.0; slope }\n\
                              module plain() -> f64 { 1.0 }\n\
                              impl Waveform for no_waveform { }\n\
                              impl Waveform for ramp { }\n";

#[test]
fn a_type_parameter_default_types_a_template_param_default() {
    // SM-20 (§8.4.3): `waveform: W = no_waveform {}` is typed by the default of `W`, and a placement that binds
    // `ramp { slope: 2.0 }` infers `W = ramp`
    let source = "module VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p: Electrical, n: Electrical) { waveform: W = no_waveform {}; }\n";
    let bare = format!("{WAVEFORM_ITEMS}{source}module Top() {{ signal a: Electrical; let v = VoltageSource(a, gnd); }}\n");
    assert_eq!(GenericModuleCheck::pairs(&bare), vec![], "a placement that leaves W out takes its default");
    let bound = format!("{WAVEFORM_ITEMS}{source}module Top() {{ signal a: Electrical; let v = VoltageSource(a, gnd) {{ waveform: ramp {{ slope: 2.0 }} }}; }}\n");
    assert_eq!(GenericModuleCheck::pairs(&bound), vec![], "a bound waveform infers W");
}

#[test]
fn a_default_that_breaks_its_bound_is_e0187() {
    // SM-20: a default of `W` that does not satisfy `W: Waveform` is `E0187`
    let source = "module VoltageSource<W: Waveform + Fn() -> f64 = plain>(p: Electrical, n: Electrical) { waveform: W = plain {}; }\n";
    let found = GenericModuleCheck::pairs(&format!("{WAVEFORM_ITEMS}{source}module Top() {{ signal a: Electrical; let v = VoltageSource(a, gnd); }}\n"));
    assert!(found.iter().any(|(code, message)| code == "E0187" && message.contains("plain")), "{found:?}");
    // the default is held to its bound where it is written, with no placement
    let written = GenericModuleCheck::pairs(&format!("{WAVEFORM_ITEMS}{source}"));
    assert!(written.iter().any(|(code, message)| code == "E0187" && message.contains("`plain`") && message.contains("Waveform")), "{written:?}");
}

/// The sources of the definition-time check of a probe or a carrier method on a nature parameter (the bounds of a nature parameter).
struct BoundedNatures;

impl BoundedNatures {
    /// A module over `N` with the bounds `bounds` and its body `body`, placed by nothing.
    fn module(bounds: &str, body: &str) -> String {
        format!("module Probe<N: {bounds}>(a: N) {{ }}\nanalog<N> for Probe<N> {{ {body} }}\n")
    }

    /// `module` and a `Top` that places it on `Electrical`, which has every capability the bodies below ask of it.
    fn placed(bounds: &str, body: &str) -> String {
        format!("{}module Top() {{ signal n: Electrical; let p = Probe(n); }}\n", Self::module(bounds, body))
    }
}

#[test]
fn name04_ac4_probe_carrier_method_checked_definition_bounds_n() {
    // NAME-04 AC 4 (C56): a probe or a carrier method on an `N` is judged once, in the definition, against the bounds of `N`:
    // what a bound gives is clean, and a use no bound gives is `E0187` where it is written, though `Top` places the module on
    // `Electrical`, which has the capability
    for (bounds, body) in [("Continuous", "let y = potential(a);"), ("Potential<Voltage>", "let y = v(a);"), ("Conservative", "let y = flow(a) + a.inflow();"), ("Flow<Current>", "let y = i(a);"), ("Conservative + Potential<Voltage>", "let y = v(a) + a.inflow();")] {
        let src = BoundedNatures::placed(bounds, body);
        assert_eq!(GenericModuleCheck::codes(&src), Vec::<String>::new(), "{bounds}: {body}");
    }
    for (bounds, body) in [("Nature", "let y = potential(a);"), ("Continuous", "let y = flow(a);"), ("Continuous", "let y = v(a);"), ("Potential<Voltage>", "let y = i(a);"), ("Potential<Temperature>", "let y = v(a);"), ("Continuous", "let y = a.inflow();"), ("Nature", "let y = a.inflow();")] {
        let src = BoundedNatures::module(bounds, body);
        let codes = GenericModuleCheck::codes(&src);
        assert_eq!(codes, ["E0187"], "{bounds}: {body}: {:?}", GenericModuleCheck::pairs(&src));
        // checked from `Top`, which places the module on `Electrical`, the definition is judged all the same, never the instance: its
        // refusal is there, once (a placement on a nature that misses the module's own bound is a second `E0187`, at the placement)
        let reached = GenericSources::reached_found(&BoundedNatures::placed(bounds, body), "Top");
        // a placement that fails its own bound (`Electrical` for `Potential<Temperature>`) never reaches the body: the model check above does
        if bounds == "Potential<Temperature>" {
            assert_eq!(GenericSources::codes_of(&reached), ["E0187"], "{bounds}: {body}: the placement");
            continue;
        }
        let at_the_definition = reached.iter().filter(|found| found.diagnostic.message.contains("reads a node whose nature") || found.diagnostic.message.contains("inflow()")).count();
        assert_eq!(at_the_definition, 1, "{bounds}: {body}: from Top: {:?}", reached.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    }
}

#[test]
fn name15_ac3_generic_module_n_continuous_checked_once_definition() {
    // NAME-15 AC 3 (C410): a module over `N: Continuous` that calls `potential` is checked once, in its definition, and is placed
    // on every continuous nature; `flow` asks `N: Conservative`, so a `VSignal` placed at a `Conservative` parameter is `E0187`
    let continuous = "module Probe<N: Continuous>(a: N) { }\nanalog<N> for Probe<N> { let y = potential(a); }\n";
    let placed = format!("{continuous}module Top() {{ signal e: Electrical; signal t: Thermal; signal s: VSignal; let p = Probe(e); let q = Probe(t); let r = Probe(s); }}");
    assert_eq!(GenericSources::codes_of(&GenericSources::reached_found(&placed, "Top")), Vec::<String>::new());
    let conservative = "module Drain<N: Conservative>(a: N) { }\nanalog<N> for Drain<N> { let y = flow(a); }\n";
    let wrong = format!("{conservative}module Top() {{ signal e: Electrical; signal s: VSignal; let p = Drain(e); let q = Drain(s); }}");
    let found = GenericSources::reached_found(&wrong, "Top");
    assert_eq!(GenericSources::codes_of(&found), ["E0187"], "{:?}", found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
    assert!(found[0].diagnostic.message.contains("Conservative"), "{:?}", found[0].diagnostic.message);
}

#[test]
fn the_param_block_types_a_module_through_its_name_its_template_and_its_alias() {
    // §8.4.3, §1.4.4: `Cell { seed: 3u16 }` names no argument, so the block gives it, as a template, applied, as a placement, and
    // written in an alias
    let items = "module Cell<T: Repr>(a: Electrical) { seed: T; }\nalias Seeded = Cell { seed: 3u16 };\n";
    for body in ["let t = Cell { seed: 3u16 }; let c = t(n);", "let c = Cell(n) { seed: 3u16 };", "let c = Cell { seed: 3u16 }(n);", "let c = Seeded(n);", "let t = Seeded { }; let c = t(n);"] {
        assert_eq!(GenericModuleCheck::pairs(&format!("{items}module Top() {{ signal n: Electrical; {body} }}\n")), vec![], "{body}");
    }
}
