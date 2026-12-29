//! Scope: method lookup, stated once (part I §3.7.8): the ranks of `x.f(..)`, inherent `impl`s first and then
//! the traits implemented by an `impl` the calling crate sees, in scope or not, on every receiver type.

use piperine_language::pom::{CrateGraph, Design, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::checked::CheckedSource;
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

    // through a crate in between: a crate reached only through another is no dependency (§3.6.6), so `app`, which names
    // `utility` and `middle` and not `faraway`, has no `Far` impl of `faraway` among its candidates and the call is `E0161`
    let middle = "pub fn twice(x: f64) -> f64 { 2.0 * x }\n";
    let through = CrateSources::design(&[("app", app), ("utility", UTILITY), ("middle", middle), ("faraway", faraway)], &[("app", "utility"), ("app", "middle"), ("middle", "faraway"), ("faraway", "utility")]);
    assert_eq!(CrateSources::types(&through, &["a"]), Err(vec!["E0161".to_string()]));
}

#[test]
fn name06_ac2_x_reference_reads_value_type_v_event() {
    let clean = |src: &str| assert_eq!(CheckedSource::standard_findings(src), [], "{src}");
    // a reference's own ranks come first: `Tr` is implemented for the nature `Bit` (a `bool` result) and for the `bool` it
    // reads (a `u8` result), and the call is the nature's, so it commits to a `Bit`
    let both = "trait Tr { fn f(self) -> bool; }\ntrait Wide { fn f(self) -> u8; }\nimpl Tr for Bit { fn f(self) -> bool { true } }\nimpl Wide for bool { fn f(self) -> u8 { 0 } }\n";
    clean(&format!("{both}module Top() {{ signal c: Bit = false; signal d: Bit = false; }}\ndigital for Top {{ on c.rise() {{ d <- c.f(); }} }}\n"));
    // with no candidate in the nature's ranks, the ranks of the value it reads decide
    let value_only = "trait Wide { fn wide(self) -> f64; }\nimpl Wide for f64 { fn wide(self) -> f64 { self * 2.0 } }\n";
    clean(&format!("{value_only}module Top() {{ signal s: Bit<f64> = 1.0; signal d: Bit<f64> = 1.0; }}\ndigital for Top {{ on s.changed() {{ d <- s.wide(); }} }}\n"));
    // an `Event` reads as a `bool` in a reaction body: the ranks of `bool` answer a call on it
    let flag = "trait Flag { fn flag(self) -> bool; }\nimpl Flag for bool { fn flag(self) -> bool { true } }\n";
    clean(&format!("{flag}module Top() {{ signal c: Bit = false; signal d: Bit = false; }}\ndigital for Top {{ on c.rise() {{ d <- c.changed().flag(); }} }}\n"));
    // an `Event` is a value type and an impl target: its own ranks come before those of the `bool` it reads as (C64). With
    // only `impl Tr for Event` the call resolves; with both, `Event`'s wins (its `u8`, which `bool`'s would not give)
    let on_event = "trait Tr { fn g(self) -> u8; }\nimpl Tr for Event { fn g(self) -> u8 { 1 } }\n";
    let reaction = "module Top() { signal c: Bit = false; signal d: Bit<u8> = 0; }\ndigital for Top { on c.changed() { d <- c.rise().g(); } }\n";
    clean(&format!("{on_event}{reaction}"));
    clean(&format!("{on_event}trait Low {{ fn g(self) -> bool; }}\nimpl Low for bool {{ fn g(self) -> bool {{ true }} }}\n{reaction}"));
    let only_bool = "trait Low { fn g(self) -> bool; }\nimpl Low for bool { fn g(self) -> bool { true } }\n";
    let found = CheckedSource::standard_findings(&format!("{only_bool}{reaction}"));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0432"], "with only `bool`'s, the call is `bool`'s, whose `bool` a commit onto a `Bit<u8>` does not take: {found:?}");
}

#[test]
fn edge9_tr_f_x_written_x_carrier_tr() {
    // `Tr::f(x)` with `x` a carrier and `Tr` implemented for its nature and for its value: the nature's impl
    // (a `bool`, which a `Bit<f64>` commit accepts nowhere) is chosen
    let both = "trait Tr<R> { fn f(self) -> R; }\nimpl Tr<bool> for Bit<f64> { fn f(self) -> bool { true } }\nimpl Tr<f64> for f64 { fn f(self) -> f64 { self } }\n";
    let picked = format!("{both}module Top() {{ signal s: Bit<f64> = 1.0; signal d: Bit = false; }}\ndigital for Top {{ on s.changed() {{ d <- Tr::f(s); }} }}\n");
    assert_eq!(CheckedSource::standard_findings(&picked), [], "{picked}");
    let value = format!("{both}module Top() {{ signal s: Bit<f64> = 1.0; signal d: Bit<f64> = 1.0; }}\ndigital for Top {{ on s.changed() {{ d <- Tr::f(s); }} }}\n");
    assert!(!CheckedSource::standard_findings(&value).is_empty(), "the nature's `bool` is no `f64`: {value}");
}

#[test]
fn name06_ac3_one_rank_holds_two_candidates_report_e0164() {
    // two traits implemented for one type both give `f`: the one rank holds two candidates, `E0164` naming both, and the
    // call written by path selects one
    let items = "struct S { a: f64 }\n\
                 trait First { fn f(self) -> u8; }\n\
                 trait Second { fn f(self) -> f64; }\n\
                 impl First for S { fn f(self) -> u8 { 1 } }\n\
                 impl Second for S { fn f(self) -> f64 { self.a } }\n";
    let found = GenericSources::analog_types(items, "let s = S { a: 2.0 }; let a = s.f();", &["a"]).expect_err("two candidates of one rank");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0164"], "{found:?}");
    assert!(found[0].1.contains("First::f") && found[0].1.contains("Second::f"), "the message names both candidates: {found:?}");
    let by_path = GenericSources::analog_types(items, "let s = S { a: 2.0 }; let a = First::f(s); let b = Second::f(s);", &["a", "b"]);
    assert_eq!(by_path, Ok(vec!["a = u8".to_string(), "b = f64".to_string()]));
    // an inherent `f` is rank 1 and decides, so the same two traits are no ambiguity beside it
    let inherent = format!("{items}impl S {{ fn f(self) -> bool {{ true }} }}\n");
    assert_eq!(GenericSources::analog_types(&inherent, "let s = S { a: 2.0 }; let a = s.f();", &["a"]), Ok(vec!["a = bool".to_string()]));
}

#[test]
fn edge14_library_implements_trait_function_changed_bit_u8() {
    // a library implements a trait with a function `changed` for `Bit<u8>`: in a crate that depends on it, `x.changed()` has
    // the carrier's `Changes::changed` and the library's in one rank (`E0164`); `Changes::changed(x)` selects the carrier's
    let library = "pub trait Edge { fn changed(self) -> bool; }\nimpl Edge for Bit<u8> { fn changed(self) -> bool { true } }\n";
    let app = "module Top() { signal c: Bit<u8> = 0; signal e: Bit = false; signal d: Bit = false; }\ndigital for Top { on e.changed() { d <- c.changed(); } }\n";
    let ambiguous = CrateSources::design(&[("app", app), ("library", library)], &[("app", "library")]);
    let found = CrateSources::types(&ambiguous, &[]).expect_err("two candidates of one rank");
    assert_eq!(found, ["E0164"]);
    let path = app.replace("c.changed()", "Changes::changed(c)");
    let selected = CrateSources::design(&[("app", &path), ("library", library)], &[("app", "library")]);
    assert_eq!(CrateSources::types(&selected, &[]), Ok(vec![]), "the path form selects one");
    let apart = CrateSources::design(&[("app", app), ("library", library)], &[]);
    assert_eq!(CrateSources::types(&apart, &[]), Ok(vec![]), "a crate the app does not depend on gives no candidate");
}

#[test]
fn name06_ac4_two_inherent_impl_s_whose_headers_overlap() {
    // two inherent `impl`s whose headers overlap that declare one function name are `E0162` at the second (§3.7.6)
    let own = "nature Pulse<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Pulse<T> {}\n";
    let codes = |items: &str| GenericSources::standard_codes(&format!("{own}{items}"));
    let wrapper = "struct W<T> { a: T }\n";
    assert_eq!(codes(&format!("{wrapper}impl<T> W<T> {{ fn f(self) -> f64 {{ 1.0 }} }}\nimpl W<u8> {{ fn f(self) -> f64 {{ 2.0 }} }}\n")), ["E0162"]);
    assert_eq!(codes("struct S { a: f64 }\nimpl S { fn f(self) -> f64 { 1.0 } }\nimpl S { fn f(self) -> f64 { 2.0 } }\n"), ["E0162"]);
    // headers that overlap with no function name in common, and headers that do not overlap, are legal
    assert_eq!(codes(&format!("{wrapper}impl<T> W<T> {{ fn f(self) -> f64 {{ 1.0 }} }}\nimpl W<u8> {{ fn g(self) -> f64 {{ 2.0 }} }}\n")), Vec::<String>::new());
    assert_eq!(codes(&format!("{wrapper}impl W<u8> {{ fn f(self) -> f64 {{ 1.0 }} }}\nimpl W<u16> {{ fn f(self) -> f64 {{ 2.0 }} }}\n")), Vec::<String>::new());
    // one nature, two carried types: `std` writes `rise` for `Bit` and for `Bit<Logic>`
    assert_eq!(codes("impl Pulse { fn pulse(self) -> bool { true } }\nimpl Pulse<Logic> { fn pulse(self) -> bool { true } }\n"), Vec::<String>::new());
    assert_eq!(codes("impl Pulse { fn pulse(self) -> bool { true } }\nimpl Pulse { fn pulse(self) -> bool { false } }\n"), ["E0162"]);
    // an argument that is an array or a tuple is no `impl` for every carrier: only the same shape overlaps
    assert_eq!(codes("impl Pulse<u8> { fn pulse(self) -> bool { true } }\nimpl Pulse<[bool; 2]> { fn pulse(self) -> bool { true } }\n"), Vec::<String>::new());
    assert_eq!(codes("impl Pulse<[bool; 2]> { fn pulse(self) -> bool { true } }\nimpl Pulse<(u8, bool)> { fn pulse(self) -> bool { true } }\n"), Vec::<String>::new());
    assert_eq!(codes("impl Pulse<[bool; 2]> { fn pulse(self) -> bool { true } }\nimpl Pulse<[bool; 2]> { fn pulse(self) -> bool { false } }\n"), ["E0162"]);
    // the value type is compared whole: the length of an array, the parts of a tuple and the argument of an `Option` tell two `impl`s apart
    let pulse = |first: &str, second: &str| codes(&format!("impl Pulse<{first}> {{ fn pulse(self) -> bool {{ true }} }}\nimpl Pulse<{second}> {{ fn pulse(self) -> bool {{ false }} }}\n"));
    for (first, second) in [("[bool; 2]", "[bool; 3]"), ("(u8, bool)", "(f64, f64)"), ("Option<u8>", "Option<u16>")] {
        assert_eq!(pulse(first, second), Vec::<String>::new(), "{first} and {second} share no carrier");
    }
    for same in ["[bool; 2]", "(u8, bool)", "Option<u8>"] {
        assert_eq!(pulse(same, same), ["E0162"], "{same} twice is one carrier type");
    }
    // an `impl` for `[bool; 2]` carriers is no `impl` for a carrier of `[u8; 4]`
    let found = GenericSources::standard_found(&format!("{own}impl Pulse<[bool; 2]> {{ fn pulse(self) -> bool {{ true }} }}\nmodule Top(in clk: Bit, in n: Pulse<[u8; 4]>) {{ }}\ndigital for Top {{ on clk.rise() {{ let b = n.pulse(); }} }}\n"));
    assert_eq!(GenericSources::codes_of(&found), ["E0161"], "the impl for [bool; 2] does not apply to Pulse<[u8; 4]>: {found:?}");
}

#[test]
fn a_name_the_project_defines_is_no_removed_name() {
    // `high` is a method the language took out, whose `E0161` carries the help of what replaced it; a project that declares a
    // function `high` in an `impl` has a name some receiver could have, so the help would mislead and is left out
    let call = "module Top() { }\nanalog for Top { let x: f64 = 1.0; let a = x.high(); }\n";
    let removed = GenericSources::standard_found(call);
    assert_eq!(GenericSources::codes_of(&removed), ["E0161"]);
    assert!(removed[0].diagnostic.help.as_deref().is_some_and(|help| help.contains("no value is unknown")), "the removed name says what replaced it: {removed:?}");
    let defined = GenericSources::standard_found(&format!("struct S {{ a: f64 }}\nimpl S {{ fn high(self) -> bool {{ true }} }}\n{call}"));
    assert_eq!(GenericSources::codes_of(&defined), ["E0161"]);
    assert_eq!(defined[0].diagnostic.help, None, "the project defines `high`, so the removed-name help would mislead: {defined:?}");
}

#[test]
fn name06_ac6_encode_decode_width_used_concrete_type_implements() {
    // `encode`, `decode` and `WIDTH` of a concrete type that implements `Repr` are the functions of `Repr`, found by the lookup of
    // §3.7.8 like any other: rank 1 first, so an inherent function of the same name hides the trait's, which stays reachable by path
    let types = |items: &str, body: &str, names: &[&str]| GenericSources::analog_types(items, body, names);
    let flag = "#[derive(PartialEq)] enum Flag { Off, On }\n\
                impl Repr for Flag { const WIDTH: u32 = 1; fn encode(self) -> [bool; 1] { [self == Flag::On] } fn decode(levels: [bool; 1]) -> Option<Flag> { if levels[0] { Some(Flag::On) } else { Some(Flag::Off) } } }\n";
    let used = "let f = Flag::On; let l = f.encode(); let w = Flag::WIDTH; let d = Flag::decode(l); let p = Repr::encode(f);";
    assert_eq!(types(flag, used, &["l", "w", "d", "p"]), Ok(vec!["l = [bool; 1]".to_string(), "w = u32".to_string(), "d = Option<Flag>".to_string(), "p = [bool; 1]".to_string()]));
    // an inherent `encode` is rank 1 and hides the `Repr` one; the path form reaches it
    let hidden = format!("{flag}impl Flag {{ fn encode(self) -> u8 {{ 7 }} }}\n");
    assert_eq!(types(&hidden, "let f = Flag::On; let l = f.encode(); let p = Repr::encode(f);", &["l", "p"]), Ok(vec!["l = u8".to_string(), "p = [bool; 1]".to_string()]));
    // a trait of the project that gives `encode` to a type with no `Repr` is a candidate for it
    let own = "struct Raw { a: f64 }\ntrait Pack { fn encode(self) -> u8; }\nimpl Pack for Raw { fn encode(self) -> u8 { 1 } }\n";
    assert_eq!(types(own, "let r = Raw { a: 1.0 }; let l = r.encode();", &["l"]), Ok(vec!["l = u8".to_string()]));
    // two traits in one rank are `E0164` here as anywhere: `Flag` implements `Repr` and a project trait of its own
    let twice = format!("{flag}trait Pack {{ fn encode(self) -> u8; }}\nimpl Pack for Flag {{ fn encode(self) -> u8 {{ 1 }} }}\n");
    let found = types(&twice, "let f = Flag::On; let l = f.encode();", &["l"]).expect_err("two traits give `encode`");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0164"], "{found:?}");
}

#[test]
fn two_bounds_that_give_one_method_name_are_e0164_in_either_order() {
    // a method on a type parameter has its bounds as rank 2 (§3.7.8): two traits that both give `f` are `E0164` whatever
    // the order of the bounds, and a supertrait reached twice is one candidate
    let items = "trait A { fn f(self) -> u8; }\ntrait B { fn f(self) -> f64; }\nstruct S { a: f64 }\n\
                 impl A for S { fn f(self) -> u8 { 1 } }\nimpl B for S { fn f(self) -> f64 { self.a } }\n";
    for (bounds, result) in [("A + B", "f64"), ("B + A", "u8")] {
        let source = format!("{items}fn g<T: {bounds}>(x: T) -> {result} {{ x.f() }}\n");
        assert_eq!(GenericSources::standard_codes(&source), ["E0164"], "{source}");
    }
    let diamond = "trait Base { fn f(self) -> u8; }\ntrait Left: Base {}\ntrait Right: Base {}\nfn g<T: Left + Right>(x: T) -> u8 { x.f() }\n";
    assert_eq!(GenericSources::standard_codes(diamond), Vec::<String>::new(), "{diamond}");
    let one = format!("{items}fn g<T: A>(x: T) -> u8 {{ x.f() }}\n");
    assert_eq!(GenericSources::standard_codes(&one), Vec::<String>::new(), "{one}");
}

#[test]
fn an_e0164_message_names_each_candidate_by_its_owner() {
    // two inherent functions and a trait's: the owners are the types and the trait, and three are "all", not "both"
    let source = "struct S { a: f64 }\nimpl S { fn f(self) -> u8 { 1 } }\nimpl S { fn f(self) -> u8 { 2 } }\n\
                  fn g(s: S) -> u8 { s.f() }\n";
    let found = GenericSources::standard_found(source);
    let ambiguous: Vec<&str> = found.iter().filter(|d| d.diagnostic.code == "E0164").map(|d| d.diagnostic.message.as_str()).collect();
    assert_eq!(ambiguous.len(), 1, "{found:?}");
    assert!(ambiguous[0].contains("`S::f` and `S::f`") && ambiguous[0].contains("all of one rank"), "{}", ambiguous[0]);
    let three = "trait A { fn f(self) -> u8; }\ntrait B { fn f(self) -> u8; }\ntrait C { fn f(self) -> u8; }\nstruct S { a: f64 }\n\
                 impl A for S { fn f(self) -> u8 { 1 } }\nimpl B for S { fn f(self) -> u8 { 1 } }\nimpl C for S { fn f(self) -> u8 { 1 } }\n\
                 fn g(s: S) -> u8 { s.f() }\n";
    let found = GenericSources::standard_found(three);
    let message = &found.iter().find(|d| d.diagnostic.code == "E0164").expect("E0164").diagnostic.message;
    assert!(message.contains("`A::f`, `B::f` and `C::f`") && !message.contains("both"), "{message}");
}

#[test]
fn overlapping_impls_are_found_by_check_as_by_check_model() {
    // `Types::check(design, "Top")` holds every impl outside `std` to §3.1 and §3.7 as `check_model` does
    let source = format!("{}struct S {{ a: f64 }}\nimpl S {{ fn f(self) -> u8 {{ 1 }} }}\nimpl S {{ fn f(self) -> u8 {{ 2 }} }}\n\
                          trait Tr {{ fn g(self) -> u8; }}\nimpl Tr for S {{ fn g(self) -> u8 {{ 1 }} }}\nimpl Tr for S {{ fn g(self) -> u8 {{ 2 }} }}\n\
                          module Top() {{ }}\n", GenericSources::HEAD);
    let design = piperine_language::pom::Design::builder().source("top.msl", source).build();
    let found = piperine_language::types::Types::check(&design, "Top").err().expect("overlaps are refused");
    let mut codes = GenericSources::codes_of(&found);
    codes.sort();
    assert_eq!(codes, ["E0162", "E0187"], "{found:?}");
}

#[test]
fn name06_ac6_encode_decode_width_on_builtin_and_derived_types() {
    // §2 rule 1 and rule 8: the built-in types and the types that derive `Repr` implement it, so `encode`, `decode` and `WIDTH`
    // are found by the lookup of §3.7.8, by method, by path and as the constant
    let types = |items: &str, body: &str, names: &[&str]| GenericSources::analog_types(items, body, names);
    let built_in = "let x: u8 = 5; let l = x.encode(); let w = u8::WIDTH; let p = Repr::encode(x); let b = true.encode(); let e: i16 = 3; let m = e.encode(); let f: f64 = 1.0; let g = f.encode();";
    assert_eq!(types("", built_in, &["l", "w", "p", "b", "m", "g"]), Ok(["l = [bool; 8]", "w = u32", "p = [bool; 8]", "b = [bool; 1]", "m = [bool; 16]", "g = [bool; 64]"].map(String::from).to_vec()));
    let derived = "#[derive(Repr)] struct Pair { a: u3, b: bool }\n#[derive(Repr, PartialEq)] enum Mode { A, B }\n";
    let used = "let s = Pair { a: 1, b: true }; let l = s.encode(); let w = Pair::WIDTH; let p = Repr::encode(s); let d = Pair::decode(l); let m = Mode::A; let n = m.encode();";
    assert_eq!(types(derived, used, &["l", "w", "p", "d", "n"]), Ok(["l = [bool; 4]", "w = u32", "p = [bool; 4]", "d = Option<Pair>", "n = [bool; 1]"].map(String::from).to_vec()));
    // a type that derives nothing has no `Repr`: the method is `E0161`, the path form `E0187`
    let bare = "struct Plain { a: u8 }\n";
    let found = types(bare, "let s = Plain { a: 1 }; let l = s.encode();", &["l"]).expect_err("no Repr");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{found:?}");
}

#[test]
fn a_carrier_trait_path_call_on_a_non_carrier_is_e0187() {
    // `Changes::prev(x)` and `Changes::changed(S { .. })` on a plain value: no impl of the trait, `E0187` (§3.7.8), never a refusal
    let items = "struct S { a: f64 }\n";
    for body in ["let x: f64 = 1.0; let a = Changes::prev(x);", "let a = Changes::changed(S { a: 1.0 });"] {
        let found = GenericSources::analog_types(items, body, &["a"]).expect_err("no impl");
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0187"], "{body}: {found:?}");
    }
}

#[test]
fn a_method_on_a_type_parameter_and_on_self_in_a_trait_body_is_found_by_the_one_candidate_collection() {
    // §3.7.8: a type parameter's candidates and those of `self` in a trait body are the traits of its bounds, supertraits
    // included, one per trait; two of them are `E0164` whichever way the receiver is written
    let traits = "trait Base { fn f(self) -> u8; }\ntrait Sub: Base { fn f(self) -> u8; fn h(self) -> u8 { self.f() } }\n";
    let in_body = GenericSources::standard_codes(traits);
    assert_eq!(in_body, ["E0164"], "self.f() in the body of Sub names both");
    let bounded = GenericSources::standard_codes(&format!("{traits}fn g<T: Sub>(x: T) -> u8 {{ x.f() }}\n"));
    assert_eq!(bounded, ["E0164", "E0164"], "x.f() on T: Sub names both, as self.f() does");
    let by_path = GenericSources::standard_codes("trait Base { fn f(self) -> u8; }\ntrait Sub: Base { fn f(self) -> u8; }\nfn g<T: Sub>(x: T) -> u8 { Base::f(x) }\n");
    assert_eq!(by_path, Vec::<String>::new(), "the path form selects one");
}

#[test]
fn a_derive_is_an_impl_and_a_primitive_owns_its_functions() {
    // §3.7.6, §22.7: a derive gives an impl, so a written one beside it is two impls of one trait for one type
    let derived = "#[derive(Repr)] struct S { a: bool }\n";
    assert_eq!(GenericSources::standard_codes(derived), Vec::<String>::new());
    let twice = GenericSources::standard_codes(&format!("{derived}impl Repr for S {{ const WIDTH: usize = 1; fn encode(self) -> [bool; 1] {{ [self.a] }} fn decode(levels: [bool; 1]) -> Option<S> {{ Some(S {{ a: levels[0] }}) }} }}\n"));
    assert_eq!(twice, ["E0187"], "a derive and a written impl of Repr for S");
    // §3.7.8, §1.1.9: `T::f` with a primitive owner, as `u8::MAX`; `Self` of a function with no `self` comes from the type
    for call in ["u8::decode(l)", "UInt::<8>::decode(l)"] {
        let found = GenericSources::standard_found(&format!("fn d(l: [bool; 8]) -> Option<u8> {{ {call} }}\n"));
        assert_eq!(GenericSources::codes_of(&found), Vec::<String>::new(), "{call}: {found:?}");
    }
    let encoded = GenericSources::standard_found("fn e(x: u8) -> [bool; 8] { u8::encode(x) }\n");
    assert_eq!(GenericSources::codes_of(&encoded), Vec::<String>::new(), "{encoded:?}");
    // `Repr::decode(l)` has no `self`: the first argument is never `Self` (the false `E0187` of `[bool; 8]` not implementing
    // `Repr`). Re-pinned by T173, which took the refusal by name away: written with no type, its `Self` is what the expected
    // `Option<u8>` gives its result `Option<Self>`, so it is the call above; with no type expected it is `E0181`
    let by_trait = GenericSources::standard_found("fn d(l: [bool; 8]) -> Option<u8> { Repr::decode(l) }\n");
    assert_eq!(GenericSources::codes_of(&by_trait), Vec::<String>::new(), "{by_trait:?}");
    let unknown = GenericSources::standard_found("fn d(l: [bool; 8]) -> bool { let x = Repr::decode(l); true }\n");
    assert_eq!(GenericSources::codes_of(&unknown), ["E0181"], "{unknown:?}");
}

#[test]
fn an_impl_parameter_the_receiver_leaves_open_is_given_by_the_arguments() {
    // §1.4.4, H.10, §3.8.5: `impl<const N: usize, const M: usize> Shl<UInt<M>> for UInt<N>` takes its `M` from the argument,
    // and the argument picks among the impls of one trait for one type (`Shl<UInt<M>>`, `Shl<Int<M>>`), as `a << k` does
    for amount in ["u3", "i3"] {
        let src = format!("fn f() -> u8 {{ let a: u8 = 3; let k: {amount} = 1; a.shl(k) }}\n");
        assert_eq!(GenericSources::standard_codes(&src), Vec::<String>::new(), "{src}");
    }
}

#[test]
fn a_bound_of_a_method_parameter_reads_the_impl_parameters_as_the_call_gives_them() {
    // §3.8.7: the `T` of `U: Conv<T>` in a method of `impl<T> W<T>` is the receiver's argument at a call, and inside the
    // `impl` it is one type, never any: only `impl Conv<u8> for u16` exists, so a `u16` meets `Conv<u8>` and no other
    let head = "trait Conv<T> { fn c(self) -> f64; }\nimpl Conv<u8> for u16 { fn c(self) -> f64 { 1.0 } }\nstruct W<T> { t: T }\n";
    let inside = format!("{head}impl<T> W<T> {{ fn f<U: Conv<T>>(self, u: U) -> f64 {{ 1.0 }} fn g(self) -> f64 {{ self.f(1u16) }} }}\n");
    assert_eq!(GenericSources::standard_codes(&inside), ["E0187"], "{inside}");
    let at = |receiver: &str| format!("{head}impl<T> W<T> {{ fn f<U: Conv<T>>(self, u: U) -> f64 {{ 1.0 }} }}\nfn g(w: W<{receiver}>) -> f64 {{ w.f(1u16) }}\n");
    assert_eq!(GenericSources::standard_codes(&at("u8")), Vec::<String>::new(), "`u16: Conv<u8>`");
    assert_eq!(GenericSources::standard_codes(&at("bool")), ["E0187"], "no `Conv<bool>` for `u16`");
}

#[test]
fn an_impl_for_a_carrier_of_a_generic_value_type_applies_to_its_arguments() {
    // §3.1.8, §3.7.8: `impl Sig<W<u8>>` is written for the carriers of a `W<u8>`, not those of a `W<u16>`
    let head = "#[derive(Repr)] struct W<T: Repr> { t: T }\nnature Sig<T: Repr = bool>;\nimpl<T: Repr> Discrete<T> for Sig<T> {}\nimpl Sig<W<u8>> { fn pulse(self) -> bool { true } }\n";
    let top = |held: &str| format!("{head}module Top() {{ signal n: Sig<W<{held}>> = W {{ t: 1{held} }}; signal d: Bit = false; }}\ndigital for Top {{ on n.changed() {{ d <- n.pulse(); }} }}\n");
    assert_eq!(CheckedSource::standard_findings(&top("u8")), []);
    let found = CheckedSource::standard_findings(&top("u16"));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{found:?}");
}

#[test]
fn two_traits_that_give_a_primitive_one_function_are_e0164_by_its_path() {
    // §3.7.8: `u8::mk()` is the lookup on `u8`, whose rank 2 holds `A::mk` and `B::mk`: `E0164`, as the method form gives
    let src = "trait A { fn mk() -> u8; }\ntrait B { fn mk() -> u8; }\nimpl A for u8 { fn mk() -> u8 { 1 } }\nimpl B for u8 { fn mk() -> u8 { 2 } }\nfn f() -> u8 { u8::mk() }\n";
    assert_eq!(GenericSources::standard_codes(src), ["E0164"]);
}

#[test]
fn a_bound_met_through_a_supertrait_compares_its_arguments() {
    // §3.7.3, §3.8.7: `Resolve<X, V = X>: Discrete<V>`, so `W: Resolve<u16>` meets `Discrete<u16>` and no other `Discrete`
    let head = "pub nature Uw;\nimpl Discrete<u16> for Uw {}\nimpl Resolve<u16> for Uw { fn resolve<const N: usize>(drives: [u16; N]) -> u16 { 0 } }\n\
                module In<T: Discrete<u8>>(in t: T, in clk: Bit, out q: Bit<u8> = 0) {}\n\
                digital<T> for In<T> { on clk.rise() { q <- t.prev() + 1; } }\n";
    let outer = |bound: &str| format!("{head}module Out<W: Nature + {bound}>(w: W, in clk: Bit, out q: Bit<u8>) {{ let i = In(w, clk, q); }}\n");
    let refused = GenericSources::standard_found(&outer("Resolve<u16>"));
    let codes: Vec<String> = refused.iter().map(|found| found.diagnostic.code.to_string()).collect();
    assert_eq!(codes, ["E0187"], "{refused:?}");
    let message = &refused[0].diagnostic.message;
    assert!(message.contains('W') && message.contains("Discrete"), "{message}");
    // the default `V = X` is read: `Resolve<u8>` is `Discrete<u8>`
    let met = outer("Resolve<u8>").replace("impl Resolve<u16> for Uw", "impl Resolve<u8> for Uw").replace("[u16; N]) -> u16", "[u8; N]) -> u8").replace("Discrete<u16> for Uw", "Discrete<u8> for Uw");
    assert_eq!(GenericSources::standard_codes(&met), Vec::<String>::new(), "{met}");
    // a bound left short of its defaults is the bound written in full, on both sides, and `Self` is the bounded type
    let chain = |defaults: &str, wanted: &str| format!("trait A<T, U = T> {{}}\ntrait B<T>: A<T{defaults}> {{}}\nfn need<X: A<{wanted}>>(x: X) -> u8 {{ 1 }}\nfn have<W: B<u8>>(w: W) -> u8 {{ need(w) }}\n");
    assert_eq!(GenericSources::standard_codes(&chain("", "u8")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&chain("", "u8, u8")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&chain("", "u16")), ["E0187"]);
    assert_eq!(GenericSources::standard_codes(&chain("", "u8, u16")), ["E0187"]);
    let operators = |wanted: &str| format!("trait Num: Add {{}}\nfn g<T: {wanted}>(a: T) -> u8 {{ 1 }}\nfn h<T: Num>(a: T) -> u8 {{ g(a) }}\n");
    for wanted in ["Add", "Add<T>"] {
        assert_eq!(GenericSources::standard_codes(&operators(wanted)), Vec::<String>::new(), "{wanted}");
    }
    assert_eq!(GenericSources::standard_codes(&operators("Add<u8>")), ["E0187"]);
    // `Num: Add<u8>` is `Add<u8, Self>`; a bound with no arguments is its defaults, `Add<T, T>`
    let narrow = |wanted: &str| operators(wanted).replace("trait Num: Add ", "trait Num: Add<u8> ");
    for (wanted, codes) in [("Add<u8>", &[][..]), ("Add<u8, T>", &[]), ("Add<T>", &["E0187"]), ("Add<u8, u8>", &["E0187"]), ("Add", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&narrow(wanted)), codes, "{wanted}");
    }
    let two = |wanted: &str| operators(wanted).replace("trait Num: Add ", "trait Num: Mul + Sub ");
    for (wanted, codes) in [("Sub<T>", &[][..]), ("Mul<u8>", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&two(wanted)), codes, "{wanted}");
    }
    // a clause that writes the default out of place, a default of `Self`, a chain of two, and a clause over a defaulted parameter
    for (defaults, wanted, codes) in [(", u16", "u8", &["E0187"][..]), (", u16", "u8, u16", &[])] {
        assert_eq!(GenericSources::standard_codes(&chain(defaults, wanted)), codes, "{defaults} against {wanted}");
    }
    let selfish = |wanted: &str| format!("trait A<T = Self> {{}}\ntrait B: A {{}}\nfn need<X: A<{wanted}>>(x: X) -> u8 {{ 1 }}\nfn have<W: B>(w: W) -> u8 {{ need(w) }}\n");
    assert_eq!(GenericSources::standard_codes(&selfish("X")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&selfish("u8")), ["E0187"]);
    let long = |wanted: &str| format!("trait A<T> {{}}\ntrait B<T>: A<T> {{}}\ntrait C<T>: B<T> {{}}\nfn need<X: A<{wanted}>>(x: X) -> u8 {{ 1 }}\nfn have<W: C<u8>>(w: W) -> u8 {{ need(w) }}\n");
    assert_eq!(GenericSources::standard_codes(&long("u8")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&long("u16")), ["E0187"]);
    let shifted = |held: &str, wanted: &str| format!("trait A<T> {{}}\ntrait B<T, U = T>: A<U> {{}}\nfn need<X: A<{wanted}>>(x: X) -> u8 {{ 1 }}\nfn have<W: B<{held}>>(w: W) -> u8 {{ need(w) }}\n");
    for (held, wanted, codes) in [("u8", "u8", &[][..]), ("u8", "u16", &["E0187"]), ("u8, u16", "u16", &[]), ("u8, u16", "u8", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&shifted(held, wanted)), codes, "{held} against {wanted}");
    }
    // a supertrait that is `Resolve` itself is read by the same walk (§3.7.3)
    let wire = |held: &str| format!("pub nature Uw;\nimpl Discrete<u8> for Uw {{}}\nimpl Resolve<u8> for Uw {{ fn resolve<const N: usize>(drives: [u8; N]) -> u8 {{ 0 }} }}\n\
        trait Wire<T: Repr>: Resolve<T> {{}}\nmodule In<T: Nature + Resolve<u8>>(t: T) {{}}\nmodule Out<W: Nature + Wire<{held}>>(w: W) {{ let i = In::<W>(w); }}\n");
    assert_eq!(GenericSources::standard_codes(&wire("u8")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&wire("u16")), ["E0187"]);
    // a const argument of a clause keeps the type arguments in place
    let constant = |wanted: &str| format!("trait A<const N: usize, T> {{}}\ntrait B<T>: A<2, T> {{}}\nfn need<X: A<2, {wanted}>>(x: X) -> u8 {{ 1 }}\nfn have<W: B<u8>>(w: W) -> u8 {{ need(w) }}\n");
    assert_eq!(GenericSources::standard_codes(&constant("u8")), Vec::<String>::new());
    assert_eq!(GenericSources::standard_codes(&constant("u16")), ["E0187"]);
    // the control: a bound never fixes a generic argument (§1.4.4, §3.8.7: arguments and the expected type do), so the `V` of a
    // blanket impl's `Discrete<V>` is open at `w.zz()` and is `E0181`, as before the walk read the clause's `V`
    let control = "trait Q2<V> { fn zz(self) -> u8; }\nimpl<V, N: Discrete<V>> Q2<V> for N { fn zz(self) -> u8 { 1 } }\n\
                   module Top<W: Nature + Resolve<Driven>>(w: W) { let x = w.zz(); }\n";
    assert_eq!(GenericSources::standard_codes(control), ["E0181"], "{control}");
    // the other side: what the receiver holds, as its own type or its own bound writes it, is given by the use (§3.2.18 step 1)
    let blanket = control.split("module Top").next().unwrap_or_default();
    for given in ["module Top(in b: Bit<u8>) { let x = b.zz(); }", "fn read<W: Discrete<u8>>(w: W) -> u8 { w.zz() }", "fn read<T: Repr, W: Discrete<T>>(w: W) -> u8 { w.zz() }"] {
        assert_eq!(GenericSources::standard_codes(&format!("{blanket}{given}\n")), Vec::<String>::new(), "{given}");
    }
    let clause = "fn read<W: Resolve<Driven>>(w: W) -> u8 { w.zz() }";
    assert_eq!(GenericSources::standard_codes(&format!("{blanket}{clause}\n")), ["E0181"], "{clause}");
}

#[test]
fn a_bound_compares_its_const_arguments_at_every_bound_site() {
    // §3.8.5, §3.8.7, §3.8.10: a bound compares every argument by position, types and constants, with the defaults filled; a
    // single name of a const parameter or a `const` item is a const argument, never a type
    let traits = "trait A<const N: usize, T> {}\ntrait Q {}\n";
    // the supertrait walk: `B<const M: usize, T>: A<M, T> + Q` written `B<2, u8>`
    let walk = |clause: &str, wanted: &str| format!("{traits}{clause}fn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn have<W: B<2, u8>>(w: W) -> u8 {{ need(w) }}\n");
    let parameter = "trait B<const M: usize, T>: A<M, T> + Q {}\n";
    for (wanted, codes) in [("Q", &[][..]), ("A<2, u8>", &[]), ("A<2, u16>", &["E0187"]), ("A<3, u8>", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&walk(parameter, wanted)), codes, "{wanted}");
    }
    // a bound is no expression (§3.8.7): `X: A` leaves out `N` and `T`, which have no default, so it writes the wrong number of
    // arguments, `E0187` at the bound, once
    let short = walk(parameter, "A");
    assert_eq!(GenericSources::standard_codes(&short), ["E0187"], "{short}");
    // a `const` item in a clause is its value: `B<T>: A<K, T>` with `K = 2` is `A<2, T>`
    let item = |wanted: &str| format!("{traits}const K: usize = 2;\ntrait B<T>: A<K, T> {{}}\nfn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn have<W: B<u8>>(w: W) -> u8 {{ need(w) }}\n");
    for (wanted, codes) in [("A<2, u8>", &[][..]), ("A<3, u8>", &["E0187"]), ("A<2, u16>", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&item(wanted)), codes, "{wanted}");
    }
    // a direct bound: `W: A<2, u8>` meets `A<2, u8>` and not `A<3, u8>`; a const parameter `M` is a constant, the same `M` alone
    let direct = |held: &str, wanted: &str| format!("{traits}fn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn have<const M: usize, W: {held}>(w: W) -> u8 {{ need(w) }}\n");
    for (held, wanted, codes) in [("A<2, u8>", "A<2, u8>", &[][..]), ("A<2, u8>", "A<3, u8>", &["E0187"]), ("A<M, u8>", "A<2, u8>", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&direct(held, wanted)), codes, "{held} against {wanted}");
    }
    let own = |given: &str| format!("{traits}fn need<const N: usize, X: A<N, u8>>(x: X) -> u8 {{ 1 }}\nfn have<const M: usize, W: A<M, u8>>(w: W) -> u8 {{ need::<{given}, W>(w) }}\n");
    assert_eq!(GenericSources::standard_codes(&own("M")), Vec::<String>::new(), "{:?}", GenericSources::standard_found(&own("M")));
    assert_eq!(GenericSources::standard_codes(&own("2")), ["E0187"]);
    // impl matching: `impl A<2, u8> for S` meets `A<2, u8>` and not `A<3, u8>`; an `impl` whose self type fixes its constant
    // gives the constant of the type it is met by
    let implemented = |header: &str, ty: &str, wanted: &str| format!("{traits}struct S {{}}\nstruct W<const N: usize> {{}}\n{header} {{}}\nfn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn f(x: {ty}) -> u8 {{ need(x) }}\n");
    for (header, ty, wanted, codes) in [
        ("impl A<2, u8> for S", "S", "A<2, u8>", &[][..]),
        ("impl A<2, u8> for S", "S", "A<3, u8>", &["E0187"]),
        ("impl<const N: usize> A<N, u8> for W<N>", "W<2>", "A<2, u8>", &[]),
        ("impl<const N: usize> A<N, u8> for W<N>", "W<2>", "A<3, u8>", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&implemented(header, ty, wanted)), codes, "{header}: {ty} against {wanted}");
    }
}

#[test]
fn a_block_argument_of_a_supertrait_clause_folds_under_the_bound() {
    // §3.8.5, §3.8.9: `{ M + 1 }` in the clause of `B<const M: usize, T>` is a constant over `M`; `W: B<2, u8>` gives `M = 2`,
    // so the clause is `A<3, u8>`, compared by value with what `need` asks
    let walk = |wanted: &str| format!("trait A<const N: usize, T> {{}}\ntrait B<const M: usize, T>: A<{{ M + 1 }}, T> {{}}\nfn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn have<W: B<2, u8>>(w: W) -> u8 {{ need(w) }}\n");
    for (wanted, codes) in [("A<3, u8>", &[][..]), ("A<{ 2 + 1 }, u8>", &[]), ("A<4, u8>", &["E0187"]), ("A<3, u16>", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&walk(wanted)), codes, "{wanted}");
    }
}

#[test]
fn two_impls_overlap_only_when_their_arguments_constants_included_can_be_one() {
    // §3.7.6, §3.8.10: `A<2, u8>` and `A<3, u8>` are two instances of `A`, so an `impl` of each for one type is no overlap; two
    // of one list are, and so are a generic `impl` whose parameter can take the other's argument; a single name of a const
    // parameter or a `const` item in an `impl` header is a const argument (§3.8.5), never a type (no P0001)
    let traits = "trait A<const N: usize, T> {}\ntrait C<T> {}\nstruct S {}\nconst K: usize = 3;\n";
    for (impls, codes) in [
        ("impl A<2, u8> for S {}\nimpl A<3, u8> for S {}\n", &[][..]),
        ("impl A<2, u8> for S {}\nimpl A<2, u8> for S {}\n", &["E0187"]),
        ("impl<const N: usize> A<N, u8> for S {}\n", &[]),
        ("impl A<2, u8> for S {}\nimpl A<K, u8> for S {}\n", &[]),
        ("impl A<3, u8> for S {}\nimpl A<K, u8> for S {}\n", &["E0187"]),
        ("impl<const N: usize> A<N, u8> for S {}\nimpl A<2, u8> for S {}\n", &["E0187"]),
        ("impl A<2, u8> for S {}\nimpl<T> A<2, T> for S {}\n", &["E0187"]),
        ("impl A<2, u8> for S {}\nimpl<T> A<3, T> for S {}\n", &[]),
        ("impl<T> C<T> for S {}\nimpl C<u8> for S {}\n", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{traits}{impls}")), codes, "{impls}");
    }
    // the `const` item's `impl` is the one `A<3, u8>` finds
    let met = |wanted: &str| format!("{traits}impl A<2, u8> for S {{}}\nimpl A<K, u8> for S {{}}\nfn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn f(s: S) -> u8 {{ need(s) }}\n");
    for (wanted, codes) in [("A<3, u8>", &[][..]), ("A<2, u8>", &[]), ("A<4, u8>", &["E0187"])] {
        assert_eq!(GenericSources::standard_codes(&met(wanted)), codes, "{wanted}");
    }
}

#[test]
fn an_impl_parameter_its_self_type_leaves_free_takes_the_argument_a_bound_asks() {
    // §3.7.6, §3.8.7: `impl<T> C<T> for S` gives `S` the trait `C` for every `T`, so `S` meets `C<u8>`, as a free const parameter
    // meets any constant; `impl<T> A<3, T>` meets `A<3, u8>` and not `A<2, u8>`
    let traits = "trait A<const N: usize, T> {}\ntrait C<T> {}\nstruct S {}\n";
    let met = |header: &str, wanted: &str| format!("{traits}{header} {{}}\nfn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn f(s: S) -> u8 {{ need(s) }}\n");
    for (header, wanted, codes) in [
        ("impl<T> C<T> for S", "C<u8>", &[][..]),
        ("impl<T: PartialOrd> C<T> for S", "C<u8>", &[]),
        ("impl<T> A<3, T> for S", "A<3, u8>", &[]),
        ("impl<T> A<3, T> for S", "A<2, u8>", &["E0187"]),
        ("impl<const N: usize> A<N, u8> for S", "A<5, u8>", &[]),
        ("impl<const N: usize> A<N, u8> for S", "A<5, u16>", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&met(header, wanted)), codes, "{header} against {wanted}");
    }
}

#[test]
fn an_impl_gives_its_trait_only_to_the_type_its_self_type_fits() {
    // §3.7.6, §3.8.10: `W<2>` and `W<3>` are two types, so `impl C<u8> for W<2>` beside `impl C<u8> for W<3>` is no overlap, and
    // `impl<const N: usize> C<u8> for W<N>` beside `impl C<u8> for W<2>` is one (`N = 2`)
    let types = "trait C<T> {}\nstruct W<const M: usize> { a: u8 }\n";
    for (impls, codes) in [
        ("impl C<u8> for W<2> {}\nimpl C<u8> for W<3> {}\n", &[][..]),
        ("impl C<u8> for W<2> {}\nimpl C<u8> for W<2> {}\n", &["E0187"]),
        ("impl<const N: usize> C<u8> for W<N> {}\nimpl C<u8> for W<2> {}\n", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{types}{impls}")), codes, "{impls}");
    }
    // an `impl` for `W<2>` gives `W<3>` nothing: the bound is met through the `impl` whose self type fits
    let met = |impls: &str, ty: &str, wanted: &str| format!("{types}{impls}fn need<X: {wanted}>(x: X) -> u8 {{ 1 }}\nfn f(x: {ty}) -> u8 {{ need(x) }}\n");
    let two = "impl C<u8> for W<2> {}\nimpl C<u16> for W<3> {}\n";
    for (impls, ty, wanted, codes) in [
        ("impl C<u8> for W<2> {}\n", "W<2>", "C<u8>", &[][..]),
        ("impl C<u8> for W<2> {}\n", "W<3>", "C<u8>", &["E0187"]),
        (two, "W<3>", "C<u16>", &[]),
        (two, "W<3>", "C<u8>", &["E0187"]),
        (two, "W<2>", "C<u16>", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&met(impls, ty, wanted)), codes, "{impls}: {ty} against {wanted}");
    }
}

#[test]
fn a_const_item_given_for_a_type_parameter_is_e0187() {
    // §3.8.5: a single name of a `const` item or a const parameter is a constant, and a type parameter takes a type: `E0187`
    // naming the parameter, not `P0001`
    let item = "struct Foo<T> { a: u8 }\nconst K: usize = 4;\nfn f(x: Foo<K>) -> u8 { 1 }\n";
    assert_eq!(GenericSources::standard_codes(item), ["E0187"]);
    let found = GenericSources::standard_found(item);
    assert!(found.iter().any(|d| d.diagnostic.message.contains("`T` takes a type here, found the constant `K`")), "{found:?}");
    let parameter = "struct Foo<T> { a: u8 }\nfn f<const N: usize>(x: Foo<N>) -> u8 { 1 }\n";
    assert_eq!(GenericSources::standard_codes(parameter), ["E0187"]);
}

#[test]
fn a_bound_argument_that_names_a_primitive_is_the_primitive() {
    // §3.8.7, §4 rule 8: `Resolve<bool>` in a bound is the primitive `bool`, as `impl Resolve<bool>` writes it
    let qw = "pub nature Qw;\nimpl Discrete<bool> for Qw {}\nimpl Resolve<bool> for Qw { fn resolve<const N: usize>(drives: [bool; N]) -> bool { true } }\n";
    let out = "module Out<W: Nature + Resolve<bool>>(w: W) {}\n";
    assert_eq!(GenericSources::standard_codes(&format!("{qw}{out}module Top() {{ signal n: Qw; let o = Out(n); }}\n")), Vec::<String>::new());
    let and_wire = "pub nature AndWire;\nimpl Discrete<bool> for AndWire {}\nimpl Resolve<bool> for AndWire {\n    fn resolve<const N: usize>(drives: [bool; N]) -> bool { drives.iter().all(|d| d) }\n}\n";
    assert_eq!(GenericSources::standard_codes(&format!("{and_wire}{out}module Top() {{ signal n: AndWire; let o = Out(n); }}\n")), Vec::<String>::new());
    let other = "pub nature Zw;\nimpl Discrete<u8> for Zw {}\nimpl Resolve<u8> for Zw { fn resolve<const N: usize>(drives: [u8; N]) -> u8 { 0 } }\n";
    assert_eq!(GenericSources::standard_codes(&format!("{other}{out}module Top() {{ signal n: Zw; let o = Out(n); }}\n")), ["E0187"]);
}

#[test]
fn a_block_argument_that_reads_an_unbound_parameter_overlaps_whatever_the_order() {
    // §3.7.6, §3.8.10: `{ N + 1 }` reads `N`, which the second argument binds to 2, so `impl<const N: usize> D<{ N + 1 }, N>`
    // gives `D<3, 2>` as `impl D<3, 2>` does, in either order; a self type `W<{ N + 1 }>` meets `W<3>` alike. A block whose
    // parameter no argument binds may still be equal, so it overlaps; one bound to a value that differs does not
    let traits = "trait D<const N: usize, const M: usize> {}\ntrait A<T> {}\nstruct S {}\nstruct W<const M: usize> { a: f64 }\n";
    for (impls, codes) in [
        ("impl<const N: usize> D<{ N + 1 }, N> for S {}\nimpl D<3, 2> for S {}\n", &["E0187"][..]),
        ("impl D<3, 2> for S {}\nimpl<const N: usize> D<{ N + 1 }, N> for S {}\n", &["E0187"]),
        ("impl<const N: usize> D<{ N + 1 }, N> for S {}\nimpl D<4, 2> for S {}\n", &[]),
        ("impl D<4, 2> for S {}\nimpl<const N: usize> D<{ N + 1 }, N> for S {}\n", &[]),
        ("impl<const N: usize> A<u8> for W<{ N + 1 }> {}\nimpl A<u8> for W<3> {}\n", &["E0187"]),
        ("impl A<u8> for W<3> {}\nimpl<const N: usize> A<u8> for W<{ N + 1 }> {}\n", &["E0187"]),
        ("impl<const N: usize> D<{ N + 1 }, 7> for S {}\nimpl D<3, 7> for S {}\n", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{traits}{impls}")), codes, "{impls}");
    }
}

#[test]
fn a_parameter_bound_to_another_carries_the_bounds_of_both_whatever_the_order() {
    // §3.7.6: `impl<U: Q> C2<U, u8>` beside `impl<T> C2<T, T>` meet only where `U = T = u8`, and `u8` has no `Q`, so neither order
    // overlaps; with `impl Q for u8` both orders do
    let traits = "trait Q {}\ntrait C2<T, U> {}\nstruct S {}\n";
    for (impls, codes) in [
        ("impl<U: Q> C2<U, u8> for S {}\nimpl<T> C2<T, T> for S {}\n", &[][..]),
        ("impl<T> C2<T, T> for S {}\nimpl<U: Q> C2<U, u8> for S {}\n", &[]),
        ("impl Q for u8 {}\nimpl<U: Q> C2<U, u8> for S {}\nimpl<T> C2<T, T> for S {}\n", &["E0187"]),
        ("impl Q for u8 {}\nimpl<T> C2<T, T> for S {}\nimpl<U: Q> C2<U, u8> for S {}\n", &["E0187"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{traits}{impls}")), codes, "{impls}");
    }
}

#[test]
fn two_impls_of_one_trait_for_a_receiver_are_two_candidates() {
    // §3.7.8: `impl A<2, u8> for S` and `impl A<3, u8> for S` give `S` two `f`s of one rank, `E0164` by the method form, in a
    // function and by the path form alike; two bounds of one trait on a parameter are two candidates too. One `impl` for the
    // receiver's own arguments (`W<2>`, `W<3>`) is one candidate, and a bound that writes the arguments picks one
    let traits = "trait A<const N: usize, T> { fn f(self) -> f64; }\ntrait B<T> { fn f(self) -> f64; }\nstruct S { a: f64 }\nstruct W<const M: usize> { a: f64 }\n";
    let impls = "impl A<2, u8> for S { fn f(self) -> f64 { 2.0 } }\nimpl A<3, u8> for S { fn f(self) -> f64 { 3.0 } }\nimpl B<u16> for S { fn f(self) -> f64 { 2.0 } }\nimpl B<u8> for W<2> { fn f(self) -> f64 { 2.0 } }\nimpl B<u8> for W<3> { fn f(self) -> f64 { 3.0 } }\n";
    for (function, codes) in [
        ("fn k(s: S) -> f64 { s.f() }", &["E0164"][..]),
        ("fn k(s: S) -> f64 { A::f(s) }", &["E0164"]),
        ("fn k<X: A<3, u8> + A<2, u8>>(x: X) -> f64 { x.f() }", &["E0164"]),
        ("fn k<X: B<u8> + B<u16>>(x: X) -> f64 { x.f() }", &["E0164"]),
        ("fn k<X: A<3, u8>>(x: X) -> f64 { x.f() }", &[]),
        ("fn k(w: W<3>) -> f64 { w.f() + B::f(w) }", &[]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{traits}{impls}{function}\n")), codes, "{function}");
    }
}

#[test]
fn two_impls_apart_only_by_bounds_no_type_meets_together_overlap() {
    // §3.7.6: `T` of `impl<T: P> C<T>` and of `impl<T: Q> C<T>` stands for any type, one written later included, so no type
    // having both `P` and `Q` today does not keep the two apart
    let source = "trait P {}\ntrait Q {}\ntrait C<T> {}\nstruct S {}\nimpl P for u8 {}\nimpl Q for u16 {}\nimpl<T: P> C<T> for S {}\nimpl<T: Q> C<T> for S {}\n";
    assert_eq!(GenericSources::standard_codes(source), ["E0187"]);
}

#[test]
fn a_trait_constant_read_through_two_bounds_of_its_trait_is_e0164() {
    // §3.7.8: `W: A<2, u8> + A<3, u8>` gives `W::GIVEN` two candidates of one rank, as `w.f()` has; one bound, or the same bound
    // written twice, is one, and a supertrait's clause counts as a bound
    let items = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\ntrait B: A<3, u8> {}\n";
    for (function, codes) in [
        ("fn g<W: A<2, u8> + A<3, u8>>() -> f64 { W::GIVEN }", &["E0164"][..]),
        ("fn g<W: A<2, u8> + B>() -> f64 { W::GIVEN }", &["E0164"]),
        ("fn g<W: A<3, u8> + A<3, u8>>() -> f64 { W::GIVEN }", &[]),
        ("fn g<W: A<3, u8> + B>() -> f64 { W::GIVEN }", &[]),
        ("fn g<W: B>() -> f64 { W::GIVEN }", &[]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{items}{function}\n")), codes, "{function}");
    }
}

#[test]
fn a_trait_constant_read_through_a_type_with_two_impls_of_its_trait_is_e0164() {
    // §3.7.1, §3.7.8: `S::GIVEN` reads as `S::f()` is called: two `impl`s of `A` for `S` are two candidates of one rank in either
    // order, with constant or type arguments; one `impl`, or an inherent `GIVEN` (rank 1), is one
    let read = "fn g() -> f64 { S::GIVEN }\n";
    for (items, codes) in [
        ("trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\n", &["E0164"][..]),
        ("trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\n", &["E0164"]),
        ("trait A<T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A<u16> for S { const GIVEN: f64 = 20.0; }\nimpl A<u8> for S {}\n", &["E0164"]),
        ("trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A<3, u8> for S {}\n", &[]),
        ("trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl S { const GIVEN: f64 = 1.0; }\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\n", &[]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{items}{read}")), codes, "{items}");
    }
}

#[test]
fn a_trait_constant_read_through_its_trait_is_e0181() {
    // §3.7.1: `A::GIVEN` names no type for `Self`, so no `impl` gives the constant; `S::GIVEN` does
    let items = "trait A { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A for S { const GIVEN: f64 = 20.0; }\n";
    assert_eq!(GenericSources::standard_codes(&format!("{items}fn g() -> f64 {{ A::GIVEN }}\n")), ["E0181"]);
    assert_eq!(GenericSources::standard_codes(&format!("{items}fn g() -> f64 {{ S::GIVEN }}\n")), Vec::<&str>::new());
}

#[test]
fn a_trait_that_requires_one_supertrait_twice_gives_its_constant_twice() {
    // §3.7.3, §3.7.8: each supertrait clause is its own requirement, so `trait B<const M: usize>: A<{ M + 1 }, u8> + A<M, u8>`
    // gives `GIVEN` two candidates of one rank, read through `Self` in `B` or through `W: B<2>`; the same clause written twice
    // is one, and a body that does not read `GIVEN` is clean
    let items = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nstruct S {}\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\nimpl B<2> for S {}\n";
    for (written, codes) in [
        ("trait B<const M: usize>: A<{ M + 1 }, u8> + A<M, u8> { fn d(self) -> f64 { Self::GIVEN } }\n", &["E0164"][..]),
        ("trait B<const M: usize>: A<{ M + 1 }, u8> + A<M, u8> {}\nfn g<W: B<2>>() -> f64 { W::GIVEN }\n", &["E0164"]),
        ("trait B<const M: usize>: A<{ M + 1 }, u8> + A<{ M + 1 }, u8> { fn d(self) -> f64 { Self::GIVEN } }\n", &[]),
        ("trait B<const M: usize>: A<{ M + 1 }, u8> + A<M, u8> { fn d(self) -> f64 { 5.0 } }\n", &[]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{items}{written}")), codes, "{written}");
    }
}

#[test]
fn a_trait_function_called_through_a_type_with_two_impls_of_its_trait_is_e0164() {
    // §3.7.8, §3.7.9: `S::z()` is looked up as `S::GIVEN` is read: two `impl`s of `A` for `S` are two candidates of one rank in
    // either order, which arguments that both take leave two; arguments that one takes narrow them to it; `A::z()` names no
    // type for `Self`
    let two = "trait A<const N: usize> { fn z() -> f64 { 99.0 } fn q(x: f64) -> f64 { x } }\nstruct S {}\nimpl A<2> for S { fn z() -> f64 { 20.0 } }\nimpl A<3> for S { fn z() -> f64 { 30.0 } }\n";
    let swapped = "trait A<const N: usize> { fn z() -> f64 { 99.0 } fn q(x: f64) -> f64 { x } }\nstruct S {}\nimpl A<3> for S { fn z() -> f64 { 30.0 } }\nimpl A<2> for S { fn z() -> f64 { 20.0 } }\n";
    let narrowed = "trait A<T> { fn q(x: T) -> f64; }\nstruct S {}\nimpl A<f64> for S { fn q(x: f64) -> f64 { x } }\nimpl A<bool> for S { fn q(x: bool) -> f64 { 1.0 } }\n";
    for (items, call, codes) in [
        (two, "S::z()", &["E0164"][..]),
        (swapped, "S::z()", &["E0164"]),
        (two, "S::q(1.0)", &["E0164"]),
        (narrowed, "S::q(1.0)", &[]),
        (narrowed, "S::q(true)", &[]),
        (two, "A::z()", &["E0181"]),
    ] {
        assert_eq!(GenericSources::standard_codes(&format!("{items}fn g() -> f64 {{ {call} }}\n")), codes, "{call}: {items}");
    }
}

/// the arguments written on the owner of a path, `W::<3>::z()` and `W::<3>::K`, are the type's arguments for the
/// lookup of §3.7.8: they choose the `impl` for `W<3>`, and `W::<4>`, which no `impl` is written for, is refused by name.
#[test]
fn turbofish_on_an_owner_type_chooses_the_impl_of_its_arguments() {
    let items = "trait A { fn z() -> f64; const K: f64; }\n#[derive(Repr)] struct W<const N: usize> { a: f64 }\nimpl A for W<2> { fn z() -> f64 { 2.0 } const K: f64 = 20.0; }\nimpl A for W<3> { fn z() -> f64 { 3.0 } const K: f64 = 30.0; }\n";
    for read in ["W::<3>::z()", "W::<2>::z()", "W::<3>::K", "W::<2>::K"] {
        let source = format!("{items}fn read() -> f64 {{ {read} }}\n");
        assert_eq!(GenericSources::standard_codes(&source), Vec::<String>::new(), "{read}");
    }
    for read in ["W::<4>::z()", "W::<4>::K"] {
        let source = format!("{items}fn read() -> f64 {{ {read} }}\n");
        assert!(!GenericSources::standard_codes(&source).is_empty(), "{read} has no impl");
    }
}

/// an item of a built-in trait reached through a bound is looked up as an item of any trait is: `T::from(x)` through
/// `T: From<f64>` and `T::ZERO` through `T: Zero` check clean, `T::ZERO` is a `T` though `Zero` writes `Self`, and a type parameter with
/// no such bound has no such name (`E0161`).
#[test]
fn a_built_in_trait_item_through_a_bound_is_found() {
    let from = "#[derive(Repr)] struct Q { x: f64 }\nimpl From<f64> for Q { fn from(v: f64) -> Q { Q { x: v } } }\nfn conv<T: From<f64>>(x: f64) -> T { T::from(x) }\nfn read() -> Q { conv::<Q>(1.0) }\n";
    assert_eq!(GenericSources::standard_codes(from), Vec::<String>::new());
    let zero = "fn zed<T: Zero>() -> T { T::ZERO }\nfn read() -> f64 { zed::<f64>() }\n";
    assert_eq!(GenericSources::standard_codes(zero), Vec::<String>::new());
    // an item of the trait with a type written for `Self` in another trait of the library is the receiver's as well
    let mixed = "fn both<T: Zero + From<f64>>(x: f64) -> T { let z: T = T::ZERO; T::from(x) }\n";
    assert_eq!(GenericSources::standard_codes(mixed), Vec::<String>::new());
    for missing in ["fn bad<T>() -> T { T::ZERO }", "fn bad<T>(x: f64) -> T { T::from(x) }", "fn bad<T: Zero>(x: f64) -> T { T::from(x) }"] {
        let found = GenericSources::standard_found(missing);
        assert!(found.iter().any(|d| d.diagnostic.code == "E0161" || d.diagnostic.code == "E0164" || d.diagnostic.code == "E0187"), "{missing}: {:?}", GenericSources::codes_of(&found));
    }
}

/// `Default` through an owner type gives the value, or the one code of the refusal: `G::default()` where a `G<D2>` is
/// expected and `G::<Q>::default()` read the arguments of the position and of the owner, `G::<f64>::default()` is `E0187` (an `f64` has no
/// `Default`), `Default::default()` where `()` is expected gives the unit (`<()>::default()` is a qualified path, `E0900`, B.3.6), and
/// a `P4(i32)` that derives `Default` is `E0187` at the derive alone, its `Default::default()` adding no `E0181`.
#[test]
fn default_through_an_owner_type_gives_the_value_or_the_right_code() {
    let items = "#[derive(Repr)] struct Q { x: f64 }\nimpl Default for Q { fn default() -> Q { Q { x: 3.0 } } }\n#[derive(Repr, Default)] struct D2 { a: Q }\n#[derive(Repr, Default)] struct G<T> { v: T }\n";
    for read in ["let h: G<D2> = G::default(); h.v.a.x", "G::<Q>::default().v.x", "let u: () = Default::default(); 5.0"] {
        let source = format!("{items}fn read() -> f64 {{ {read} }}\n");
        assert_eq!(GenericSources::standard_codes(&source), Vec::<String>::new(), "{read}");
    }
    let source = format!("{items}fn read() -> f64 {{ G::<f64>::default().v }}\n");
    assert_eq!(GenericSources::standard_codes(&source), ["E0187"], "G::<f64>::default()");
    let source = "#[derive(Repr, Default)] struct P4(i32);\nfn read() -> f64 { let p: P4 = Default::default(); 1.0 }\n";
    assert_eq!(GenericSources::standard_codes(source), ["E0187"], "P4");
}

#[test]
fn two_fitting_impls_of_a_method_are_e0181() {
    // `Tk<f32>` and `Tk<f64>` both take an unsuffixed float: nothing fixes the type the choice turns on, so the method form,
    // the path through the type and the path through the trait are each `E0181` naming both impls (§1.4.4), in either order
    // of the items; a suffixed argument chooses one and checks clean
    let items = "pub trait Tk<T> { fn take(self, x: T) -> f64; }\npub trait Mk<T> { fn mk(x: T) -> Self; }\npub struct SA(f64);\n\
                 impl Tk<f32> for SA { fn take(self, x: f32) -> f64 { 1000.0 } }\nimpl Tk<f64> for SA { fn take(self, x: f64) -> f64 { 1.0 } }\n\
                 impl Mk<f32> for SA { fn mk(x: f32) -> SA { SA(1000.0) } }\nimpl Mk<f64> for SA { fn mk(x: f64) -> SA { SA(1.0) } }\n";
    let module = |body: &str| format!("module Top() {{ signal o: Electrical; }}\nanalog for Top {{ i(o) +> {body}; }}\n");
    for (body, wanted) in [
        ("SA(0.0).take(1.5)", "the impls `Tk<f32>::take` and `Tk<f64>::take` of `SA` each take the arguments of `take`, whose types nothing fixes: the call is ambiguous (§1.4.4)"),
        ("SA::mk(1.5).0", "the impls `Mk<f32>::mk` and `Mk<f64>::mk` of `SA` each take the arguments of `mk`, whose types nothing fixes: the call is ambiguous (§1.4.4)"),
        ("{ let s: SA = Mk::mk(1.5); s.0 }", "the impls `Mk<f32>::mk` and `Mk<f64>::mk` of `SA` each take the arguments of `mk`, whose types nothing fixes: the call is ambiguous (§1.4.4)"),
    ] {
        for src in [format!("{items}{}", module(body)), format!("{}{items}", module(body))] {
            let found = CheckedSource::standard_findings(&src);
            assert_eq!(found, [("E0181".to_string(), wanted.to_string())], "{src}");
        }
    }
    assert_eq!(CheckedSource::standard_findings(&format!("{items}{}", module("SA(0.0).take(1.5f32) + SA::mk(1.5f64).0"))), []);
    // a method no rank gives a struct names the struct once quoted
    let missing = CheckedSource::standard_findings(&format!("{items}{}", module("SA(0.0).nope()")));
    assert_eq!(missing, [("E0161".to_string(), "no method `nope` on `SA`".to_string())]);
}

/// §3.7.8: `T::f(x)` calls `f` on a `T`: an argument of another type that also has the trait is `E0180`, never the call of that
/// type's own `impl`, and `E0187` where `T` is a type parameter, a call through a bound (§3.2.18); the trait's path takes any type that has it.
#[test]
fn a_path_through_a_type_takes_a_receiver_of_that_type() {
    let items = "trait Code { fn code(self) -> u8; fn twice(self) -> u8 { self.code() * 2 } }\n#[derive(Repr)] struct One { a: u8 }\n#[derive(Repr)] struct Two { a: u8 }\n\
                 impl Code for One { fn code(self) -> u8 { 1 } }\nimpl Code for Two { fn code(self) -> u8 { 2 } }\n\
                 impl Code for u8 { fn code(self) -> u8 { 3 } }\nimpl Code for u16 { fn code(self) -> u8 { 4 } }\n";
    for (call, codes) in [
        ("One::twice(One { a: 1 })", &[][..]),
        ("Code::twice(Two { a: 1 })", &[]),
        ("u16::code(3)", &[]),
        ("One::twice(Two { a: 1 })", &["E0180"]),
        ("One::encode(Two { a: 1 }).len() as u8", &["E0180"]),
        ("One::code(Two { a: 1 })", &["E0180"]),
        ("u8::code(3u16)", &["E0180"]),
    ] {
        let found = GenericSources::standard_found(&format!("{items}fn reads() -> u8 {{ {call} }}\n"));
        assert_eq!(GenericSources::codes_of(&found), codes, "{call}: {found:?}");
    }
    let generic = |given: &str| GenericSources::codes_of(&GenericSources::standard_found(&format!("{items}fn reads<T: Code, U: Code>(t: T, u: U) -> u8 {{ T::code({given}) }}\n")));
    assert_eq!(generic("t"), Vec::<String>::new());
    // re-pinned from `E0180`: §3.2.18 gives a call through a bound `E0187`
    assert_eq!(generic("u"), ["E0187"]);
}

/// §3.2.18: an argument no candidate takes is refused by the form of the call: `E0187` by a trait's path and through a bound,
/// `E0161` by the dot, `E0180` by a type's path and in a call of a function.
#[test]
fn an_argument_no_candidate_takes_has_the_code_of_the_form_of_the_call() {
    let items = "trait Gain { fn scaled(self, by: f64) -> f64; fn made(by: f64) -> f64; }\n\
                 impl Gain for f64 { fn scaled(self, by: f64) -> f64 { self * by } fn made(by: f64) -> f64 { by } }\n\
                 fn plain(by: f64) -> f64 { by }\n";
    let codes = |call: &str| GenericSources::codes_of(&GenericSources::standard_found(&format!("{items}fn reads<T: Gain>(t: T, n: u8) -> f64 {{ {call} }}\n")));
    for call in ["Gain::scaled(1.0f64, 2.0)", "T::scaled(t, 2.0)", "T::made(2.0)", "2.0f64.scaled(3.0)", "f64::made(2.0)"] {
        assert_eq!(codes(call), Vec::<String>::new(), "{call}");
    }
    for (call, code) in [
        ("Gain::scaled(1.0f64, true)", "E0187"),
        ("Gain::scaled(1.0f64, n)", "E0187"),
        ("Gain::scaled(t, true)", "E0187"),
        ("T::scaled(t, true)", "E0187"),
        ("T::made(true)", "E0187"),
        ("2.0f64.scaled(true)", "E0161"),
        ("f64::scaled(2.0, true)", "E0180"),
        ("f64::made(true)", "E0180"),
        ("plain(true)", "E0180"),
    ] {
        assert_eq!(codes(call), [code], "{call}");
    }
}
