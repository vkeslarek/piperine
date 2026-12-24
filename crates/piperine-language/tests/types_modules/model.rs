//! The whole-model check of `piperine_language::types` (S3): `Types::check_model` types every
//! module, function, behavior block, `const` and `impl` function of every crate, `std` included,
//! reached from a top or not, and each error has the code it has when reached. `Types::check`
//! keeps the reach of one top (`types_subset.rs::unreached_items_are_not_reported`).



use piperine_language::pom::{CrateGraph, Design, DesignDiagnostic};
use piperine_language::types::Types;
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::checked::CheckedSource;

/// The natures every source below places in the open.
const HEAD: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n";

/// One unreached item of each kind, each with one error of its own.
const ONE_ERROR_PER_KIND: &str = "fn broken(x: f64) -> bool { x + 1.0 }\n\
module Wrong() { limit: f64 = true; }\n\
module Behaving(a: E) { }\n\
analog for Behaving { let flag: bool = 1.0; }\n\
const LIMIT: bool = 1.0;\n\
struct Holder { a: f64 }\n\
impl Holder { fn make() -> bool { 1.0 } }\n";

/// What a model-check test reads from a source: the diagnostics of the check and the text they point at.
struct ModelCheck;

impl ModelCheck {
    /// The diagnostics of the model check of `src` after `HEAD`, with `src`.
    fn errors(src: &str) -> (String, Vec<DesignDiagnostic>) {
        let src = format!("{HEAD}{src}");
        let design = PomSource::with_core(&src);
        assert!(design.diagnostics().is_empty(), "the source must parse and resolve: {:?}\n{src}", PomSource::codes(&design));
        let found = Types::check_model(&design).expect_err("expected diagnostics");
        (src, found)
    }

    /// The text each diagnostic points at, in source order.
    fn snippets<'a>(src: &'a str, found: &[DesignDiagnostic]) -> Vec<&'a str> {
        found.iter().map(|d| &src[d.diagnostic.span().range()]).collect()
    }
}

#[test]
fn every_item_kind_of_every_crate_is_checked_unreached() {
    // the root crate holds one error per item kind; a dependency crate holds one more
    let mut graph = CrateGraph::new();
    let root = graph.add_crate("app", "app/lib.msl").unwrap();
    let dependency = graph.add_crate("util", "util/lib.msl").unwrap();
    graph.add_dependency(root, "util", dependency).unwrap();
    let app = format!("{HEAD}{ONE_ERROR_PER_KIND}");
    let util = "pub fn from_a_dependency(x: f64) -> bool { x }\n";
    let design = PomSource::core_library(Design::builder(), "").source("app/lib.msl", app.as_str()).source("util/lib.msl", util).crates(graph).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let found = Types::check_model(&design).expect_err("expected diagnostics");
    assert_eq!(found.len(), 6, "five in the root crate, one in the dependency: {found:?}");
    let in_root: Vec<&DesignDiagnostic> = found.iter().filter(|d| d.file == found[0].file).collect();
    assert_eq!(in_root.len(), 5, "{found:?}");
    let named: Vec<&str> = in_root.iter().map(|d| &app[d.diagnostic.span().range()]).collect();
    for item in ["x + 1.0", "true", "1.0"] {
        assert!(named.contains(&item), "`{item}` is not pointed at: {named:?}");
    }
    assert!(found.iter().any(|d| d.file != found[0].file), "the dependency crate is checked: {found:?}");
}

#[test]
fn vis03_ac1_crate_checked_check_declaration_used_not_report() {
    // VIS-03 AC 1: checking a crate checks every declaration of it, a type among them, nothing placing or naming it: the field
    // of a struct, the field of a variant, and the constant of a trait say `_` where an item writes its types (`E0181`, §1.2.12),
    // and each is reported with the code it has when the item is used
    for item in ["struct Unused { a: _ }", "enum Unused { First(_), Second }", "trait Unused { const K: _; }", "struct Unused { a: [_; 2] }\nimpl Unused { fn m(self) -> f64 { 1.0 } }"] {
        let (src, found) = ModelCheck::errors(&format!("{item}\nmodule Top() {{ }}"));
        assert_eq!(CheckedSource::codes(&found), ["E0181"], "`{item}` is unused and has an error: {src}");
    }
}

#[test]
fn the_model_check_holds_an_unused_bundle_and_every_misplaced_attribute() {
    // VIS-03: an unused bundle is typed field by field as a module that names it types it (`E0181`), once, whether it is used or not; an
    // attribute A.1 does not allow is `E0904` in a library no top reaches, on a function and on the arm of a `match`
    let (_, unused) = ModelCheck::errors("struct B { in a: Bit, b: [_; 2] }\nmodule Top() { }");
    assert_eq!(CheckedSource::codes(&unused), ["E0181"]);
    let (_, used) = ModelCheck::errors("struct B { in a: Bit, b: [_; 2] }\nmodule Top(p: B) { }");
    assert_eq!(CheckedSource::codes(&used), ["E0181"], "the same diagnostic once the bundle is used, not two");
    for (item, message) in [("#[bogus]\nfn g() -> f64 { 1.0 }", "is not one A.1 lists"), ("fn g(a: i32) -> f64 { match a { #[inline] 0 => 1.0, _ => 2.0 } }", "is not one A.1 lists")] {
        let (_, found) = ModelCheck::errors(&format!("{item}\nmodule Top() {{ }}"));
        assert_eq!(CheckedSource::codes(&found), ["E0904"], "{item}");
        assert!(found[0].diagnostic.message.contains(message), "{}", found[0].diagnostic.message);
    }
}

#[test]
fn an_unreached_function_with_an_error_fails_the_model_check() {
    // GN-08 AC 3: `broken` is called by nothing, and the model check names it
    let (src, found) = ModelCheck::errors("fn broken(x: f64) -> bool { x + 1.0 }\nmodule Top() { }");
    assert_eq!(ModelCheck::snippets(&src, &found), ["x + 1.0"]);
    assert_eq!(CheckedSource::codes(&found), ["E0180"]);
}

#[test]
fn an_unplaced_module_calling_ddt_from_a_function_is_e0350() {
    // GN-08 AC 4: nothing places `Lonely`, and its function places the core module `noise` (the name is kept, older ledgers cite it)
    let (src, found) = ModelCheck::errors("fn hiss(x: f64) -> f64 { noise(x, None) }\nmodule Lonely(a: E) { }\nanalog for Lonely { let y = hiss(v(a)); }");
    assert_eq!(CheckedSource::codes(&found), ["E0350"]);
    assert_eq!(ModelCheck::snippets(&src, &found), ["noise(x, None)"]);
}

#[test]
fn an_unreached_item_has_the_code_it_has_when_reached() {
    // the same function, once unreached under the model check and once reached from `Top`
    let function = "fn broken(x: f64) -> bool { x + 1.0 }\n";
    let (src, unreached) = ModelCheck::errors(&format!("{function}module Top() {{ }}"));
    let reached_src = format!("{HEAD}{function}module Top() {{ }}\nanalog for Top {{ let b = broken(1.0); }}");
    let design = PomSource::with_core(&reached_src);
    let reached = Types::check(&design, "Top").expect_err("reached, it fails");
    assert_eq!(CheckedSource::codes(&unreached), CheckedSource::codes(&reached));
    assert_eq!(ModelCheck::snippets(&src, &unreached), ModelCheck::snippets(&reached_src, &reached));
}

#[test]
fn the_standard_library_is_checked_whole_with_no_instantiation() {
    // GN-27 AC 3: every item of `std` (the embedded library, nothing placed) type-checks with no error
    let design = Design::builder().source("top.msl", format!("{HEAD}module Top() {{ }}")).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let found = Types::check_model(&design).err().unwrap_or_default();
    assert!(found.is_empty(), "{:?}", CheckedSource::codes(&found));
    // and an error in a `std` item that nothing reaches is reported like the same error in the project (D2 retired)
    let std_error = "pub fn broken(x: f64) -> bool { x + 1.0 }\n";
    let design = PomSource::core_library(Design::builder(), std_error).source("top.msl", format!("{HEAD}module Top() {{ }}")).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let in_std = Types::check_model(&design).expect_err("an unreached `std` error is now found");
    let (_, in_project) = ModelCheck::errors(&format!("{std_error}module Top() {{ }}"));
    assert_eq!(CheckedSource::codes(&in_std), CheckedSource::codes(&in_project));
}

#[test]
fn an_unreached_generic_module_with_an_error_fails_the_model_check() {
    // GN-13 AC 1, S3: a generic module nothing places is typed once at its definition, so an error in its body is
    // reported where it is written, with the code it has when reached, never as `P0001`
    let broken = "module Hold<T: Repr + Default>(in d: Bit<T>) { }\nanalog<T> for Hold<T> { let flag: bool = 1.0; }\nmodule Top() { }\n";
    let found = GenericSources::standard_found(broken);
    assert_eq!(GenericSources::codes_of(&found), ["E0180"], "{found:?}");
    let clean = "module Hold<T: Repr + Default>(in d: Bit<T>) { }\nmodule Top() { }\n";
    assert!(GenericSources::standard_found(clean).is_empty(), "a clean generic module passes the model check");
}

#[test]
fn a_carrier_of_a_primitive_with_no_initial_value_is_e0187_generic_or_not() {
    // §3.3.4, H.8 rule 4: `UInt<N>` does not implement `Default`, and a reaction's commit is no initial value, so an
    // `out q: Bit<u8>` with none is `E0187` naming `q` and `Default` in a generic module and in a plain one alike
    let reaction = "digital<T> for In<T> { on clk.rise() { q <- t.prev() + 1; } }\n";
    let plain_reaction = "digital for In { on clk.rise() { q <- t.prev() + 1; } }\n";
    let generic = |initial: &str| format!("module In<T: Nature + Discrete<u8>>(in t: T, in clk: Bit, out q: Bit<u8>{initial}) {{}}\n{reaction}");
    let plain = |initial: &str| format!("module In(in t: Bit<u8>, in clk: Bit, out q: Bit<u8>{initial}) {{}}\n{plain_reaction}");
    for source in [generic(""), plain("")] {
        let messages = GenericSources::e0187_messages(&source);
        assert_eq!(messages.len(), 1, "{source}: {messages:?}");
        assert!(messages[0].contains('q') && messages[0].contains("Default"), "{messages:?}");
    }
    for source in [generic(" = 0"), plain(" = 0")] {
        assert_eq!(GenericSources::standard_codes(&source), Vec::<String>::new(), "{source}");
    }
    let messages = GenericSources::e0187_messages("fn f() -> u8 { u8::default() }\n");
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("u8"), "{messages:?}");
}

#[test]
fn an_unreached_generic_function_is_checked_once_in_its_own_context() {
    // VIS-03, T168: a generic function nothing calls is checked at its definition, its type parameters opaque types, so each error
    // of its body is reported once; called as well, the body is not reported a second time
    let function = "fn tg<T>() { let y = T; let z: f64 = true; }\n";
    let expected = [
        ("E0180".to_string(), "mismatched types: expected a value, found the type parameter `T`, which names a type".to_string()),
        ("E0180".to_string(), "mismatched types: expected `f64`, found `bool`".to_string()),
    ];
    let (_, unreached) = ModelCheck::errors(&format!("{function}module Top() {{ }}"));
    assert_eq!(CheckedSource::messages(&unreached), expected);
    let (_, reached) = ModelCheck::errors(&format!("{function}module Top() {{ }}\nanalog for Top {{ tg::<f64>(); }}"));
    assert_eq!(CheckedSource::messages(&reached), expected);
}
