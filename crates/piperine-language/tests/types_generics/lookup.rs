//! Scope: method lookup, stated once (part I §3.7.8): the ranks of `x.f(..)`, inherent `impl`s first and then
//! the traits implemented by an `impl` the calling crate sees, in scope or not, on every receiver type.

use piperine_language::pom::{CrateGraph, Design, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::pom::PomSource;

/// Designs of several crates over the standard library of [`PomSource::with_core`], and the types of their bindings.
struct CrateSources;

impl CrateSources {
    /// The design of the crates `files` (each a crate name and its root file's text), the first the root, with the
    /// dependency edges `edges` (depending crate, dependency).
    fn design(files: &[(&str, &str)], edges: &[(&str, &str)]) -> Design {
        let mut graph = CrateGraph::new();
        let ids: Vec<_> = files.iter().map(|(name, _)| graph.add_crate(name, format!("{name}/lib.msl")).expect("a valid crate name")).collect();
        let id_of = |wanted: &str| ids[files.iter().position(|(name, _)| *name == wanted).expect("a crate of the graph")];
        for (from, to) in edges {
            graph.add_dependency(id_of(from), to, id_of(to)).expect("an acyclic edge");
        }
        let builder = files.iter().fold(PomSource::core_library(Design::builder(), ""), |builder, (name, text)| builder.source(&format!("{name}/lib.msl"), *text));
        builder.crates(graph).build()
    }

    /// The types of the bindings `names` of the root crate's `Top`, as `name = type`, or the codes of the check.
    fn types(design: &Design, names: &[&str]) -> Result<Vec<String>, Vec<String>> {
        assert!(design.diagnostics().is_empty(), "the crates must parse and resolve: {:?}", PomSource::codes(design));
        match Types::check(design, "Top") {
            Ok(types) => Ok(names.iter().map(|name| format!("{name} = {}", types.local(GenericSources::binding(design, name)).map_or_else(|| "?".to_string(), |ty| ty.name(design)))).collect()),
            Err(found) => Err(GenericSources::codes_of(&found)),
        }
    }
}

/// The library crate both tests share: a type, a trait implemented for it and for `f64`, neither brought into scope by
/// the crate that calls them.
const UTILITY: &str = "pub struct Cell { pub a: f64 }\n\
                       pub fn cell() -> Cell { Cell { a: 2.0 } }\n\
                       pub trait Scaled { fn scaled(self) -> f64; }\n\
                       impl Scaled for Cell { fn scaled(self) -> f64 { self.a * 3.0 } }\n\
                       impl Scaled for f64 { fn scaled(self) -> f64 { self * 3.0 } }\n";

#[test]
fn name06_ac1_x_f_called_x_t_take_first() {
    // rank 1 decides when it has a candidate: the inherent `f` of `S` (a `u8`) over the trait's (an `f64`), and `std`'s
    // inherent `abs` of `f64` over a model trait's `abs` (a `bool`), which the path form still reaches
    let items = "struct S { a: f64 }\n\
                 impl S { fn f(self) -> u8 { 1 } }\n\
                 trait Tr { fn f(self) -> f64; fn g(self) -> bool; }\n\
                 impl Tr for S { fn f(self) -> f64 { self.a } fn g(self) -> bool { true } }\n\
                 trait Magnitude { fn abs(self) -> bool; }\n\
                 impl Magnitude for f64 { fn abs(self) -> bool { self > 0.0 } }\n";
    let body = "let s = S { a: 2.0 }; let x: f64 = -1.0; let a = s.f(); let b = s.g(); let c = Tr::f(s); let d = x.abs(); let e = Magnitude::abs(x);";
    let found = GenericSources::analog_types(items, body, &["a", "b", "c", "d", "e"]).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(found, ["a = u8", "b = bool", "c = f64", "d = f64", "e = bool"]);

    // rank 2 holds a trait the calling crate sees whether or not it is in scope: `app` never writes `use utility::Scaled`
    let app = "use utility::cell;\nmodule Top() { }\nanalog for Top { let c = cell(); let x: f64 = 1.5; let a = c.scaled(); let b = x.scaled(); }\n";
    let design = CrateSources::design(&[("app", app), ("utility", UTILITY)], &[("app", "utility")]);
    assert_eq!(CrateSources::types(&design, &["a", "b"]), Ok(vec!["a = f64".to_string(), "b = f64".to_string()]));

    // a name no rank has is `E0161` on every receiver type, a tuple and a `str` included (no type's methods are a
    // set apart, with a `P0001` for the others)
    for body in ["let t = (1.0, 2.0); let a = t.scaled();", "let s = \"x\"; let a = s.scaled();", "let x: f64 = 1.0; let a = x.scaled();"] {
        let found = GenericSources::analog_types("", body, &["a"]).expect_err("no rank has `scaled`");
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{body}: {found:?}");
    }
}

#[test]
fn name06_ac7_trait_impl_exists_crate_calling_crate_does() {
    // `faraway` implements its own trait for `utility::Cell`; `app` depends on `utility` and not on `faraway`, so that
    // `impl` is no candidate of `c.far()` there, and the call is `E0161`; once `app` depends on `faraway` it resolves
    let faraway = "use utility::Cell;\npub trait Far { fn far(self) -> f64; }\nimpl Far for Cell { fn far(self) -> f64 { self.a } }\n";
    let app = "use utility::cell;\nmodule Top() { }\nanalog for Top { let c = cell(); let a = c.far(); }\n";
    let unseen = CrateSources::design(&[("app", app), ("utility", UTILITY), ("faraway", faraway)], &[("app", "utility"), ("faraway", "utility")]);
    let far = unseen.crate_named("faraway").expect("the crate is part of the design");
    assert!(far.declarations().iter().any(|item| item.name() == Some("Far")), "the trait of `faraway` is in the design");
    assert_eq!(CrateSources::types(&unseen, &["a"]), Err(vec!["E0161".to_string()]));
    let seen = CrateSources::design(&[("app", app), ("utility", UTILITY), ("faraway", faraway)], &[("app", "utility"), ("app", "faraway"), ("faraway", "utility")]);
    assert_eq!(CrateSources::types(&seen, &["a"]), Ok(vec!["a = f64".to_string()]));

    // through a crate in between: what `app` reaches through `middle` it sees
    let middle = "pub fn twice(x: f64) -> f64 { 2.0 * x }\n";
    let through = CrateSources::design(&[("app", app), ("utility", UTILITY), ("middle", middle), ("faraway", faraway)], &[("app", "utility"), ("app", "middle"), ("middle", "faraway"), ("faraway", "utility")]);
    assert_eq!(CrateSources::types(&through, &["a"]), Ok(vec!["a = f64".to_string()]));
}
